// The Mac's menu bar: the app's, Edit and Window menus, and, when the user
// chose it, the top panel's File and Project menus. Their items are read
// from the panel's screen (the same menu buttons the window shows) and a
// chosen item is a press on the panel, so the menu bar never knows a tool.
#if os(macOS)
import AppKit
import Observation

@MainActor
public final class MenuBar: NSObject {
    let shell: AppShell

    public init(shell: AppShell) {
        self.shell = shell
        super.init()
    }

    /// Put it up now and again whenever the panel's menus, the language or
    /// the choice of where the menus go change.
    public func install() {
        let menu = build()
        NSApp.mainMenu = menu
        // the Window menu lists the windows
        NSApp.windowsMenu = menu.items.last?.submenu
        withObservationTracking {
            _ = shell.menusInBar
            _ = shell.strings
            _ = shell.bar?.generation
            _ = shell.bar?.box("file")?.node
            _ = shell.bar?.box("project")?.node
        } onChange: { [weak self] in
            DispatchQueue.main.async { self?.install() }
        }
    }

    private func title(_ key: String, _ fallback: String) -> String {
        shell.strings[key] ?? fallback
    }

    /// The whole menu bar.
    public func build() -> NSMenu {
        let main = NSMenu()
        // the app's own menu
        let app = NSMenu(title: title("app", "Candelabra"))
        app.addItem(entry(title("about", "About"), #selector(about), target: self))
        app.addItem(.separator())
        app.addItem(entry(title("hide", "Hide Candelabra"), #selector(NSApplication.hide(_:)), key: "h"))
        app.addItem(entry(
            title("hide_others", "Hide Others"), #selector(NSApplication.hideOtherApplications(_:)), key: "h",
            modifiers: [.command, .option]))
        app.addItem(entry(title("show_all", "Show All"), #selector(NSApplication.unhideAllApplications(_:))))
        app.addItem(.separator())
        app.addItem(entry(title("quit", "Quit Candelabra"), #selector(NSApplication.terminate(_:)), key: "q"))
        main.addItem(holding(app))
        // the panel's File and Project menus
        if shell.menusInBar, let bar = shell.bar {
            for id in ["file", "project"] {
                if let node = bar.node(id) { main.addItem(holding(menu(of: node, id: id))) }
            }
        }
        // Edit: what text fields answer (copy and paste need it)
        let edit = NSMenu(title: title("edit", "Edit"))
        edit.addItem(entry(title("undo", "Undo"), Selector(("undo:")), key: "z"))
        edit.addItem(entry(title("redo", "Redo"), Selector(("redo:")), key: "z", modifiers: [.command, .shift]))
        edit.addItem(.separator())
        edit.addItem(entry(title("cut", "Cut"), #selector(NSText.cut(_:)), key: "x"))
        edit.addItem(entry(title("copy", "Copy"), #selector(NSText.copy(_:)), key: "c"))
        edit.addItem(entry(title("paste", "Paste"), #selector(NSText.paste(_:)), key: "v"))
        edit.addItem(entry(title("select_all", "Select All"), #selector(NSText.selectAll(_:)), key: "a"))
        main.addItem(holding(edit))
        // Window
        let window = NSMenu(title: title("window", "Window"))
        window.addItem(entry(title("minimize", "Minimize"), #selector(NSWindow.performMiniaturize(_:)), key: "m"))
        window.addItem(entry(title("zoom", "Zoom"), #selector(NSWindow.performZoom(_:))))
        main.addItem(holding(window))
        // Help: the welcome page
        if shell.tools.contains(where: { $0.route == "welcome" }) {
            let help = NSMenu(title: title("help", "Help"))
            help.addItem(entry("Candelabra – \(title("help", "Help"))", #selector(openHelp), key: "?", target: self))
            main.addItem(holding(help))
            NSApp?.helpMenu = help
        }
        return main
    }

    /// A menu button of the panel as a menu: its groups as section headers.
    func menu(of node: UINode, id: String) -> NSMenu {
        let menu = NSMenu(title: node.p.string("title"))
        menu.autoenablesItems = false
        var group = ""
        for option in node.menu {
            if option.group != group {
                group = option.group
                if !group.isEmpty {
                    if menu.numberOfItems > 0 { menu.addItem(.separator()) }
                    menu.addItem(NSMenuItem.sectionHeader(title: group))
                }
            }
            // (the one in use is ticked as the Mac ticks it)
            let ticked = option.icon == "✓"
            let label = option.icon.isEmpty || ticked ? option.label : "\(option.icon) \(option.label)"
            let key = id == "file" ? ["open": "o", "new": "n"][option.key] ?? "" : ""
            let item = entry(label, #selector(picked(_:)), key: key, target: self)
            item.representedObject = [id, option.key]
            item.isEnabled = option.enabled && node.enabled
            item.state = ticked ? .on : .off
            menu.addItem(item)
        }
        return menu
    }

    @objc func picked(_ sender: NSMenuItem) {
        guard let pair = sender.representedObject as? [String], pair.count == 2 else { return }
        shell.pressMenu(pair[0], item: pair[1])
    }

    @objc func about() {
        shell.pressMenu("file", item: "about")
    }

    @objc func openHelp() {
        shell.go("welcome")
    }

    private func entry(
        _ title: String, _ action: Selector, key: String = "", modifiers: NSEvent.ModifierFlags = [.command],
        target: AnyObject? = nil
    ) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        if !key.isEmpty { item.keyEquivalentModifierMask = modifiers }
        item.target = target
        return item
    }

    private func holding(_ menu: NSMenu) -> NSMenuItem {
        let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        return item
    }

    /// The window's appearance for a theme kept (`nil`: the system's).
    public static func appearance(_ theme: String) -> NSAppearance? {
        switch theme {
        case "dark": return NSAppearance(named: .darkAqua)
        case "light": return NSAppearance(named: .aqua)
        default: return nil
        }
    }
}
#endif
