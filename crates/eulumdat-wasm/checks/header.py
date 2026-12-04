"""The web's header is the shared top panel `app-bar` of eulumdat_app (the old Leptos header is gone):
File › Open is the web's own chooser (it reads more kinds), the shown diagram as SVG / PNG / JPEG are
the web's own File items, the luminaire's formats are saved, the About box, File › New; the
appearance, units, observer and language follow the page and are kept; the Project menu opens a
sample of the Demo.

    python3 crates/eulumdat-wasm/checks/header.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

BAR = '[data-screen="app-bar"]'
LDT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..",
                                   "eulumdat-scene", "samples", "road_luminaire.ldt"))
fails = []


def check(what, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + what + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        fails.append(what)


def wait(p, js, secs=10):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


def items(p, menu):
    return json.loads(p.ev(f"""JSON.stringify([...document.querySelectorAll('{BAR} [data-node="{menu}"] [data-part=menu-item]')]
        .map(b => [b.dataset.key, b.textContent.trim(), !b.disabled]))""") or "[]")


def item(p, menu, key):
    """Choose a menu's item as a user does: the menu opened, the item pressed."""
    return p.ev(f"""(() => {{ const d = document.querySelector('{BAR} [data-node="{menu}"] details'); if (d) d.open = true;
        const b = document.querySelector('{BAR} [data-node="{menu}"] [data-part=menu-item][data-key="{key}"]');
        if (!b || b.disabled) return false; b.click(); return true; }})()""")


def press(p, node):
    return p.ev(f"""(() => {{ const e = document.querySelector('{BAR} [data-node="{node}"]');
        const b = e && (e.matches('button') ? e : e.querySelector('button')); if (!b) return false; b.click(); return true; }})()""")


def choose(p, node, key):
    return p.ev(f"""(() => {{ const s = document.querySelector('{BAR} [data-node="{node}"] select'); if (!s) return false;
        s.value = {json.dumps(key)}; s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => b.slice(0, 40).text().then(head => window.__saved.push({name, head, size: b.size})));
        }; })()""")


def saved(p, ending):
    return p.ev(f"(window.__saved || []).find(s => s.name.endsWith({json.dumps(ending)})) || null")


def kept(p, key):
    return p.ev(f"localStorage.getItem({json.dumps('eulumdat_' + key)})")


def run():
    print("== the header is the shared top panel")
    p = browser.Page("wide", "en", viewport=(1500, 1000))
    p.open("/app/#tab=info", settle=10)
    check("the header is the shared panel", wait(p, f"!!document.querySelector('{BAR} [data-node=\"file\"]')", 20))
    check("the old header's menus are gone", p.ev("!document.querySelector('.file-menu, .theme-toggle, .observer-select')"))
    check("the site's name stays", p.ev("!!document.querySelector('header .brand-link')"))
    # the Project menu: the Demo's samples (before a file starts a project)
    keys = [k for k, _, _ in items(p, "project")]
    check("the Project menu lists the Demo's samples", any(k.startswith("sample:") for k in keys), keys[:6])
    item(p, "project", "sample:projector")
    check("a sample opened from it is the editor's", wait(p, "document.body.innerText.includes('projector')", 10))
    # File › Open: the web's own chooser of everything it reads
    accept = p.ev("(document.querySelector('.app-bar-host input[type=file]') || {accept: ''}).accept") or ""
    check("File › Open takes what the web reads (GLDF, pictures, ray files)",
          all(x in accept for x in (".gldf", ".pdf", ".png", ".tm25ray", ".ldt")), accept)
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": ".app-bar-host input[type=file]"})
    if found.get("nodeId"):
        p.send("DOM.setFileInputFiles", {"files": [LDT], "nodeId": found["nodeId"]})
    check("a file opened through it is the editor's", wait(p, "document.body.innerText.includes('road_luminaire')", 10))
    groups = p.ev(f"[...document.querySelectorAll('{BAR} [data-node=\"file\"] .ui-menu-group')].map(g => g.textContent)") or []
    check("the File menu names the luminaire", any("Road" in g or "road" in g for g in groups), groups)
    # the shown diagram: the web's own File items
    keys = {k: on for k, _, on in items(p, "file")}
    check("on the Info tab no diagram to save", keys.get("svg") is False and keys.get("png") is False, keys)
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'Diagrams').click()")
    check("on a diagram tab its picture can be saved", wait(p, f"[...document.querySelectorAll('{BAR} [data-node=\"file\"] [data-part=menu-item][data-key=svg]')].some(b => !b.disabled)", 8))
    label = [t for k, t, _ in items(p, "file") if k == "svg"]
    check("…named by the view", label and "(" in label[0], label)
    catch_downloads(p)
    item(p, "file", "svg")
    check("the diagram as SVG", wait(p, "(window.__saved || []).some(s => s.name.endsWith('.svg') && s.head.includes('<svg'))", 8),
          p.ev("JSON.stringify(window.__saved || [])"))
    item(p, "file", "ldt")
    check("the luminaire as LDT", wait(p, "(window.__saved || []).some(s => s.name.endsWith('.ldt'))", 8))
    item(p, "file", "tm33_xml")
    check("…as TM-33", wait(p, "(window.__saved || []).some(s => s.name.endsWith('.xml') && s.head.includes('<'))", 8))
    # the About box
    item(p, "file", "about")
    check("the About box", wait(p, f"!!document.querySelector('{BAR} [data-node=\"about\"]')", 6))
    p.ev(f"(() => {{ const d = document.querySelector('{BAR} [data-node=\"about\"]'); const c = d && (d.querySelector('[data-part=close]') || d.querySelector('[data-part=backdrop]')); if (c) c.click(); }})()")
    check("…closes", wait(p, f"!document.querySelector('{BAR} [data-node=\"about\"]')", 6))
    # appearance, units, observer, language: the page's, kept
    dark = p.ev("document.querySelector('.app').className.includes('dark')")
    press(p, "theme")
    check("the appearance follows", wait(p, f"document.querySelector('.app').className.includes('dark') === {json.dumps(not dark)}", 6))
    check("…kept", kept(p, "theme") in ("dark", "light"), kept(p, "theme"))
    press(p, "units")
    check("the units follow (kept)", wait(p, "localStorage.getItem('eulumdat_unit_system') === 'imperial'", 6), kept(p, "unit_system"))
    press(p, "units")
    check("the observer follows (kept)", choose(p, "observer", "v10") and wait(p, "localStorage.getItem('eulumdat_observer') === 'v10'", 6), kept(p, "observer"))
    choose(p, "observer", "v2")
    choose(p, "language", "de")
    check("the language follows (the tabs in German)", wait(p, "[...document.querySelectorAll('button.tab')].some(b => b.innerText.trim() === 'Diagramme')", 8))
    check("…kept", kept(p, "language") in ("de", "\"de\"", "German"), kept(p, "language"))
    choose(p, "language", "en")
    wait(p, "[...document.querySelectorAll('button.tab')].some(b => b.innerText.trim() === 'Diagrams')", 8)
    # File › New
    item(p, "file", "new")
    check("File › New: a new luminaire", wait(p, "document.body.innerText.includes('New Luminaire')", 8))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    run()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the header is the shared top panel")
