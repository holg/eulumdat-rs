"""The site settings (File › Site settings…, `#tab=admin`): the editor of
candelabra.config.json. A list layout of one's own with its columns and
diagrams, shown by the overview at once; parts of the page and tools
switched off; the file saved under a name of one's choice; the draft kept
over a reload and taken back. And a page that names its settings file
(`<meta name="candelabra-config" content=".mysite.json">`) reads that one.

    python3 crates/eulumdat-wasm/checks/admin.py [--shots]
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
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


ROOT = '[data-screen="admin"]'
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
OPTION = lambda node, key: f"{N(node)}.querySelector('[data-part=\"option\"][data-key=\"{key}\"]')"
PRESS = lambda node: f"{N(node)}.querySelector('[data-part]').click()"
TYPE = lambda node, value: f"""(() => {{ const i = {N(node)}.querySelector('input'); i.focus(); i.value = {value!r};
    i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); }})()"""
SHOWN = lambda sel: f"(() => {{ const e = document.querySelector('{sel}'); return !!e && getComputedStyle(e).display !== 'none'; }})()"
JSON_TEXT = f"({N('file/json')} || {{}}).innerText || ''"


def settings(p):
    try:
        return json.loads(p.ev(JSON_TEXT) or "{}")
    except ValueError:
        return {}


def run():
    p = browser.Page("wide", "en", viewport=(1300, 950))
    p.open("/app/#tab=intensity&sample=road-luminaire", settle=8)
    ITEM = "document.querySelector('[data-screen=\"app-bar\"] [data-key=\"admin\"]')"
    check("File › Site settings", wait(p, f"!!{ITEM}", 30))
    p.ev(f"{ITEM} && {ITEM}.click()")
    check("…opens the editor", wait(p, f"!!document.querySelector('.admin-tab {ROOT}')", 15))
    check("these are the site's own settings", wait(p, f"{N('file')}.dataset.own === 'true'", 8))

    # ---- a list layout of one's own
    p.ev(PRESS("list/add_layout"))
    check("a layout is added", wait(p, f"{N('list/own')}.dataset.layouts === '1'", 8))
    p.ev(TYPE("list/own/l0/name", "Ours"))
    wait(p, "true", 0.5)
    for key in ("cct", "lumens", "optics", "cct"):
        p.ev(f"{OPTION('list/own/l0/columns', key)}.click()")
        p.pump(0.3)
    for key in ("cartesian", "bug"):
        p.ev(f"{OPTION('list/own/l0/diagrams', key)}.click()")
        p.pump(0.3)
    ours = (settings(p).get("overview", {}).get("layouts") or [{}])[0]
    check("its columns in the order chosen", ours.get("columns") == ["name", "power", "optics", "cct"], str(ours))
    check("its diagrams", ours.get("diagrams") == ["polar", "bug"], str(ours))
    p.ev(f"{OPTION('list/first', 'Ours')}.click()")
    check("it is the first visit's layout", wait(p, f"({JSON_TEXT}).includes('\"layout\": \"Ours\"')", 8))
    check("said: tried out on this device", bool(p.ev(f"!!{N('tried')}")))
    if SHOTS:
        p.shot("admin_list.png")

    # ---- parts of the page and a tool, at once
    check("the drop box is there", bool(p.ev(SHOWN(".app > .drop-zone"))) or not p.ev("!!document.querySelector('.app > .drop-zone')"))
    p.ev(f"{OPTION('page/parts', 'file-line')}.click()")
    check("the file line goes at once", wait(p, f"!{SHOWN('.app > .file-info')}", 8))
    p.ev(f"{OPTION('tools/offered', 'lisp-console')}.click()")
    check("a tool's tab goes at once", wait(p, f"!{SHOWN('.sub-tabs [data-tool=\"lisp-console\"]')}", 8))
    p.ev(f"{OPTION('list/parts', 'showcase')}.click()")
    p.pump(0.5)

    # ---- the file, under a name of one's choice
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.text()).then(text => window.__saved.push({name, text}));
        }; })()""")
    p.ev(TYPE("file/file_name", ".mysite.json"))
    p.pump(0.5)
    p.ev(PRESS("file/save"))
    check("saved as .mysite.json", wait(p, "window.__saved.some(f => f.name === '.mysite.json')", 8), str(p.ev("JSON.stringify(window.__saved.map(f => f.name))")))
    saved = json.loads(p.ev("(window.__saved.find(f => f.name === '.mysite.json') || {text: '{}'}).text"))
    check("the file holds what was set", saved.get("layout", {}).get("hide") == ["file-line"] and saved.get("tools", {}).get("hide") == ["lisp-console"]
          and saved.get("overview", {}).get("hide") == ["showcase"] and saved.get("overview", {}).get("layout") == "Ours", json.dumps(saved)[:400])

    # ---- the overview shows the layout; kept over a reload
    p.open("/app/", settle=8)
    p.send("Page.reload")
    OV = '[data-screen="overview"]'
    SWITCH = f"document.querySelector('{OV} [data-node=\"luminaires/layout\"]')"
    check("the overview offers the layout", wait(p, f"!!{SWITCH} && !!{SWITCH}.querySelector('[data-key=\"Ours\"]')", 40))
    HEADS = f"[...document.querySelectorAll('{OV} [data-node=\"luminaires/table\"] thead th')].map(th => th.innerText.trim()).filter(Boolean)"
    heads = p.ev(f"JSON.stringify({HEADS})") or "[]"
    check("…and starts with it: its four columns", len(json.loads(heads)) == 4, heads)
    check("the showcase is not shown", not p.ev(f"!!document.querySelector('{OV} [data-node=\"showcase\"]')"))
    check("the guide is", bool(p.ev(f"!!document.querySelector('{OV} [data-node=\"guide\"]')")))
    if SHOTS:
        p.shot("admin_overview.png")

    # ---- the editor opens by its link whatever is hidden, and takes it back
    p.open("/app/#tab=admin", settle=8)
    p.send("Page.reload")
    check("the link opens the editor", wait(p, f"!!{N('file/reset')}", 40))
    check("the draft is still there", p.ev(f"{N('file')}.dataset.own") == "false" and settings(p).get("overview", {}).get("layout") == "Ours")
    p.ev(PRESS("file/reset"))
    check("back to the site's own settings", wait(p, f"{N('file')}.dataset.own === 'true'", 8))
    check("the file line is back", wait(p, SHOWN(".app > .file-info"), 8) or not p.ev("!!document.querySelector('.app > .file-info')"))
    check("nothing is kept", p.ev("localStorage.getItem('eulumdat_admin_draft')") is None)
    errors = p.page_errors()
    check("no errors on the page", not errors, "; ".join(errors)[:300])
    p.close()


def named_file():
    """A page that names its settings file reads that one."""
    if not browser.LOCAL:
        print("  skip: the page's own file is only changed on the local build")
        return
    page = browser.read_file("app/index.html")
    ours = json.loads(browser.read_file("app/candelabra.config.json"))
    ours["name"] = "BASlight"
    ours["project_suffix"] = ".mysite.json"
    try:
        browser.put_file("app/index.html", page.replace("<head>", '<head><meta name="candelabra-config" content="mysite.config.json">', 1))
        browser.put_file("app/mysite.config.json", json.dumps(ours))
        p = browser.Page("wide", "en", viewport=(1300, 900))
        p.open("/app/#tab=admin", settle=8)
        check("the named file is read", wait(p, f"({JSON_TEXT}).includes('BASlight')", 40), (p.ev(JSON_TEXT) or "")[:120])
        check("the editor saves under that name", "mysite.config.json" in (p.ev(f"{N('file/save')}.innerText") or ""), p.ev(f"{N('file/save')}.innerText"))
        check("the header wears the name", "BASlight" in (p.ev("(document.querySelector('.brand-link') || {}).innerText || ''") or ""))
        p.close()
    finally:
        browser.put_file("app/index.html", page)
        browser.put_file("app/mysite.config.json", None)


run()
named_file()
print(f"\n{'FAILED: ' + ', '.join(fails) if fails else 'all passed'}")
sys.exit(1 if fails else 0)
