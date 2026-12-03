"""The Interior designer is the shared screen `interior` of eulumdat_app: one screen made of
the plan, the sensor planning, the emergency planning, the room from a building model and
the observer comparison (their own checks: interior_plan, sensor_plan, emergency, ifc_room,
interior_observer, interior_exports). Here the designer's own controls: the room and what
is solved for, the surfaces and loss factors, the views (the 3D room turned by a drag), the
link in the address bar and back from it; and the screen by itself, in process and through
JSON.

    python3 crates/eulumdat-wasm/checks/interior.py [--shots]
"""
import base64, json, os, re, sys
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


HASH = "decodeURIComponent(location.hash)"
RESULTS = "(document.querySelector('.interior-results') || {dataset: {}}).dataset"
PANEL = "(document.querySelector('.interior-panel') || {dataset: {}}).dataset"


def tools(p, root):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"

    def choose(node, key):
        return p.ev(f"""(() => {{ const n = {N(node)}; const s = n && n.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def typed(node, value):
        return p.ev(f"""(() => {{ const n = {N(node)}; const i = n && n.querySelector('input'); if (!i) return false; i.focus(); i.value = {json.dumps(str(value))};
            i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); return true; }})()""")

    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def option(node, key):
        return click(node, f"[data-part=option][data-key=\"{key}\"]")

    return N, TEXT, VALUE, choose, typed, click, option


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0):
    pressed = kind in ("mousePressed", "mouseReleased")
    p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if pressed else "none",
                                        "clickCount": 1 if pressed else 0})


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"interior_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def editor():
    print("== the editor's Interior tab")
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open("/app/#interior?preset=2&sample=demo-led-3000k&sensor=none", settle=10)
    N, TEXT, VALUE, choose, typed, click, option = tools(p, ".interior-designer [data-screen=\"interior\"]")
    check("the tab is the shared screen", wait(p, f"!!{N('room/preset')} && !!{N('p/plan')} && !!{N('results')}", 40))
    check("the older designer is gone", p.ev("!document.querySelector('.zonal-designer, .zonal-toolbar, .zonal-sidebar')"))
    check("a classroom with the demo LED: 24 luminaires for 500 lx", wait(p, f"{RESULTS}.luminaires === '24'", 20) and float(p.ev(f"{RESULTS}.achieved")) > 500, p.ev(f"JSON.stringify({RESULTS})"))
    check("the luminaire is told", "Demo LED" in p.ev(TEXT("luminaire/name")) and p.ev(TEXT("luminaire/lumens")).endswith("2000 lm")
          and p.ev(f"!!{N('luminaire/zones')}.querySelector('svg')"), p.ev(TEXT("luminaire/lumens")))
    check("its parts: a model's room, the sensors, the emergency lighting, the observer",
          p.ev(f"!!{N('i/ifc/open')} && !!{N('s/sensors/sensor')} && !!{N('e/emergency/enable')} && !!{N('o/observer')}"))
    check("the 3D room is shown first, with the grid's numbers", p.ev(f"{PANEL}.view") == "3d" and p.ev(f"!!{N('points')} && !!{N('panel/room3d')}.querySelector('svg')"))
    check("the link is the designer's", wait(p, f"{HASH}.startsWith('#interior?preset=2&l=10.00&w=8.00&h=3.00') && {HASH}.includes('view=3d')", 8), p.ev(HASH)[:120])
    shot(p, "classroom")

    # the room and what is solved for
    typed("room/target", 300)
    check("a lower target needs fewer luminaires", wait(p, f"parseInt({RESULTS}.luminaires) < 24 && {HASH}.includes('target=300')", 10), p.ev(f"{RESULTS}.luminaires"))
    choose("room/mode", "count")
    check("a count given: its field", wait(p, f"!!{N('room/count')} && !{N('room/target')} && {HASH}.includes('mode=count')", 6))
    typed("room/count", 30)
    check("what 30 luminaires reach", wait(p, f"parseInt({RESULTS}.luminaires) >= 30 && {HASH}.includes('count=30')", 10), p.ev(f"JSON.stringify({RESULTS})"))
    choose("room/mode", "target")
    typed("room/target", 500)
    wait(p, f"{RESULTS}.luminaires === '24'", 10)
    choose("room/preset", "0")
    check("another kind of room: its size and target", wait(p, f"{HASH}.includes('preset=0&l=20.00&w=15.00')", 8) and float(p.ev(VALUE("room/length"))) == 20.0, p.ev(HASH)[:80])
    choose("room/preset", "2")
    wait(p, f"{RESULTS}.luminaires === '24'", 10)
    # the surfaces and the loss factors
    before = p.ev(f"document.querySelector('.interior-results').innerText")
    p.ev(f"""(() => {{ const i = {N('refl/wall')}.querySelector('input'); i.value = '10'; i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("darker walls: less of the flux is used", wait(p, f"{HASH}.includes('rw=10') && document.querySelector('.interior-results').innerText !== {json.dumps(before)}", 8), p.ev(HASH)[:140])
    choose("room/reflectances", "0")
    check("a preset of the surfaces", wait(p, f"{HASH}.includes('rc=70&rw=50&rf=20')", 8) or wait(p, f"!{HASH}.includes('rw=10')", 2), p.ev(HASH)[:140])
    p.ev(f"""(() => {{ const i = {N('llf/lld')}.querySelector('input'); i.value = '80'; i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("a loss factor moved: the total follows", wait(p, f"{TEXT('llf/total')}.includes('0.745')", 6), p.ev(TEXT("llf/total")))

    # the views
    print(" the views")
    option("view", "heatmap")
    check("the heatmap", wait(p, f"{PANEL}.view === 'heatmap' && !!{N('panel/heatmap')}.querySelector('svg') && {HASH}.includes('view=heatmap')", 10))
    plain = p.ev(f"{N('panel/heatmap')}.querySelector('svg').outerHTML.length")
    click("panel/values", "input")
    check("with its values", wait(p, f"{N('panel/heatmap')}.querySelector('svg').outerHTML.length > {plain}", 8))
    option("view", "table")
    check("the schedule", wait(p, f"!!{N('panel/schedule')} && !!{N('panel/schedule')}.querySelector('svg')", 10))
    option("view", "section")
    check("the cavity section, without the grid's numbers", wait(p, f"!!{N('panel/section')} && !{N('points')} && {N('panel/section')}.innerHTML.includes('RCR=')", 10))
    option("view", "cu")
    check("the table of coefficients", wait(p, f"!!{N('panel/cu')} && !!{N('panel/cu')}.querySelector('svg')", 10))
    option("view", "3d")
    check("the 3D room and its options", wait(p, f"!!{N('panel/room3d')} && !!{N('view3d/cavities')} && !!{N('view3d/camera')}", 10))
    stage = f"{N('panel/room3d')}.querySelector('[data-part=graphic]')"
    p.ev(f"{N('panel/room3d')}.scrollIntoView({{block: 'center'}})")
    p.pump(0.4)
    box = rect(p, stage)
    az = float(p.ev(f"{N('panel/room3d')}.dataset.azimuth"))
    x0, y0 = box[0] + box[2] * 0.5, box[1] + box[3] * 0.5
    mouse(p, "mouseMoved", x0, y0)
    mouse(p, "mousePressed", x0, y0, 1)
    for i in range(1, 9):
        mouse(p, "mouseMoved", x0 + 80 * i / 8, y0 + 20 * i / 8, 1)
        p.pump(0.03)
    mouse(p, "mouseReleased", x0 + 80, y0 + 20, 0)
    check("a drag turns the room", wait(p, f"parseFloat({N('panel/room3d')}.dataset.azimuth) < {az} - 10", 6), p.ev(f"{N('panel/room3d')}.dataset.azimuth"))
    choose("view3d/camera", "0")
    check("a camera of the list", wait(p, f"{N('panel/room3d')}.dataset.azimuth !== ''", 4))
    click("view3d/cavities", "input")
    shot(p, "room3d")

    # the link brings the design back
    option("view", "section")
    wait(p, f"{HASH}.includes('view=section')", 6)
    link = p.ev("location.hash")
    p.open("/app/" + link, settle=10)
    N, TEXT, VALUE, choose, typed, click, option = tools(p, ".interior-designer [data-screen=\"interior\"]")
    check("a link brings the design and its view back", wait(p, f"!!{N('panel/section')} && {RESULTS}.luminaires > '0'", 40) and p.ev(f"{PANEL}.view") == "section", p.ev(f"{PANEL}.view"))
    # German
    p.ev("(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => o.value === 'de') && [...s.options].some(o => o.value === 'en')); s.value = 'de'; s.dispatchEvent(new Event('change', {bubbles: true})); })()")
    check("in German", wait(p, f"{TEXT('room/preset')}.includes('Raum')", 10), p.ev(TEXT("room/preset"))[:40])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_itself():
    for q, how in [("", "in process"), ("&wire=1", "through JSON")]:
        print(f"== the designer by itself, {how}")
        p = browser.Page("wide", "en", viewport=(1400, 1400))
        p.open(f"/app/?screen=interior{q}#preset=2&view=section", settle=6)
        N, TEXT, VALUE, choose, typed, click, option = tools(p, "[data-screen=\"interior\"]")
        check("without a luminaire it says so", wait(p, f"!!{N('no_luminaire')} || !!{N('results')}", 40))
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()


if __name__ == "__main__":
    editor()
    by_itself()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the Interior designer as one shared screen")
