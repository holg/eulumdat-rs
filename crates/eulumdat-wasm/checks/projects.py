"""'All projects' and the project editor are the shared screens `projects` and `project-editor`
of eulumdat_app in the web's overlay, on the app's projects (kept in IndexedDB): a new project
renamed in the table; a luminaire, a spectrum file and a datasheet added in the editor; the
spectrum onto the luminaire and as .spdx, the datasheet downloaded; the luminaire opened (the
overlay closes); a link copied; a copy made; the Demo chosen without page errors (the old
"closure invoked … after being dropped"); the copy deleted (two clicks); all kept over a reload.

    python3 crates/eulumdat-wasm/checks/projects.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

fails = []
LDT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..",
                                   "eulumdat-scene", "samples", "road_luminaire.ldt"))
SPD = browser.fixture("amber.spd")
PNG = browser.fixture("chart.png")
LIST = ".projects-overview [data-screen=\"projects\"]"
EDITOR = ".projects-overview [data-screen=\"project-editor\"]"
FLOOR = '[data-screen="interior"]'
THREE_ROOMS = f"(document.querySelector('{FLOOR} [data-node=\"f/rooms\"]') || {{dataset: {{}}}}).dataset.rooms === '3'"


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


def all_projects(p):
    # the start page's project bar, else the top panel's project menu
    p.ev("""(() => { const b = document.querySelector('[data-screen="overview"] [data-node="luminaires/all_projects"] button');
        if (b) { b.click(); return; }
        const i = document.querySelector('[data-screen="app-bar"] [data-node="project"] [data-part=menu-item][data-key="all"]'); if (i) i.click(); })()""")
    return wait(p, f"!!document.querySelector('{LIST}')", 10)


def rows(p):
    return p.ev(f"[...document.querySelectorAll('{LIST} [data-node=\"list\"] tr[data-key]')].map(r => r.dataset.key)") or []


def press(p, root, node):
    return p.ev(f"""(() => {{ const n = document.querySelector('{root} [data-node="{node}"]');
        const b = n && (n.matches('button') ? n : n.querySelector('button')); if (!b) return false; b.click(); return true; }})()""")


def node_ending(p, root, end):
    return p.ev(f"""(() => {{ const n = [...document.querySelectorAll('{root} [data-node]')].find(n => n.dataset.node.endsWith({json.dumps(end)}));
        return n ? n.dataset.node : null; }})()""")


def menu(p, root, node, key):
    """Open a menu button and choose an item."""
    press(p, root, node)
    p.pump(0.3)
    return p.ev(f"""(() => {{ const n = document.querySelector('{root} [data-node="{node}"]');
        const i = n && n.querySelector('[data-part=menu-item][data-key="{key}"]'); if (!i) return false; i.click(); return true; }})()""")


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => b.slice(0, 200).text().then(head => window.__saved.push({name, head, size: b.size})));
        }; })()""")


def saved(p, name):
    return json.loads(p.ev(f"JSON.stringify((window.__saved || []).find(s => s.name === {json.dumps(name)}) || null)"))


def run():
    print("== All projects and the project editor, shared screens")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/#tab=dashboard", settle=10)
    catch_downloads(p)
    check("All projects is the shared screen", all_projects(p))
    check("the old overview is gone", p.ev("!document.querySelector('.projects-overview-table')"))
    before = len(rows(p))
    press(p, LIST, "new")
    check("a new project, the one in use", wait(p, f"[...document.querySelectorAll('{LIST} [data-node=\"list\"] tr[data-key]')].length === {before + 1}", 8))
    current = p.ev(f"(document.querySelector('{LIST} [data-node=\"list\"] tr.on') || {{dataset: {{}}}}).dataset.key")
    new_id = [r for r in rows(p) if r != "demo"][0] if not current else current
    # renamed in the table
    p.ev(f"""(() => {{ const i = document.querySelector('{LIST} tr[data-key="{new_id}"] input[data-key="name"]'); if (!i) return;
        i.focus(); i.value = 'Check project'; i.dispatchEvent(new Event('input', {{bubbles: true}}));
        i.dispatchEvent(new Event('change', {{bubbles: true}})); i.dispatchEvent(new FocusEvent('focusout', {{bubbles: true}})); i.blur(); }})()""")
    check("renamed in the table", wait(p, f"document.querySelector('{LIST} [data-node=\"current/name\"]') && document.querySelector('{LIST} [data-node=\"current/name\"]').innerText.includes('Check project')", 8))
    # the editor: files added
    press(p, LIST, "current/edit")
    check("the project editor is the shared screen", wait(p, f"!!document.querySelector('{EDITOR}')", 8))
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{EDITOR} [data-node=\"add/files\"] input[type=file]"})
    if node.get("nodeId"):
        p.send("DOM.setFileInputFiles", {"files": [LDT, SPD, PNG], "nodeId": node["nodeId"]})
    check("a luminaire, a spectrum and a datasheet added",
          wait(p, f"!!document.querySelector('{EDITOR} [data-node$=\"/spdx\"]') && !!document.querySelector('{EDITOR} [data-node$=\"/download\"]')", 15))
    spdx = node_ending(p, EDITOR, "/spdx")
    spd_id = spdx.split("/")[-2] if spdx else ""
    lum = p.ev(f"""(() => {{ const n = [...document.querySelectorAll('{EDITOR} [data-node$="/open"]')].map(n => n.dataset.node)
        .find(id => !id.includes({json.dumps(spd_id)})); return n ? n.split('/').slice(-2, -1)[0] : null; }})()""")
    press(p, EDITOR, spdx)
    check("the spectrum as IES TM-27", wait(p, "(window.__saved || []).some(s => s.name === 'amber.spdx')", 8)
          and "IESTM2714" in (saved(p, "amber.spdx") or {}).get("head", ""))
    attach = node_ending(p, EDITOR, f"{spd_id}/attach_to")
    check("the spectrum onto the luminaire", attach is not None and menu(p, EDITOR, attach, lum)
          and wait(p, f"!!document.querySelector('{EDITOR} [data-node$=\"{lum}/detach\"]')", 8))
    press(p, EDITOR, node_ending(p, EDITOR, "/download"))
    check("the datasheet downloaded as it is", wait(p, "(window.__saved || []).some(s => s.name === 'chart.png')", 8))
    # the luminaire opened: the overlay closes, the editor shows it
    press(p, EDITOR, f"luminaires/items/{lum}/open" if p.ev(f"!!document.querySelector('{EDITOR} [data-node=\"luminaires/items/{lum}/open\"]')") else node_ending(p, EDITOR, f"{lum}/open"))
    check("opened: the overlay closes", wait(p, "!document.querySelector('.projects-overview')", 8))
    check("the editor shows the road luminaire", wait(p, "document.body.innerText.includes('road_luminaire')", 8))
    # a link, a copy, the Demo, the copy deleted
    all_projects(p)
    press(p, LIST, "current/link")
    check("a link copied: said so", wait(p, "[...document.querySelectorAll('.ui-toast')].some(t => t.innerText.includes('Check project'))", 6))
    n = len(rows(p))
    press(p, LIST, "current/duplicate")
    check("a copy", wait(p, f"[...document.querySelectorAll('{LIST} [data-node=\"list\"] tr[data-key]')].length === {n + 1}", 8))
    p.ev(f"document.querySelector('{LIST} tr[data-key=\"demo\"]').click()")
    check("the Demo chosen", wait(p, f"!!document.querySelector('{LIST} [data-node=\"demo\"]')", 6))
    errors = p.page_errors()
    check("no errors switching to the Demo", not errors, str(errors[:2]))
    copy = [r for r in rows(p) if r not in ("demo", new_id)]
    if copy:
        p.ev(f"document.querySelector('{LIST} tr[data-key=\"{copy[0]}\"]').click()")
        p.pump(0.5)
        press(p, LIST, "current/delete")
        p.pump(0.3)
        press(p, LIST, "current/delete")
        check("the copy deleted (two clicks)", wait(p, f"!document.querySelector('{LIST} tr[data-key=\"{copy[0]}\"]')", 8))
    # kept over a reload
    p.open("/app/#tab=dashboard", settle=10)
    all_projects(p)
    check("kept over a reload", wait(p, f"!!document.querySelector('{LIST} tr[data-key=\"{new_id}\"]')", 10)
          and p.ev(f"document.querySelector('{LIST} tr[data-key=\"{new_id}\"] input[data-key=\"name\"]').value") == "Check project",
          str(p.ev(f"[...document.querySelectorAll('{LIST} tr[data-key] input[data-key=\"name\"]')].map(i => i.value)")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def floors():
    print("== a floor in the project's lists, opened from the project editor")
    plan = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..",
                                        "eulumdat-digitize", "tests", "fixtures", "floorplan", "flat.svg"))
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/#interior?floor=1", settle=10)
    wait(p, f"!!document.querySelector('{FLOOR} [data-node=\"f/open\"]')", 20)
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f'{FLOOR} [data-node="f/open"] input[type=file]'})
    if node.get("nodeId"):
        p.send("DOM.setFileInputFiles", {"files": [plan], "nodeId": node["nodeId"]})
    wait(p, f"(document.querySelector('{FLOOR} [data-node=\"f/scale\"]') || {{dataset: {{}}}}).dataset.from == 'note:50'", 15)
    press(p, FLOOR, "f/find")
    check("a floor with three rooms", wait(p, THREE_ROOMS, 20))
    p.pump(2.5)
    # from another tab: the overview counts it, the editor lists it, opens it
    p.open("/app/#tab=info", settle=8)
    all_projects(p)
    contents = p.ev(f"(document.querySelector('{LIST} [data-node=\"current/contents\"]') || {{innerText: ''}}).innerText")
    check("the overview counts the floor", "1 floor" in (contents or ""), contents)
    press(p, LIST, "current/edit")
    opener = None
    if wait(p, f"!!document.querySelector('{EDITOR} [data-node^=\"floors/items/\"]')", 8):
        opener = node_ending(p, EDITOR, "/open") if p.ev(f"!!document.querySelector('{EDITOR} [data-node^=\"floors/items/\"][data-node$=\"/open\"]')") else None
        opener = p.ev(f"(document.querySelector('{EDITOR} [data-node^=\"floors/items/\"][data-node$=\"/open\"]') || {{dataset: {{}}}}).dataset.node")
    check("the editor lists the floor", opener is not None, opener)
    if opener:
        press(p, EDITOR, opener)
        check("opened: the overlay closes", wait(p, "!document.querySelector('.projects-overview')", 8))
        check("the Interior tab's whole floor with its rooms", wait(p, THREE_ROOMS, 15), p.ev("location.hash"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    run()
    floors()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: All projects and the project editor as shared screens")
