"""The Sensors tab as a shared screen (eulumdat_app::screens::sensors) in the
web app, and the same screen by itself (?screen=sensors).

    python3 crates/eulumdat-wasm/checks/sensors.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []


def check(what, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + what + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        fails.append(what)


def wait(p, js, secs=12):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


N = lambda node: f"document.querySelector('[data-screen=\"sensors\"] [data-node=\"{node}\"]')"
TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '')"
SVG = f"(({N('diagram')} || {{innerHTML: ''}}).innerHTML || '')"
ROWS = f"JSON.stringify([...{N('ranges')}.querySelectorAll('tbody tr')].map(r => r.innerText))"


def click(p, node, sel="[data-part]"):
    return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")


def choose(p, node, value):
    return p.ev(f"(() => {{ const s = {N(node)}.querySelector('select'); s.value = {json.dumps(value)}; s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value; }})()")


def slide(p, node, value):
    return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input[type=range]');
        e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}})); e.value = '{value}';
        e.dispatchEvent(new Event('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); return e.value; }})()""")


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png", "captureBeyondViewport": True})["data"]
    out = browser.out(f"sensors_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def drive(p, where):
    print(f"== {where}")
    check("the screen is shown", wait(p, f"!!{N('root')} && !!{N('ranges')}", 40), p.ev("location.href"))
    check("the demo sensors are listed", p.ev(f"{N('source')}.querySelectorAll('option').length") >= 6, str(p.ev(f"{N('source')}.querySelectorAll('option').length")))
    check("three motion types in the table", p.ev(f"{N('ranges')}.querySelectorAll('tbody tr').length") == 3)
    check("the plan is drawn", wait(p, f"{SVG}.includes('<svg') && {SVG}.length > 800", 8))
    shot(p, f"{where}_plan")
    rows = p.ev(ROWS)
    plan = p.ev(SVG)
    p.ev(f"window.__h = {N('height')}.querySelector('input[type=range]')")
    slide(p, "height", "3.5")
    check("the height changes the ranges", wait(p, f"{ROWS} !== {json.dumps(rows)}", 6), p.ev(ROWS))
    check("and the plan", p.ev(SVG) != plan)
    check("the slider is the same element and reads 3.5 m", p.ev(f"window.__h === {N('height')}.querySelector('input[type=range]')") and "3.5 m" in p.ev(TEXT("height")), p.ev(TEXT("height")))
    for view in ["polar", "cartesian", "heatmap", "3d", "plan"]:
        before = p.ev(SVG)
        click(p, "view", f"[data-key=\"{view}\"]")
        check(f"view {view}", wait(p, f"{SVG} !== {json.dumps(before)} && {SVG}.includes('<svg')", 8))
    # a SensXML file: planning shapes, and a motion type for the angular views
    choose(p, "source", "Demo · high-bay detector 6–14 m (SensXML)")
    check("SensXML: planning shapes on offer and a quality column", wait(p, f"!!{N('planning')} && {N('ranges')}.querySelectorAll('thead th').length === 5", 6))
    click(p, "view", "[data-key=polar]")
    check("its polar view names the heights it was rebuilt from", wait(p, f"!!{N('motion')} && {TEXT('derived')}.includes('14 m')", 6), p.ev(TEXT("derived")))
    before = p.ev(SVG)
    click(p, "motion", "[data-key=presence]")
    check("another motion type, another picture", wait(p, f"{SVG} !== {json.dumps(before)}", 6))
    shot(p, f"{where}_sensxml_polar")
    # the corridor sensor: a C-plane to cut
    choose(p, "source", "Demo · corridor detector (sensor LDT)")
    check("the corridor sensor offers a C-plane", wait(p, f"!!{N('cplane_on')}", 6))
    click(p, "cplane_on")
    check("the plane's slider appears", wait(p, f"!!{N('cplane')} && {TEXT('cplane')}.includes('C ')", 6), p.ev(TEXT("cplane")))
    before = p.ev(SVG)
    p.ev(f"window.__c = {N('cplane')}.querySelector('input[type=range]')")
    slide(p, "cplane", p.ev("window.__c.max"))
    check("another plane, another picture", wait(p, f"{SVG} !== {json.dumps(before)}", 6), p.ev(TEXT("cplane")))
    click(p, "cplane_off")
    check("back to the overview", wait(p, f"!{N('cplane')} && !!{N('cplane_on')}", 6))


p = browser.Page("wide", "en")
p.open("/app/#tab=sensor&sensor=demo", settle=6)
drive(p, "app")
print(" the report")
click(p, "view", "[data-key=plan]")
click(p, "report")
check("the report button is busy while Typst works", wait(p, f"{N('report')}.querySelector('button').disabled", 5), p.ev(TEXT("report")))
check("and free again when the PDF is made", wait(p, f"!{N('report')}.querySelector('button').disabled", 120), p.ev(TEXT("report")))
errors = p.page_errors()
check("no errors", not errors, str(errors[:3]))
p.close()

print("== a link")
p = browser.Page("wide", "de")
p.open("/app/#tab=sensor&sensor=demo&sensorview=polar&height=3&cplane=90", settle=6)
check("the link's view and height", wait(p, f"!!{N('view')} && {N('view')}.querySelector('[data-key=polar]').classList.contains('on') && {TEXT('height')}.includes('3.0 m')", 40), p.ev(TEXT("height")))
check("German", "Polar" in p.ev(TEXT("view")) and ("Erfassung" in p.ev(TEXT("root")) or "Sensor" in p.ev(TEXT("root"))), p.ev(TEXT("root"))[:80])
shot(p, "link_de")
check("no errors", not p.page_errors())
p.close()

p = browser.Page("wide", "en")
p.open("/app/?screen=sensors#sensor=demo", settle=4)
drive(p, "alone")
check("its link is in the address bar", (p.ev("location.hash") or "").startswith("#sensor=demo&sensorview=polar&height=3.5"), p.ev("location.hash"))
check("no errors", not p.page_errors())
p.close()

print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
