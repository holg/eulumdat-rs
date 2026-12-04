"""The designers plan their detectors with the shared fragments `sensor-planning` (the sidebar's
section: it makes the plan) and `sensor-plan-results` (the tables under the plan) of
eulumdat_app. Interior: the classroom of the landing page (3 × 3 sensors, 98 %, 11 % saved), a
grid of the planner's, no sensors, the settings in the designer's link and back from it.
Outdoor: a sensor on every pole, the sensors' height. The planning by itself, in process and
through JSON.

    python3 crates/eulumdat-wasm/checks/sensor_plan.py [--shots]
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


def wait(p, js, secs=10):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


SIDE = ".sensor-planning [data-screen=\"sensor-planning\"]"
# (in the Interior designer the planning is the designer's part `s`)
DESIGNER = ".interior-designer [data-screen=\"interior\"]"
# (in the Outdoor designer it is its part `s` too)
OUTDOOR = ".outdoor-designer [data-screen=\"outdoor\"]"
ALONE = "[data-screen=\"sensor-planning\"]"
COVERAGE = "(document.querySelector('.sensor-plan-coverage') || {dataset: {}}).dataset"
ENERGY = "(document.querySelector('.sensor-plan-energy') || {dataset: {}}).dataset"
HASH = "location.hash"


def tools(p, root=SIDE, prefix=""):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{prefix}{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def typed(node, value):
        return p.ev(f"""(() => {{ const i = {N(node)}.querySelector('input'); if (!i) return false; i.focus(); i.value = {json.dumps(str(value))};
            i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); return true; }})()""")

    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    return N, TEXT, VALUE, choose, typed, click


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"sensor_plan_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def interior():
    print("== the Interior designer's presence sensors")
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open("/app/#interior?preset=2&sample=demo-led-3000k&sensor=demo0", settle=10)
    N, TEXT, VALUE, choose, typed, click = tools(p, DESIGNER, "s/")
    check("the sidebar's section is the shared fragment", wait(p, f"!!{N('sensors/sensor')} && !!{N('sensors/placement')}", 40))
    check("the results under the plan too", wait(p, "!!document.querySelector('.interior-designer .sensor-plan-results .sensor-plan-coverage')", 20))
    check("the classroom: 3 × 3 sensors", wait(p, f"{COVERAGE}.sensors === '9'", 20) and "3 × 3" in p.ev(TEXT("sensors/auto")), p.ev(TEXT("sensors/auto")))
    covered = float(p.ev(f"{COVERAGE}.covered || '0'"))
    saving = float(p.ev(f"{ENERGY}.saving || '0'"))
    check("98 % of seated presence detected, 11 % saved", abs(covered - 98) < 0.6 and abs(saving - 11) < 0.6 and p.ev(f"{ENERGY}.credited") == "true", f"{covered} {saving}")
    check("planned for seated presence, in the ceiling", p.ev(VALUE("sensors/motion")) == "presence" and "3.00" in p.ev(TEXT("sensors/mounting")), p.ev(TEXT("sensors/mounting")))
    drawn = p.ev("(() => { const h = document.querySelector('.interior-designer .zonal-plan'); return h ? [h.querySelectorAll('polygon').length, h.querySelectorAll('circle').length] : [0, 0]; })()")
    check("the plan draws nine footprints and the sensors", drawn[0] == 9 and drawn[1] >= 9, str(drawn))
    check("the designer's link has the settings", wait(p, f"{HASH}.includes('sensor=demo0') && {HASH}.includes('splace=auto') && {HASH}.includes('sspace=classroom')", 8), p.ev(HASH)[-160:])
    shot(p, "classroom")

    # a grid of the planner's
    choose("sensors/placement", "grid")
    check("a grid: its counts and its direction", wait(p, f"!!{N('sensors/nx')} && !!{N('sensors/orientation')} && !{N('sensors/auto')}", 6))
    typed("sensors/nx", 2)
    typed("sensors/ny", 1)
    check("two sensors are too few: no credit", wait(p, f"{COVERAGE}.sensors === '2' && {ENERGY}.credited === 'false'", 10), p.ev(f"JSON.stringify([{COVERAGE}.sensors, {ENERGY}.credited])"))
    check("the link follows", wait(p, f"{HASH}.includes('splace=grid') && {HASH}.includes('snx=2&sny=1')", 8), p.ev(HASH)[-160:])
    choose("sensors/control", "manual_on_off")
    check("manual switching needs no detection", wait(p, f"{HASH}.includes('sctl=manual_on_off') && !document.querySelector('.sensor-plan-results [data-node$=\"sensors/cond_hold\"]')", 8))
    typed("sensors/hours", 4000)
    check("the hours in the link", wait(p, f"{HASH}.includes('shours=4000')", 8), p.ev(HASH)[-80:])

    # the link brings it all back
    link = p.ev(HASH)
    p.open("/app/" + link, settle=10)
    N, TEXT, VALUE, choose, typed, click = tools(p, DESIGNER, "s/")
    check("a link brings the plan back", wait(p, f"{VALUE('sensors/placement')} === 'grid' && {COVERAGE}.sensors === '2' && {VALUE('sensors/control')} === 'manual_on_off'", 40),
          p.ev(f"JSON.stringify([{VALUE('sensors/placement')}, {COVERAGE}.sensors])"))

    # no sensors
    choose("sensors/sensor", "-")
    check("no sensors: nothing planned, nothing under the plan", wait(p, f"!{N('sensors/placement')} && !document.querySelector('.sensor-plan-coverage')", 8))
    check("and the link keeps that choice", wait(p, f"{HASH}.includes('sensor=none') && !{HASH}.includes('splace')", 8), p.ev(HASH)[-80:])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # a room of another kind is planned for what happens in it
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open("/app/#interior?preset=3&sample=demo-led-3000k&sensor=demo0", settle=10)
    N, TEXT, VALUE, choose, typed, click = tools(p, DESIGNER, "s/")
    check("a corridor is planned for walking across", wait(p, f"{VALUE('sensors/motion')} === 'tangential' && {COVERAGE}.planned === 'tangential'", 40), p.ev(VALUE("sensors/motion")))
    # German
    p.ev("(() => { const s = [...document.querySelectorAll('header select, .app-header select')].find(s => [...s.options].some(o => o.value === 'de')); s.value = 'de'; s.dispatchEvent(new Event('change', {bubbles: true})); })()")
    check("in German", wait(p, f"{TEXT('sensors')}.includes('Präsenz') || {TEXT('sensors')}.includes('Sensor')", 10) and wait(p, f"!{TEXT('sensors/placement')}.includes('Placement')", 6), p.ev(TEXT("sensors/placement")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def outdoor():
    print("== the Outdoor designer's motion detectors")
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open("/app/#designer?sample=road-luminaire&sensor=demo0", settle=10)
    N, TEXT, VALUE, choose, typed, click = tools(p, OUTDOOR, "s/")
    check("the sidebar's section is the shared fragment", wait(p, f"!!{N('sensors/sensor')} && !!{N('sensors/height')}", 40))
    poles = p.ev(f"parseInt({COVERAGE}.sensors || '0')")
    check("a sensor on every pole, planned for walking across", poles >= 2 and p.ev(VALUE("sensors/placement")) == "lum" and p.ev(f"{COVERAGE}.planned") == "tangential", str(poles))
    check("no walls, no energy estimate", p.ev(f"!{N('sensors/margin')} && !{N('sensors/control')} && !document.querySelector('.sensor-plan-energy')"))
    check("everything is cut at the ground", "ground" in p.ev("document.querySelector('.sensor-plan-coverage').innerText"))
    typed("sensors/height", 6)
    check("the sensors' height is the planner's, and in the link", wait(p, f"{HASH}.includes('sh=6.0')", 8), p.ev(HASH)[-60:])
    choose("sensors/placement", "auto")
    check("the fewest that detect the area", wait(p, f"{HASH}.includes('splace=auto') && parseInt({COVERAGE}.sensors) >= 1", 20), p.ev(f"{COVERAGE}.sensors"))
    shot(p, "outdoor")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_itself():
    for q, how in [("", "in process"), ("&wire=1", "through JSON")]:
        print(f"== the planning by itself, {how}")
        p = browser.Page("wide", "en", viewport=(900, 1200))
        p.open(f"/app/?screen=sensor-planning{q}#preset=2&l=10&w=8&h=3&sensor=demo0", settle=6)
        N, TEXT, VALUE, choose, typed, click = tools(p, ALONE)
        check("a link's room is planned with the app's sensors", wait(p, f"{TEXT('sensors/auto')}.includes('3 × 3')", 40), p.ev(TEXT("sensors/auto")))
        choose("sensors/placement", "lum")
        check("the placement is taken", wait(p, f"!{N('sensors/auto')} && !!{N('sensors/orientation')}", 8))
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()


if __name__ == "__main__":
    interior()
    outdoor()
    by_itself()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the designers' sensor planning as shared fragments")
