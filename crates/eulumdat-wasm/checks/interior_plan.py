"""The Interior designer's plan is the shared screen `interior_plan` (eulumdat_app),
hosted in the old designer: luminaires, sensors and emergency luminaires dragged with
the mouse, the designer's tools (escape route, room outline) by taps on it, zoom; and
the screen by itself (`?screen=interior-plan`).

    python3 crates/eulumdat-wasm/checks/interior_plan.py [--shots]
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


def use(screen, prefix=""):
    """Where the plan is looked for: by itself (`interior-plan`), or as the part `p` of the
    Interior designer (`interior`)."""
    global PLAN, STAGE, H, NODE
    PLAN = f"document.querySelector('[data-screen=\"{screen}\"] [data-node=\"{prefix}plan\"]')"
    STAGE = f"{PLAN}.querySelector('[data-part=graphic]')"
    H = lambda hid: f"{PLAN}.querySelector('[data-handle=\"{hid}\"]')"
    NODE = lambda node: f"document.querySelector('[data-screen=\"{screen}\"] [data-node=\"{prefix}{node}\"]')"


use("interior-plan")
# the Interior designer's own nodes
D = lambda node: f"document.querySelector('[data-screen=\"interior\"] [data-node=\"{node}\"]')"
RESULTS = "(document.querySelector('.interior-results') || {innerText: ''}).innerText"
HASH = "decodeURIComponent(location.hash)"


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def centre(p, js):
    r = rect(p, js)
    return r and (r[0] + r[2] / 2, r[1] + r[3] / 2)


def mouse(p, kind, x, y, buttons=0, **more):
    args = {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if kind in ("mousePressed", "mouseReleased") else "none",
            "clickCount": more.pop("clicks", 1) if kind in ("mousePressed", "mouseReleased") else 0}
    args.update(more)
    p.send("Input.dispatchMouseEvent", args)


def drag(p, x0, y0, x1, y1, steps=8):
    mouse(p, "mouseMoved", x0, y0)
    mouse(p, "mousePressed", x0, y0, 1)
    for i in range(1, steps + 1):
        mouse(p, "mouseMoved", x0 + (x1 - x0) * i / steps, y0 + (y1 - y0) * i / steps, 1)
        p.pump(0.03)
    mouse(p, "mouseReleased", x1, y1, 0)
    p.pump(0.3)


def tap(p, x, y, clicks=1):
    mouse(p, "mouseMoved", x, y)
    mouse(p, "mousePressed", x, y, 1, clicks=clicks)
    mouse(p, "mouseReleased", x, y, 0, clicks=clicks)
    p.pump(0.25)


def room_point(p, x, y):
    """Page point of a room point (m): from the plan's facts and its stage."""
    box = rect(p, STAGE)
    world = json.loads(p.ev(f"JSON.stringify({PLAN}.__world || null)"))
    return box[0] + (x - world[0]) / world[2] * box[2], box[1] + (y - world[1]) / world[3] * box[3]


def learn_world(p, length=None, width=None):
    """The plan's world rectangle, as PlanFrame gives it (500 x 400 picture, 50 margin);
    the room's size from the designer's link when it is not given."""
    if length is None:
        h = p.ev(HASH)
        length, width = float(re.search(r"[?&]l=([0-9.]+)", h).group(1)), float(re.search(r"[?&]w=([0-9.]+)", h).group(1))
    scale = min(400.0 / length, 300.0 / width)
    ox, oy = 50 + (400 - length * scale) / 2, 50 + (300 - width * scale) / 2
    world = [-ox / scale, -oy / scale, 500 / scale, 400 / scale]
    p.ev(f"{PLAN}.__world = {json.dumps(world)}")
    return world


def shot(p, name, sel=".zonal-panel"):
    if not SHOTS:
        return
    box = p.ev("""(() => { const e = document.querySelector(%s); if (!e) return null; const r = e.getBoundingClientRect();
        return {x: r.left + scrollX, y: r.top + scrollY, w: r.width, h: r.height}; })()""" % json.dumps(sel))
    if not box:
        return
    clip = {"x": box["x"] - 6, "y": box["y"] - 6, "width": box["w"] + 12, "height": min(box["h"], 1100) + 12, "scale": 1}
    data = p.send("Page.captureScreenshot", {"format": "png", "clip": clip, "captureBeyondViewport": True})["data"]
    out = browser.out(f"interior_plan_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def scroll_to_plan(p):
    p.ev(f"{PLAN}.scrollIntoView({{block: 'center'}})")
    p.pump(0.4)


def hosted():
    print("== in the Interior designer: luminaires")
    use("interior", "p/")
    p = browser.Page("wide", "en")
    p.open("/app/#interior?preset=2&sample=demo-led-3000k&sensor=none", settle=10)
    check("the plan is the shared screen", wait(p, f"!!{PLAN} && !!{PLAN}.querySelector('.ui-graphic-base svg rect')", 30))
    count = int(p.ev(f"{PLAN}.dataset.luminaires") or 0)
    check("one handle per luminaire", count >= 6 and p.ev(f"{PLAN}.querySelectorAll('[data-handle^=l]').length") == count, str(count))
    check("the picture under them has no luminaires of its own", p.ev(f"{PLAN}.querySelectorAll('.ui-graphic-base svg circle').length") == 0)
    stage, picture = rect(p, STAGE), rect(p, f"{PLAN}.querySelector('.ui-graphic-base svg')")
    check("the picture fills the layer the luminaires lie in", all(abs(a - b) < 1 for a, b in zip(stage, picture)) and stage[3] <= 421, f"{stage} {picture}")
    # a luminaire of the grid lies on the room: inside the room's rectangle of the picture
    room = rect(p, f"{PLAN}.querySelector('.ui-graphic-base svg rect[stroke-width=\"2\"]')")
    dot = centre(p, H("l0"))
    check("a luminaire lies inside the drawn room", room and room[0] < dot[0] < room[0] + room[2] and room[1] < dot[1] < room[1] + room[3], f"{room} {dot}")
    check("the designer's table agrees", f"{count} (" in p.ev(RESULTS), p.ev(RESULTS)[:80])
    scroll_to_plan(p)
    wait(p, f"{HASH}.includes('l=')", 5)
    learn_world(p)
    c0 = centre(p, H("l0"))
    box = rect(p, STAGE)
    per_m = box[2] / json.loads(p.ev(f"JSON.stringify({PLAN}.__world)"))[2]
    drag(p, c0[0], c0[1], c0[0] + 1.0 * per_m, c0[1] + 0.5 * per_m)
    check("a dragged luminaire is in the link", wait(p, f"{HASH}.includes('lmove=')", 4), p.ev(HASH))
    m = re.search(r"lmove=([^&]+)", p.ev(HASH))
    moved = m.group(1) if m else ""
    c1 = centre(p, H("l0"))
    check("it is drawn where it was dropped", abs(c1[0] - (c0[0] + per_m)) < 2 and abs(c1[1] - (c0[1] + 0.5 * per_m)) < 2, f"{c0} {c1}")
    check("by a metre and half a metre", bool(re.match(r"\d+x\d+:\d+~0:\d+\.\d\d:\d+\.\d\d$", moved)), moved)
    check("the designer says it was moved by hand", "moved by hand" in p.ev(RESULTS))
    check("the move bar counts it", wait(p, f"({NODE('moved')} || {{innerText: ''}}).innerText.includes('1 moved')", 3))
    check("the grid's lines went with the move", p.ev(f"{PLAN}.querySelectorAll('.ui-graphic-base svg line').length") == 0)
    shot(p, "moved")
    # a reload keeps it
    link = p.ev("location.href")
    p.open(link.replace("http://localhost:8042", ""), settle=10)
    wait(p, f"!!{PLAN} && !!{H('l0')}", 30)
    scroll_to_plan(p)
    c2 = centre(p, H("l0"))
    check("a reload brings the luminaire back where it was put", wait(p, f"({NODE('moved')} || {{innerText: ''}}).innerText.includes('1 moved')", 6) and c2 is not None)
    p.ev(f"{NODE('reset')}.querySelector('[data-part=button]').click()")
    check("reset puts it back on the grid", wait(p, f"!{HASH}.includes('lmove=') && {PLAN}.querySelectorAll('.ui-graphic-base svg line').length > 0", 4), p.ev(HASH))
    # zoom: ctrl + wheel about a luminaire, then drag it
    learn_world(p)
    c0 = centre(p, H("l0"))
    mouse(p, "mouseWheel", c0[0], c0[1], deltaX=0, deltaY=-80, modifiers=2)
    cam = f"{PLAN}.querySelector('.ui-graphic-cam').style.transform"
    check("ctrl + wheel zooms the plan", wait(p, f"{cam}.includes('scale(')", 3), p.ev(cam))
    zoom = float(p.ev(f"{cam}.match(/scale\\(([0-9.]+)\\)/)[1]"))
    c0 = centre(p, H("l0"))
    drag(p, c0[0], c0[1], c0[0] + 0.5 * per_m * zoom, c0[1])
    m = re.search(r"lmove=[^~]+~0:([0-9.]+):([0-9.]+)", p.ev(HASH))
    check("a drag in the zoomed plan moves in metres", bool(m), p.ev(HASH))
    first = float(m.group(1)) if m else 0
    p.ev(f"{PLAN}.querySelector('[data-part=camera][data-key=reset]').click()")
    p.pump(0.3)
    p.ev(f"{NODE('reset')}.querySelector('[data-part=button]').click()")
    wait(p, f"!{HASH}.includes('lmove=')", 4)
    c_grid = centre(p, H("l0"))
    box = rect(p, STAGE)
    world = json.loads(p.ev(f"JSON.stringify({PLAN}.__world)"))
    x_grid = world[0] + (c_grid[0] - box[0]) / box[2] * world[2]
    check("by half a metre", abs(first - (x_grid + 0.5)) < 0.03, f"{first} vs {x_grid} + 0.5")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def sensors_and_emergency():
    print("== sensors and emergency luminaires")
    use("interior", "p/")
    p = browser.Page("wide", "en")
    p.open("/app/#interior?preset=2&sample=demo-led-3000k&sensor=demo0&em=1&eml=route&emstd=en1838", settle=12)
    check("the plan with the designer's layers", wait(p, f"!!{PLAN} && !!{PLAN}.querySelector('.ui-graphic-base svg')", 30))
    check("what can be moved is offered", wait(p, f"!!{NODE('moving')} && {NODE('moving')}.querySelectorAll('[data-part=option]').length === 3", 15),
          p.ev(f"({NODE('moving')} || {{innerText: 'none'}}).innerText"))
    scroll_to_plan(p)
    wait(p, f"{HASH}.includes('l=')", 5)
    learn_world(p)
    box = rect(p, STAGE)
    per_m = box[2] / json.loads(p.ev(f"JSON.stringify({PLAN}.__world)"))[2]
    p.ev(f"{NODE('moving')}.querySelector('[data-part=option][data-key=sensor]').click()")
    check("the sensors get the handles", wait(p, f"{PLAN}.querySelectorAll('[data-handle^=\"sensor:\"]').length > 0 && {PLAN}.querySelectorAll('[data-handle^=l]').length === 0", 4))
    check("the luminaires are still drawn", p.ev(f"{PLAN}.querySelectorAll('.ui-g-dot').length") == int(p.ev(f"{PLAN}.dataset.luminaires")))
    s0 = centre(p, H("sensor:0"))
    drag(p, s0[0], s0[1], s0[0] + 0.8 * per_m, s0[1] + 0.4 * per_m)
    check("a dragged sensor is in the link", wait(p, f"{HASH}.includes('smove=')", 4), p.ev(HASH))
    s1 = centre(p, H("sensor:0"))
    check("and stays where it was dropped", s1 and abs(s1[0] - (s0[0] + 0.8 * per_m)) < 3 and abs(s1[1] - (s0[1] + 0.4 * per_m)) < 3, f"{s0} {s1}")
    p.ev(f"{NODE('moving')}.querySelector('[data-part=option][data-key=emergency]').click()")
    check("the emergency luminaires get the handles", wait(p, f"{PLAN}.querySelectorAll('[data-handle^=\"emergency:\"]').length > 0", 4))
    e0 = centre(p, H("emergency:0"))
    drag(p, e0[0], e0[1], e0[0] - 0.6 * per_m, e0[1] + 0.6 * per_m)
    check("a dragged emergency luminaire is in the link", wait(p, f"{HASH}.includes('emmove=')", 4), p.ev(HASH))
    check("the bar counts both", wait(p, f"({NODE('moved')} || {{innerText: ''}}).innerText.includes('2 moved')", 3), p.ev(f"({NODE('moved')} || {{innerText: ''}}).innerText"))
    shot(p, "layers")
    p.ev(f"{NODE('reset')}.querySelector('[data-part=button]').click()")
    check("reset puts all back", wait(p, f"!{HASH}.includes('smove=') && !{HASH}.includes('emmove=')", 4), p.ev(HASH))
    # the emergency view: the luminaires are rings, the floor is shown in the emergency light
    p.ev(f"{D('conditions')}.querySelector('[data-part=option][data-key=emergency]').click()")
    check("emergency view: the floor map under the plan", wait(p, f"{PLAN}.querySelectorAll('.ui-graphic-base svg rect').length > 50", 8),
          str(p.ev(f"{PLAN}.querySelectorAll('.ui-graphic-base svg rect').length")))
    p.ev(f"{D('conditions')}.querySelector('[data-part=option][data-key=normal]').click()")
    p.pump(0.5)

    print(" the designer's tools take the taps")
    # an escape route: two taps, the second twice
    drawn = p.ev("(() => { const b = [...document.querySelectorAll('button')].find(b => b.innerText.includes('Draw an escape route')); if (!b) return false; b.click(); return true; })()")
    check("the route tool is there", drawn)
    scroll_to_plan(p)
    # (over a luminaire: with the tool on it is not a handle, the tap is the tool's)
    lum = centre(p, f"{PLAN}.querySelector('.ui-g-dot')")
    mouse(p, "mouseMoved", lum[0], lum[1])
    check("the plan shows a crosshair, also over a luminaire", wait(p, f"{STAGE}.style.cursor === 'crosshair'", 3), p.ev(f"{STAGE}.style.cursor"))
    check("nothing can be grabbed while the tool is on", p.ev(f"{PLAN}.querySelectorAll('[data-handle]').length") == 0)
    a, b = room_point(p, 1.0, 1.0), room_point(p, 7.0, 1.0)
    tap(p, *a)
    tap(p, *b)
    tap(p, *b, clicks=2)
    check("two taps and a double tap make a route", wait(p, f"/emr=1\\.00,1\\.00;7\\.00,1\\.00~/.test({HASH})", 5), p.ev(HASH))
    check("the tool is off again", wait(p, f"{STAGE}.style.cursor !== 'crosshair'", 3))
    # the room's outline: corners by taps, closed on the first
    started = p.ev(f"(() => {{ const b = {D('room/outline')}; const e = b && b.querySelector('[data-part=button]'); if (!e) return false; e.click(); return true; }})()")
    check("the outline tool is there", started)
    scroll_to_plan(p)
    corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (5.0, 4.0), (5.0, 8.0), (0.0, 8.0)]
    for c in corners:
        tap(p, *room_point(p, *c))
    check("the corners are drawn as they are set", wait(p, f"{PLAN}.querySelectorAll('.ui-graphic-over polyline').length === 1 && {PLAN}.querySelectorAll('.ui-g-dot').length >= 6", 3),
          str(p.ev(f"{PLAN}.querySelectorAll('.ui-g-dot').length")))
    tap(p, *room_point(p, 0.0, 0.0))
    check("the first corner closes the outline", wait(p, f"{HASH}.includes('shape=')", 5), p.ev(HASH))
    check("the plan draws the L-shaped room", wait(p, f"!!{PLAN}.querySelector('.ui-graphic-base svg #room-floor-clip')", 5))
    check("and the tool's drawing is gone", p.ev(f"{PLAN}.querySelectorAll('.ui-graphic-over polyline').length") == 0)
    shot(p, "shape")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== the screen by itself")
    use("interior-plan")
    for q in ["", "&wire=1"]:
        p = browser.Page("wide", "en")
        p.open(f"/app/?screen=interior-plan{q}#l=12&w=8", settle=4)
        check("it opens with the link's room", wait(p, f"!!{PLAN} && !!{H('l0')} && !!{NODE('length')}", 30))
        check("the room's size on its sliders", p.ev(f"{NODE('length')}.querySelector('input').value") == "12" and p.ev(f"{NODE('width')}.querySelector('input').value") == "8")
        u0 = p.ev(f"{NODE('uniformity')}.innerText")
        learn_world(p, 12.0, 8.0)
        scroll_to_plan(p)
        box = rect(p, STAGE)
        per_m = box[2] / json.loads(p.ev(f"JSON.stringify({PLAN}.__world)"))[2]
        c0 = centre(p, H("l0"))
        drag(p, c0[0], c0[1], c0[0] + 2.0 * per_m, c0[1] + 1.5 * per_m, steps=20)
        check("a drag changes the results as it goes", wait(p, f"{NODE('uniformity')}.innerText !== {json.dumps(u0)}", 3), u0)
        check("and the address", wait(p, f"{HASH}.includes('lmove=')", 3), p.ev(HASH))
        if not q:
            shot(p, "alone", "[data-screen=\"interior-plan\"]")
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()


hosted()
sensors_and_emergency()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
