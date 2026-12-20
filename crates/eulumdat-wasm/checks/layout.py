"""The page around the tools, from `candelabra.config.json` (`layout.hide`) and from a link
(`?hide=…`): the header, the line naming the file, the drop box, the tabs, a tool's second row,
the way back. One tool by itself keeps the header's settings and its own ways on (the designer's
"Open in the Light scene" and back). A file dropped anywhere on the app is taken, with or
without the drop box. The served build's config is put back afterwards.

    python3 crates/eulumdat-wasm/checks/layout.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

APP = os.path.join(browser.ROOT, "crates/eulumdat-wasm/dist/app")
STATIC = os.path.join(browser.ROOT, "crates/eulumdat-wasm/src/static")
TEMPLATES = os.path.join(browser.ROOT, "crates/eulumdat-wasm/templates")
CONFIG = "candelabra.config.json"
BAR = '[data-screen="app-bar"]'
DESIGNER = '[data-screen="interior"]'
fails = []

# whether an element is there and takes room
SEEN = """(sel => { const e = document.querySelector(sel); if (!e) return false;
  const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility !== 'hidden'; })"""
PARTS = {
    "header": ".app > .header",
    "file-line": ".app > .file-info",
    "drop-zone": ".app > .drop-zone",
    "tabs": ".app .main-tabs",
    "sub-tabs": ".app .sub-tabs",
    "back": ".app .editor-back-bar",
}
# a file dropped on an element, as a browser tells it
DROP = """((sel, name, text) => { const target = document.querySelector(sel); if (!target) return false;
  const data = new DataTransfer(); data.items.add(new File([text], name, {type: 'text/plain'}));
  for (const kind of ['dragover', 'drop']) target.dispatchEvent(new DragEvent(kind, {bubbles: true, cancelable: true, dataTransfer: data}));
  return true; })"""


def check(what, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + what + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        fails.append(what)


def wait(p, js, secs=15):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


def put(text):
    browser.put_file("app/" + CONFIG, text)


def seen(p, part):
    return bool(p.ev(f"{SEEN}({json.dumps(PARTS[part])})"))


def which(p):
    return [part for part in PARTS if seen(p, part)]


def run():
    with open(os.path.join(STATIC, CONFIG), encoding="utf-8") as f:
        shipped = f.read()
    with open(os.path.join(TEMPLATES, "road_luminaire.ldt"), encoding="latin-1") as f:
        road = f.read()

    print("== the shipped config: every part")
    put(shipped)
    p = browser.Page("wide", "en", viewport=(1500, 1200))
    p.open("/app/#tab=diagrams&sample=demo-led-3000k", settle=9)
    check("the editor with a diagram", wait(p, "!!document.querySelector('[data-screen=\"diagrams\"] svg')", 40))
    check("header, file line, drop box, tabs, second row, way back", which(p) == list(PARTS), str(which(p)))
    # a file dropped on the app itself (not the box) is taken
    check("a file dropped beside the drop box", p.ev(f"{DROP}('.app > .header', 'road_dropped.ldt', {json.dumps(road)})"))
    check("it is the file in work", wait(p, "(document.querySelector('.app > .file-info') || {innerText: ''}).innerText.includes('road_dropped.ldt')", 20),
          p.ev("(document.querySelector('.app > .file-info') || {innerText: ''}).innerText"))
    p.close()

    print("== a link leaves parts out for one visit")
    p = browser.Page("wide", "en", viewport=(1500, 1200))
    p.open("/app/?hide=header,tabs,back,nonsense#tab=diagrams&sample=demo-led-3000k", settle=9)
    check("the editor with a diagram", wait(p, "!!document.querySelector('[data-screen=\"diagrams\"] svg')", 40))
    check("without header, tabs and way back; the rest stays", which(p) == ["file-line", "drop-zone", "sub-tabs"], str(which(p)))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    print("== one tool by itself, from the config")
    config = json.loads(shipped)
    config["start"] = "interior"
    config["layout"]["hide"] = ["file-line", "drop-zone", "tabs", "sub-tabs", "back"]
    put(json.dumps(config))
    p = browser.Page("wide", "en", viewport=(1500, 1300))
    p.open("/app/", settle=9)
    check("a plain visit opens the designer", wait(p, f"!!document.querySelector('{DESIGNER}')", 40))
    check("only the header is round it", which(p) == ["header"], str(which(p)))
    check("the header's settings are there", p.ev(f"['theme', 'units', 'language'].every(n => !!document.querySelector('{BAR} [data-node=\"' + n + '\"]'))"))
    said = p.page_errors()
    check("the config is taken without complaint", not said, str(said[:3]))
    # a file dropped on the app is still taken, without the box
    check("a file dropped on the app", p.ev(f"{DROP}('.app > .header', 'road_dropped.ldt', {json.dumps(road)})"))
    check("the designer plans with it", wait(p, f"(document.querySelector('{DESIGNER} [data-node=\"luminaire/name\"]') || {{innerText: ''}}).innerText.includes('Road')", 30),
          p.ev(f"(document.querySelector('{DESIGNER} [data-node=\"luminaire/name\"]') || {{innerText: ''}}).innerText"))
    # the tool's own way on: the Light scene, and back
    go = f"""(() => {{ const n = document.querySelector('{DESIGNER} [data-node="export/scene"]'); const b = n && (n.matches('button') ? n : n.querySelector('button')); if (!b) return false; b.click(); return true; }})()"""
    check("the designer's way to the Light scene", p.ev(go) and wait(p, "!!document.querySelector('.rt-scene')", 40))
    check("still only the header round it", which(p) == ["header"], str(which(p)))
    back = """(() => { const b = [...document.querySelectorAll('.rt-scene button, [data-screen="light-scene-panel"] button')].find(b => /Interior/.test(b.innerText)); if (!b) return false; b.click(); return true; })()"""
    check("and back to the designer", p.ev(back) and wait(p, f"!!document.querySelector('{DESIGNER}')", 40))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.shot("layout_one_tool.png")
    p.close()

    print("== a mistake in the config is said, the usual page shown")
    config["layout"]["hide"] = ["footer"]
    put(json.dumps(config))
    p = browser.Page("wide", "en", viewport=(1500, 1200))
    p.open("/app/#tab=diagrams&sample=demo-led-3000k", settle=9)
    check("the usual page", wait(p, "!!document.querySelector('[data-screen=\"diagrams\"] svg')", 40) and which(p) == list(PARTS), str(which(p)))
    said = " ".join(p.page_errors())
    check("the console names the part", "footer" in said, said[:200])
    p.close()


if __name__ == "__main__":
    browser.ensure_site()
    kept = browser.read_file("app/" + CONFIG)
    try:
        run()
    finally:
        put(kept)
    print("\n" + ("ok: the page around the tools" if not fails else f"FAILED: {fails}"))
    sys.exit(1 if fails else 0)
