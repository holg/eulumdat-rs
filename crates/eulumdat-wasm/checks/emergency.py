"""The Interior designer plans its emergency lighting with the shared fragments
`emergency-planning` (the sidebar's section: it lays the luminaires out and checks the plan
against the chosen standard) and `emergency-results` (the rows under the plan, the legend of
the floor in the emergency light) of eulumdat_app. The landing page's office (11 luminaires,
every requirement of EN 1838 met), another standard with its places, the luminaire choices,
a route and points by taps on the plan, the emergency view, the settings in the designer's
link and back from it, the Light scene's hand-over; the planning by itself, in process and
through JSON.

    python3 crates/eulumdat-wasm/checks/emergency.py [--shots]
"""
import base64, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []

LANDING = ("/app/#interior?preset=0&sample=demo-led-3000k&sensor=none&shape=0,0;1,0;1,0.5;0.5,0.5;0.5,1;0,1"
           "&em=1&eml=route&emstd=en1838&emr=19.5,3.75;5,3.75;5,14.5~2&emp=fe:15,7.4,270_fa:0.1,10,0_ex:20,3.75,180_ex:5,15,270")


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


SIDE = ".interior-designer [data-screen=\"interior\"]"
ALONE = "[data-screen=\"emergency-planning\"]"
CHECKS = "(document.querySelector('.emergency-results .emergency-checks') || {dataset: {}}).dataset"
VERDICT = "(document.querySelector('.emergency-results .emergency-verdict') || {innerText: ''}).innerText"
HASH = "decodeURIComponent(location.hash)"
PLAN = "document.querySelector('[data-screen=\"interior\"] [data-node=\"p/plan\"]')"
STAGE = f"{PLAN}.querySelector('[data-part=graphic]')"


def tools(p, root=SIDE, prefix=""):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{prefix}{node}\"]')"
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

    return N, TEXT, VALUE, choose, typed, click


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0, clicks=1):
    pressed = kind in ("mousePressed", "mouseReleased")
    p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if pressed else "none",
                                        "clickCount": clicks if pressed else 0})


def tap(p, x, y, clicks=1):
    mouse(p, "mouseMoved", x, y)
    mouse(p, "mousePressed", x, y, 1, clicks)
    mouse(p, "mouseReleased", x, y, 0, clicks)
    p.pump(0.25)


def room_point(p, x, y):
    """Page point of a room point (m): the plan's picture is 500 x 400 with a margin of 50."""
    h = p.ev(HASH)
    length, width = float(re.search(r"[?&]l=([0-9.]+)", h).group(1)), float(re.search(r"[?&]w=([0-9.]+)", h).group(1))
    scale = min(400.0 / length, 300.0 / width)
    ox, oy = 50 + (400 - length * scale) / 2, 50 + (300 - width * scale) / 2
    box = rect(p, STAGE)
    return box[0] + (ox + x * scale) / 500 * box[2], box[1] + (oy + y * scale) / 400 * box[3]


def to_plan(p):
    p.ev(f"{PLAN}.scrollIntoView({{block: 'center'}})")
    p.pump(0.4)


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"emergency_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def designer():
    print("== the Interior designer's emergency lighting: the landing page's office")
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open(LANDING, settle=10)
    N, TEXT, VALUE, choose, typed, click = tools(p, SIDE, "e/")
    check("the sidebar's section is the shared fragment", wait(p, f"!!{N('emergency/standard')} && !!{N('emergency/luminaire')}", 40))
    check("the rows under the plan too", wait(p, "!!document.querySelector('.interior-designer .emergency-results .emergency-checks')", 20))
    check("11 luminaires meet every requirement of EN 1838:2013",
          wait(p, f"{CHECKS}.luminaires === '11' && {CHECKS}.pass === 'true' && {CHECKS}.standard === 'en1838'", 20),
          p.ev(f"JSON.stringify({CHECKS})"))
    check("nine rows, none failed, and the verdict", p.ev(f"{CHECKS}.checks") == "9" and p.ev(f"{CHECKS}.failed") == "0" and "All requirements met" in p.ev(VERDICT), p.ev(VERDICT))
    check("the route, the points and the luminaire are told", "25.2" in p.ev(TEXT("emergency/routes/r0/name")) and p.ev(f"!!{N('emergency/points/p3/name')}")
          and p.ev(VALUE("emergency/luminaire")) == "route" and p.ev(VALUE("emergency/flux")) == "180", p.ev(TEXT("emergency/routes/r0/name")))
    check("what the luminaire reaches at its height", "15.2" in p.ev(TEXT("emergency/spacing_note")), p.ev(TEXT("emergency/spacing_note")))
    drawn = p.ev(f"""(() => {{ const h = {PLAN}; if (!h) return [0, 0];
        return [h.querySelectorAll('polygon[fill*="#00924a"]').length, [...h.querySelectorAll('text')].filter(t => t.textContent === 'E').length]; }})()""")
    check("the plan draws the route's band and a square per luminaire", drawn == [1, 11], str(drawn))
    check("the link keeps the settings", wait(p, f"{HASH}.includes('em=1&eml=route&emstd=en1838&emr=19.50,3.75;5.00,3.75;5.00,14.50~2.00&emp=fe:15.00,7.40,270_')", 8), p.ev(HASH)[-260:])
    check("the report of the emergency lighting alone is offered", p.ev("(document.querySelector('.interior-em-report') || {innerText: ''}).innerText.includes('EN 1838:2013')"))
    shot(p, "landing")

    # the emergency view: the floor in the emergency light and its legend
    check("no legend while the plan shows normal lighting", p.ev("!document.querySelector('.emergency-legend [data-node=\"el/floor/bands\"]')"))
    p.ev("document.querySelector('.interior-conditions [data-part=option][data-key=emergency]').click()")
    check("emergency view: the floor map and its legend", wait(p, f"{PLAN}.querySelectorAll('.ui-graphic-base svg rect').length > 50 && !!document.querySelector('.emergency-legend [data-node=\"el/floor/bands\"] svg')", 10))
    legend = p.ev("(document.querySelector('.emergency-legend') || {innerText: ''}).innerText")
    check("the legend names the range and that the normal luminaires are off", "maintenance factor 0.80" in legend and "min" in legend and "off" in legend, legend)
    bands = p.ev("(() => { const s = document.querySelector('.emergency-legend [data-node=\"el/floor/bands\"] svg'); return s ? [...s.querySelectorAll('text')].map(t => t.textContent) : []; })()")
    check("EN 1838's bands", bands == ["< 0.5", "0.5–1", "1–2", "2–3", "3–4", "4–5", "≥ 5 lx"], str(bands))
    check("the view is in the link", wait(p, f"{HASH}.includes('emview=1')", 6), p.ev(HASH)[-120:])
    shot(p, "emergency_view")
    p.ev("document.querySelector('.interior-conditions [data-part=option][data-key=normal]').click()")
    check("back to normal lighting", wait(p, f"!{HASH}.includes('emview=1') && !document.querySelector('.emergency-legend [data-node=\"el/floor/bands\"]')", 6))

    # another standard: its places, its rows
    choose("emergency/standard", "gb55037")
    check("GB 55037: its rows, a place for the route and for the room",
          wait(p, f"{CHECKS}.standard === 'gb55037' && !!{N('emergency/routes/r0/place')} && !!{N('emergency/room_place')}", 20), p.ev(f"JSON.stringify({CHECKS})"))
    check("the title names the standard", "GB 55037" in p.ev("(document.querySelector('.emergency-results [data-node=\"er/emergency/title\"]') || {innerText: ''}).innerText"))
    choose("emergency/routes/r0/place", "stairs")
    check("stairs ask for more light: in the link and in the rows", wait(p, f"{HASH}.includes('~2.00~stairs') && document.querySelector('.emergency-results').innerText.includes('10 lx')", 20), p.ev(HASH)[-200:])
    choose("emergency/standard", "nfpa101")
    check("NFPA 101: the output at the end of the duration", wait(p, f"!!{N('emergency/end_output')} && {CHECKS}.standard === 'nfpa101'", 20))
    typed("emergency/end_output", 60)
    check("and it is in the link", wait(p, f"{HASH}.includes('emend=60')", 8), p.ev(HASH)[-80:])
    choose("emergency/standard", "en1838")
    check("EN 1838 again: all met", wait(p, f"{CHECKS}.standard === 'en1838' && {CHECKS}.pass === 'true' && !{N('emergency/end_output')}", 20), p.ev(f"JSON.stringify({CHECKS})"))

    # the luminaire: a weaker one fails, the room's own luminaires
    typed("emergency/flux", 4)
    check("4 lm are too few: rows fail, the verdict says so", wait(p, f"{CHECKS}.pass === 'false' && parseInt({CHECKS}.failed) > 0", 20) and "✗" in p.ev(VERDICT), p.ev(VERDICT))
    check("the failing rows are marked", p.ev("document.querySelectorAll('.emergency-results .emergency-checks tr.is-error, .emergency-results .emergency-checks tr[data-tone=error]').length > 0")
          or "✗" in p.ev("document.querySelector('.emergency-results .emergency-checks').innerText"))
    check("the flux is in the link", f"emflux=4" in p.ev(HASH), p.ev(HASH)[-200:])
    typed("emergency/flux", 0)
    check("nothing typed: the file's own flux again", wait(p, f"!{HASH}.includes('emflux') && {VALUE('emergency/flux')} === '180' && {CHECKS}.pass === 'true'", 20), p.ev(VALUE("emergency/flux")))
    choose("emergency/luminaire", "room")
    check("the room's own luminaires at a share of their flux", wait(p, f"!!{N('emergency/pct')} && !{N('emergency/flux')} && {CHECKS}.luminaires === '60'", 20), p.ev(f"JSON.stringify({CHECKS})"))
    check("in the link", "eml=room" in p.ev(HASH) and "empct=10" in p.ev(HASH), p.ev(HASH)[-220:])
    check("rings on the room's luminaires, no squares", p.ev(f"[...{PLAN}.querySelectorAll('text')].filter(t => t.textContent === 'E').length") == 0)
    choose("emergency/luminaire", "route")
    wait(p, f"{CHECKS}.luminaires === '11'", 20)

    # the tools on the plan
    print(" a route and points by taps on the plan")
    to_plan(p)
    click("emergency/draw")
    check("drawing: finish or cancel", wait(p, f"!!{N('emergency/finish')} && !!{N('emergency/cancel')} && !{N('emergency/draw')}", 5))
    mouse(p, "mouseMoved", *room_point(p, 3.0, 12.0))
    check("the plan shows a crosshair", wait(p, f"{STAGE}.style.cursor === 'crosshair'", 4), p.ev(f"{STAGE}.style.cursor"))
    a, b = room_point(p, 2.0, 12.0), room_point(p, 8.0, 12.0)
    tap(p, *a)
    tap(p, *b)
    click("emergency/finish")
    check("two taps and Finish make a second route", wait(p, f"/_2\\.00,12\\.00;8\\.00,12\\.00~2\\.00/.test({HASH}) && !!{N('emergency/routes/r1/name')}", 8), p.ev(HASH)[-260:])
    check("it is checked like the first", wait(p, "document.querySelector('.emergency-results').innerText.includes('Route 2')", 20))
    click("emergency/draw")
    tap(p, *room_point(p, 3.0, 3.0))
    click("emergency/cancel")
    check("a route given up leaves nothing", wait(p, f"!!{N('emergency/draw')} && !{N('emergency/routes/r2/name')}", 5))
    click("emergency/routes/r1/remove")
    check("a route removed", wait(p, f"!{N('emergency/routes/r1/name')} && !/_2\\.00,12\\.00/.test({HASH})", 8), p.ev(HASH)[-200:])
    choose("emergency/place", "cp")
    check("a kind of point chosen: its hint, and Done", wait(p, f"!!{N('emergency/point_hint')} && !!{N('emergency/done')}", 5))
    to_plan(p)
    tap(p, *room_point(p, 0.0, 5.0))
    check("a tap on the wall places it, facing into the room", wait(p, f"/_cp:0\\.00,5\\.00,0(&|$)/.test({HASH}) && !!{N('emergency/points/p4/name')}", 8), p.ev(HASH)[-200:])
    check("the tool stays on until Done", p.ev(VALUE("emergency/place")) == "cp")
    click("emergency/done")
    check("Done", wait(p, f"{VALUE('emergency/place')} === 'off' && !{N('emergency/point_hint')}", 5), p.ev(VALUE("emergency/place")))
    check("the call point has its row", wait(p, "document.querySelector('.emergency-results').innerText.includes('Call point')", 20))
    click("emergency/points/p4/remove")
    check("a point removed", wait(p, f"!{N('emergency/points/p4/name')} && !{HASH}.includes('_cp:')", 8))
    shot(p, "tools")

    # the link brings it all back
    choose("emergency/standard", "gb55037")
    wait(p, f"{HASH}.includes('emstd=gb55037')", 8)
    link = p.ev("location.hash")
    p.open("/app/" + link, settle=10)
    N, TEXT, VALUE, choose, typed, click = tools(p, SIDE, "e/")
    check("a link brings the plan back", wait(p, f"{VALUE('emergency/standard')} === 'gb55037' && {CHECKS}.standard === 'gb55037' && {VALUE('emergency/routes/r0/place')} === 'stairs'", 40),
          p.ev(f"JSON.stringify([{VALUE('emergency/standard')}, {CHECKS}.standard])"))

    # the Light scene takes the plan with its emergency lighting
    opened = p.ev("(() => { const b = document.querySelector('.interior-open-scene [data-part=button]'); if (!b) return false; b.click(); return true; })()")
    check("the plan opens in the Light scene", opened and wait(p, "!!document.querySelector('.rt-scene')", 30))
    check("with its emergency section", wait(p, "!!document.querySelector('[data-screen=\"light-scene-panel\"] [data-node=\"emergency\"]')", 30))

    # planning off
    p.open(LANDING, settle=10)
    N, TEXT, VALUE, choose, typed, click = tools(p, SIDE, "e/")
    wait(p, f"{CHECKS}.luminaires === '11'", 40)
    click("emergency/enable", "input")
    check("planning off: nothing under the plan, nothing in the link", wait(p, f"!document.querySelector('.emergency-results .emergency-checks') && !{HASH}.includes('em=1') && !{N('emergency/standard')}", 8), p.ev(HASH)[-120:])
    check("and no switch of the view", p.ev("!document.querySelector('.interior-conditions')"))
    click("emergency/enable", "input")
    check("on again: the standard of the language", wait(p, f"!!{N('emergency/standard')} && {HASH}.includes('em=1')", 8))
    # German
    p.ev("(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => o.value === 'de') && [...s.options].some(o => o.value === 'en')); s.value = 'de'; s.dispatchEvent(new Event('change', {bubbles: true})); })()")
    check("in German", wait(p, f"{TEXT('emergency')}.includes('Notbeleuchtung') || {TEXT('emergency')}.includes('Fluchtweg')", 10), p.ev(TEXT("emergency"))[:120])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_itself():
    for q, how in [("", "in process"), ("&wire=1", "through JSON")]:
        print(f"== the planning by itself, {how}")
        p = browser.Page("wide", "en", viewport=(900, 1400))
        p.open(f"/app/?screen=emergency-planning{q}#l=10&w=8&h=3&em=1&emstd=en1838", settle=6)
        N, TEXT, VALUE, choose, typed, click = tools(p, ALONE, "")
        check("a link's room, the demo optic and what it reaches", wait(p, f"{TEXT('emergency/spacing_note')}.includes('3.0 m')", 40), p.ev(TEXT("emergency/spacing_note")))
        check("an open area of 80 m²", "80.0" in p.ev(TEXT("emergency/open_hint")), p.ev(TEXT("emergency/open_hint")))
        choose("emergency/standard", "gb55037")
        check("a standard with places is taken", wait(p, f"!!{N('emergency/room_place')} && !{N('emergency/open_hint')}", 8))
        click("emergency/draw")
        check("the route tool", wait(p, f"!!{N('emergency/finish')}", 5))
        click("emergency/cancel")
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()


if __name__ == "__main__":
    designer()
    by_itself()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the Interior designer's emergency lighting as shared fragments")
