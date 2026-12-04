"""The Interior tab's whole floor is the shared screen `interior` of eulumdat_app with its floor part
(`f/…`; the old Leptos floor view is gone): plans read (DXF, vector PDF, a picture with its scale
set by two points, an IFC storey, a sketch whose texts are read, a flat with fixtures), rooms found,
picked and designed, escape routes laid out and checked, the floor saved as glTF, OBJ, IFC, a
report and opened in the Light scene; the floor kept over a reload, while other tabs are shown, and
opened from the project menu.

    python3 crates/eulumdat-wasm/checks/floor.py
"""
import glob, json, os, re, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
FIX = os.path.join(ROOT, "crates", "eulumdat-digitize", "tests", "fixtures", "floorplan")
FZK = os.path.abspath(os.path.join(ROOT, "..", "bimifc", "ifc", "AC20-FZK-Haus.ifc"))
KELLER = os.path.join(ROOT, "tmp", "floorplans", "keller.jpg")
S = '[data-screen="interior"]'

fails = []
# the plan file's lines are drawn (one path per line width in the base picture)
PLAN_DRAWN = f"[...document.querySelectorAll('{S} [data-node=\"f/plan\"] .ui-graphic-base path')].some(e => (e.getAttribute('d') || '').length > 1000)"


def check(what, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + what + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        fails.append(what)


def n(node):
    return f'{S} [data-node="{node}"]'


def wait(p, js, secs=10):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


def exists(p, node):
    return p.ev(f"!!document.querySelector('{n(node)}')")


def press(p, node):
    return p.ev(f"""(() => {{ const e = document.querySelector('{n(node)}');
        const b = e && (e.matches('button') ? e : e.querySelector('button')); if (!b || b.disabled) return false;
        b.click(); return true; }})()""")


def choose(p, node, key):
    """A choice: a menu (select) or its options (segmented, chips)."""
    return p.ev(f"""(() => {{ const e = document.querySelector('{n(node)}'); if (!e) return false;
        const s = e.querySelector('select');
        if (s) {{ s.value = {json.dumps(key)}; s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }}
        const o = e.querySelector('[data-part=option][data-key="{key}"]'); if (!o) return false; o.click(); return true; }})()""")


def options(p, node):
    return p.ev(f"[...document.querySelectorAll('{n(node)} option')].map(o => o.text)") or []


def type_in(p, node, value):
    return p.ev(f"""(() => {{ const i = document.querySelector('{n(node)} input'); if (!i) return false; i.focus();
        i.value = {json.dumps(str(value))}; i.dispatchEvent(new Event('input', {{bubbles: true}}));
        i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); return true; }})()""")


def fact(p, node, key):
    return p.ev(f"(document.querySelector('{n(node)}') || {{dataset: {{}}}}).dataset[{json.dumps(key)}] || ''")


def text(p, node):
    return p.ev(f"(document.querySelector('{n(node)}') || {{innerText: ''}}).innerText") or ""


def set_files(p, node, paths):
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{n(node)} input[type=file]"})
    if not found.get("nodeId"):
        return False
    p.send("DOM.setFileInputFiles", {"files": paths, "nodeId": found["nodeId"]})
    return True


def rooms(p):
    """The room table: name (without the fixtures' icons) → its cells."""
    rows = p.ev(f"""[...document.querySelectorAll('{n("f/rooms")} tr[data-key]')].filter(r => r.dataset.key !== 'totals')
        .map(r => [r.dataset.key, [...r.children].map(td => td.innerText.trim())])""") or []
    out = {}
    for key, cells in rows:
        name = re.sub(r"[^\w./ äöüßÄÖÜ-]+$", "", cells[0]).strip()
        out[name] = {"key": key, "cells": cells}
    return out


def room_count(p):
    return p.ev(f"[...document.querySelectorAll('{n('f/rooms')} tr[data-key]')].filter(r => r.dataset.key !== 'totals').length") or 0


def scale_from(p):
    return fact(p, "f/scale", "from")


def plan_into_view(p):
    p.ev(f"document.querySelector('{n('f/plan')}').scrollIntoView({{block: 'center'}})")
    p.pump(0.6)


def at(p, x, y):
    """The screen point of floor metres (x, y) on the plan."""
    return p.ev(f"""(() => {{ const o = document.querySelector('{n("f/plan")} .ui-graphic-over'); if (!o) return null;
        const r = o.getBoundingClientRect(); const v = o.viewBox.baseVal;
        return [r.left + ({x} - v.x) / v.width * r.width, r.top + ({y} - v.y) / v.height * r.height]; }})()""")


def click_at(p, x, y):
    xy = at(p, x, y)
    if not xy:
        return False
    for t in ("mouseMoved", "mousePressed", "mouseReleased"):
        p.send("Input.dispatchMouseEvent", {"type": t, "x": xy[0], "y": xy[1], "button": "left",
                                            "buttons": 1 if t == "mousePressed" else 0, "clickCount": 1})
        p.pump(0.05)
    p.pump(0.5)
    return True


def open_floor_view(p, url="/app/#interior?floor=1"):
    p.open(url, settle=10)
    return wait(p, f"!!document.querySelector('{n('f/open')}')", 20)


def plan_file(p, name):
    set_files(p, "f/open", [os.path.join(FIX, name)])


def downloads_to(p, folder):
    os.makedirs(folder, exist_ok=True)
    for f in glob.glob(os.path.join(folder, "*")):
        os.remove(f)
    p.send("Page.setDownloadBehavior", {"behavior": "allow", "downloadPath": folder})


def downloaded(folder, pattern, secs=20, p=None):
    for _ in range(int(secs * 2)):
        found = [f for f in glob.glob(os.path.join(folder, pattern)) if not f.endswith(".crdownload")]
        if found:
            return found[0]
        if p:
            p.pump(0.5)
    return None


def dxf_floor():
    print("== a DXF floor: rooms found, designed, picked; kept over a reload and while away")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/#tab=interior", settle=10)
    check("the Interior tab has One room | Whole floor", wait(p, f"!!document.querySelector('{n('modes')}')", 20))
    choose(p, "modes", "floor")
    check("the whole floor is the shared screen's floor part", wait(p, f"!!document.querySelector('{n('f/open')}')", 10))
    check("the old floor view is gone", p.ev("!document.querySelector('.floor-file, .interior-mode-floor')"))
    plan_file(p, "floor_mm.dxf")
    check("DXF read, scale from its units", wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'units:mm'", 20),
          scale_from(p))
    press(p, "f/find")
    check("12 rooms found", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '12'", 30),
          fact(p, "f/rooms", "rooms"))
    r = rooms(p)
    check("named from their stamps", {"Büro 1.01", "Großraum 1.10", "Flur 1.00"} <= set(r), list(r))
    types = {k: v["cells"][1] for k, v in r.items()}
    check("types guessed: office, corridor, restroom, meeting, open office",
          types.get("Büro 1.01") == "Private Office" and types.get("Flur 1.00") == "Corridor"
          and types.get("WC 1.08") == "Restroom" and types.get("Besprechung 1.04") == "Conference Room"
          and types.get("Großraum 1.10") == "Open Office", types)
    areas = {k: v["cells"][2] for k, v in r.items()}
    check("areas as stamped", areas.get("Büro 1.01") == "21.1" and areas.get("Großraum 1.10") == "106.6", areas)
    check("totals: 12 rooms, luminaires, watts",
          fact(p, "f/rooms", "rooms") == "12" and int(fact(p, "f/rooms", "count") or 0) > 12
          and float(fact(p, "f/rooms", "watts") or 0) > 0, p.ev(f"JSON.stringify(document.querySelector('{n('f/rooms')}').dataset)"))
    drawn = p.ev(f"""[document.querySelectorAll('{n("f/plan")} .ui-graphic-over polygon').length,
        document.querySelectorAll('{n("f/plan")} .ui-graphic-over circle, {n("f/plan")} .ui-g-dot').length]""")
    check("rooms drawn on the plan with their luminaires", drawn and drawn[0] >= 12 and drawn[1] > 12, drawn)
    # a room chosen in the table, designed, back on the floor
    p.ev(f"document.querySelector('{n('f/rooms')} tr[data-key=\"{r['Büro 1.01']['key']}\"]').click()")
    check("a room chosen: its fields", wait(p, f"!!document.querySelector('{n('f/room/design')}')", 8))
    press(p, "f/room/design")
    check("the room in the designer", wait(p, f"!!document.querySelector('{n('floor_back')}') && !!document.querySelector('{n('room/target')} input')", 10))
    hash_ = p.ev("location.hash") or ""
    check("its own link (4.14 × 5.10 m)", "l=4.14" in hash_ and "w=5.10" in hash_, hash_)
    type_in(p, "room/target", 750)
    p.pump(1.0)
    press(p, "floor_back")
    check("back on the floor", wait(p, f"!!document.querySelector('{n('f/rooms')}')", 10))
    em = rooms(p).get("Büro 1.01", {}).get("cells", [""] * 7)[6]
    check("the floor follows the designer (target 750)", em.endswith("/ 750"), em)
    # a reload: the floor from the project, with its plan and the room's design
    p.pump(2.0)
    open_floor_view(p)
    check("after a reload: the floor from the project", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '12'", 30))
    check("…with its plan", wait(p, PLAN_DRAWN, 20))
    em = rooms(p).get("Büro 1.01", {}).get("cells", [""] * 7)[6]
    check("…and the room's design", em.endswith("/ 750"), em)
    # all rooms removed (two presses), one picked with a click in the open office
    press(p, "f/clear")
    p.pump(0.4)
    press(p, "f/clear")
    check("all rooms removed (two presses)", wait(p, f"!document.querySelector('{n('f/rooms')}')", 8))
    press(p, "f/pick")
    check("the pick tool", wait(p, f"(document.querySelector('{n('f/plan')}') || {{dataset: {{}}}}).dataset.tool === 'pick'", 5),
          fact(p, "f/plan", "tool"))
    plan_into_view(p)
    click_at(p, 19.0, 11.0)
    check("one click in the open office → that room", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '1'", 10)
          and list(rooms(p)) == ["Großraum 1.10"], list(rooms(p)))
    # away (another tab) and back: the floor as it was left
    p.pump(1.5)
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'Info').click()")
    p.pump(1.5)
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.includes('Interior')).click()")
    check("another tab and back: the floor as it was left",
          wait(p, f"!!document.querySelector('{n('f/rooms')}')", 10) and list(rooms(p)) == ["Großraum 1.10"], list(rooms(p)))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def other_plans():
    print("== a vector PDF, a picture scaled by two points, an IFC storey")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    check("the floor", open_floor_view(p))
    plan_file(p, "floor_1-100.pdf")
    check("PDF: scale from the note 1:100", wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'note:100'", 20),
          scale_from(p))
    press(p, "f/find")
    check("PDF: 12 rooms", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '12'", 30), list(rooms(p)))
    # the picture: a new floor, scale unknown, set by two points 32 m apart
    # (the building's outer corners at 5 m / 6 m from the sheet's corner at
    # 1:100, placed at 30 m over the picture's width of 42 m)
    press(p, "f/new")
    p.pump(0.8)
    plan_file(p, "floor_100dpi.png")
    check("picture: scale not known", wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'unknown'", 20),
          scale_from(p))
    p.pump(2.0)
    check("a new floor: no rooms from the last one", not exists(p, "f/rooms"))
    k = 30.0 / 42.0
    press(p, "f/set_scale")
    p.pump(0.4)
    plan_into_view(p)
    click_at(p, 5.0 * k, 6.0 * k)
    click_at(p, 37.0 * k, 6.0 * k)
    check("two points: the distance asked", wait(p, f"!!document.querySelector('{n('f/distance')} input')", 6), fact(p, "f/plan", "points"))
    type_in(p, "f/distance", 32)
    p.pump(0.4)
    press(p, "f/apply")
    check("picture: scale set by two points", wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'points'", 8),
          scale_from(p))
    press(p, "f/find")
    wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms >= 10", 30)
    areas = [float(v["cells"][2]) for v in rooms(p).values() if v["cells"][2]]
    check("picture: the rooms at their size (open office ~107 m², offices ~21–22 m²)",
          any(95 < a < 112 for a in areas) and sum(1 for a in areas if 19 < a < 24) >= 4 and len(areas) >= 10, areas)
    if os.path.exists(FZK):
        press(p, "f/new")
        p.pump(0.8)
        set_files(p, "f/open", [FZK])
        check("IFC: its storeys offered", wait(p, f"!!document.querySelector('{n('f/take')}')", 90))
        press(p, "f/take")
        check("IFC: the ground floor's 6 rooms", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '6'", 20),
              list(rooms(p)))
    else:
        print("  (no FZK-Haus model beside the repository: IFC part skipped)")
    p.pump(2.0)
    open_floor_view(p)
    check("after a reload: the floor last worked on", wait(p, f"!!document.querySelector('{n('f/rooms')}')", 20), list(rooms(p)))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def escape_and_3d():
    print("== escape routes over the floor, the floor in 3D, its report")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    check("the floor", open_floor_view(p))
    plan_file(p, "floor_mm.dxf")
    wait(p, f"!!document.querySelector('{n('f/find')}') && (document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'units:mm'", 20)
    press(p, "f/find")
    check("12 rooms", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '12'", 30))
    p.ev(f"(() => {{ const d = document.querySelector('{n('f/escape')}'); if (d && d.tagName === 'DETAILS') d.open = true; }})()")
    p.ev(f"(() => {{ const b = document.querySelector('{n('f/escape')} [data-part=fold]'); if (b && b.getAttribute('aria-expanded') === 'false') b.click(); }})()")
    p.pump(0.5)
    press(p, "f/escape/start")
    check("emergency lighting started", wait(p, f"!!document.querySelector('{n('f/escape/route')}')", 8))
    check("EN 1838:2013 chosen", choose(p, "f/escape/standard", "en1838"))
    p.pump(0.6)
    plan_into_view(p)

    def route(points):
        press(p, "f/escape/route")
        p.pump(0.3)
        for x, y in points:
            click_at(p, x, y)
        press(p, "f/escape/finish")
        p.pump(0.6)

    route([(0.8, 6.5), (31.2, 6.5)])
    route([(16.5, 6.5), (16.5, 12.5), (24.0, 12.5)])

    def items(prefix):
        return p.ev(f"[...document.querySelectorAll('{n('f/escape/items')} [data-node]')].map(e => e.dataset.node).filter(id => /^f\\/escape\\/items\\/{prefix}\\d+$/.test(id)).length") or 0

    check("two routes drawn", items("r") == 2, items("r"))

    def point(kind, x, y):
        choose(p, "f/escape/point", kind)
        p.pump(0.3)
        click_at(p, x, y)

    point("ex", 0.4, 6.5)
    point("ex", 31.6, 6.5)
    point("fe", 20.0, 13.6)
    check("three points placed", items("p") == 3, items("p"))
    check("placed and checked", wait(p, f"!!document.querySelector('{n('f/escape/summary')}')", 40))
    lum, doors, failed = (fact(p, "f/escape/summary", k) for k in ("luminaires", "doors", "failed"))
    check("emergency luminaires over the floor", int(lum or 0) >= 8, lum)
    check("one door on the routes (corridor → open office)", doors == "1", doors)
    check("all requirements met", failed == "0", text(p, "f/escape/checks")[:300])
    rows = p.ev(f"document.querySelectorAll('{n('f/escape/checks')} tr[data-key]').length") or 0
    check("the check table", rows >= 5, rows)
    choose(p, "f/escape/view", "emergency")
    check("emergency view: the floor in false colours",
          wait(p, f"document.querySelectorAll('{n('f/plan')} .ui-graphic-base rect').length > 50", 20),
          p.ev(f"document.querySelectorAll('{n('f/plan')} .ui-graphic-base rect').length"))
    choose(p, "f/escape/view", "normal")
    choose(p, "f/escape/standard", "gb55037")
    check("another standard checked", wait(p, f"(document.querySelector('{n('f/escape/summary')}') || {{dataset: {{}}}}).dataset.luminaires > 0", 30)
          and p.ev(f"document.querySelector('{n('f/escape/standard')} select').value") == "gb55037")
    choose(p, "f/escape/standard", "en1838")
    wait(p, f"(document.querySelector('{n('f/escape/summary')}') || {{dataset: {{}}}}).dataset.failed === '0'", 30)
    em_count = int(fact(p, "f/escape/summary", "luminaires") or 0)
    # the floor as files, its report
    folder = browser.out("floor_downloads")
    downloads_to(p, folder)
    p.ev(f"(() => {{ const b = document.querySelector('{n('f/model')} [data-part=fold]'); if (b && b.getAttribute('aria-expanded') === 'false') b.click(); }})()")
    for node in ("f/model/glb", "f/model/obj", "f/model/ifc"):
        press(p, node)
        p.pump(1.2)
    glb = downloaded(folder, "*.glb", p=p)
    check("glTF saved", glb and open(glb, "rb").read(4) == b"glTF", glb)
    zp = downloaded(folder, "*.zip", p=p)
    names = zipfile.ZipFile(zp).namelist() if zp else []
    check("OBJ zip with its materials", any(x.endswith(".obj") for x in names) and any(x.endswith(".mtl") for x in names), names)
    ifc = downloaded(folder, "*.ifc", p=p)
    body = open(ifc, encoding="utf-8", errors="replace").read() if ifc else ""
    check("IFC saved", body.startswith("ISO-10303-21"), ifc)
    check("IFC: the 12 rooms as spaces", body.count("IFCSPACE(") == 12, body.count("IFCSPACE("))
    check("IFC: the emergency luminaires", body.count("SECURITYLIGHTING") + body.count("Pset_LightFixtureTypeSecurityLighting") >= 1 and em_count > 0,
          (em_count, body.count("IFCLIGHTFIXTURE(")))
    check("IFC: the door on the route and the two exits", body.count("IFCDOOR(") == 3, body.count("IFCDOOR("))
    press(p, "f/report")
    pdf = downloaded(folder, "*.pdf", secs=90, p=p)
    check("the floor report (PDF)", pdf and open(pdf, "rb").read(4) == b"%PDF", pdf)
    # the Light scene, and back: the floor as it was left
    press(p, "f/model/scene")
    check("the floor opens in the Light scene", wait(p, "!!document.querySelector('.rt-scene') && document.querySelector('.rt-scene').innerText.includes('Floor 1')", 30),
          p.ev("location.hash"))
    p.pump(2.0)
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.includes('Interior')).click()")
    check("back from the Light scene: routes and points as they were",
          wait(p, f"!!document.querySelector('{n('f/escape/items')}')", 10) and items("r") == 2 and items("p") == 3, (items("r"), items("p")))
    p.pump(2.0)
    open_floor_view(p)
    check("after a reload: routes and points kept", wait(p, f"!!document.querySelector('{n('f/escape/items')}')", 20)
          and items("r") == 2 and items("p") == 3, (items("r"), items("p")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def reading():
    print("== a sketch not to scale: its texts read, its dimensions stretch it")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    check("the floor", open_floor_view(p))
    plan_file(p, "sketch_not_to_scale.png")
    check("picture: scale not known", wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'unknown'", 20), scale_from(p))
    check("the read button", wait(p, f"!!document.querySelector('{n('f/read')}')", 5))
    press(p, "f/read")
    check("texts read, not to scale: four dimensions", wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'dims-stretch:4'", 150),
          [scale_from(p), text(p, "f/status")])
    tiles = p.ev(f"document.querySelectorAll('{n('f/plan')} .ui-graphic-base image').length")
    check("the picture in stretched tiles", tiles and tiles >= 4, tiles)
    press(p, "f/find")
    wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms >= 2", 30)
    r = {k: float(v["cells"][2]) for k, v in rooms(p).items()}
    check("two rooms, named, at their written size",
          len(r) == 2 and abs(r.get("Hobby", 0) - 12.6) < 0.4 and abs(r.get("Vorrat", 0) - 10.1) < 0.35, r)
    press(p, "f/pick")
    plan_into_view(p)
    click_at(p, 1.6, 2.1)
    check("the hatched part is no room", wait(p, f"(document.querySelector('{n('f/status')}') || {{innerText: ''}}).innerText.includes('hatched')", 6),
          text(p, "f/status"))
    check("still two rooms", room_count(p) == 2, room_count(p))
    first = list(rooms(p).values())[0]["key"]
    p.ev(f"document.querySelector('{n('f/rooms')} tr[data-key=\"{first}\"]').click()")
    wait(p, f"!!document.querySelector('{n('f/room/type')}')", 6)
    kinds = options(p, "f/room/type")
    check("room types: living room and bedroom", "Living Room" in kinds and "Bedroom" in kinds, kinds)
    p.pump(2.0)
    open_floor_view(p)
    check("after a reload: still not to scale", wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'dims-stretch:4'", 30), scale_from(p))
    check("…the rooms kept", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '2'", 10))
    if os.path.exists(KELLER):
        p.ev("localStorage.setItem('eulumdat_ocr_auto', '1')")
        open_floor_view(p)
        press(p, "f/new")
        p.pump(0.8)
        set_files(p, "f/open", [KELLER])
        check("cellar: read as it opens", wait(p, f"((document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from || '').startsWith('dims')", 150), scale_from(p))
        press(p, "f/find")
        wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms >= 2", 30)
        r = {k: float(v["cells"][2]) for k, v in rooms(p).items()}
        check("cellar: Keller 1 and Keller 2",
              len(r) == 2 and abs(r.get("Keller 1", 0) - 11.7) < 0.4 and abs(r.get("Keller 2", 0) - 11.7) < 0.5, r)
        p.ev("localStorage.removeItem('eulumdat_ocr_auto')")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def fixtures():
    print("== a flat: fixtures belong to their rooms")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    check("the floor", open_floor_view(p))
    plan_file(p, "flat.svg")
    wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'note:50'", 20)
    press(p, "f/find")
    check("three rooms", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '3'", 30), list(rooms(p)))
    want = {"Bad/WC": (7.9, "Restroom", {"bathtub", "shower", "toilet", "washbasin"}),
            "WC": (4.3, "Restroom", {"toilet", "washbasin"}),
            "Küche": (10.8, "Kitchen", {"hob", "sink", "worktop", "appliance"})}
    for name, (area, kind, things) in want.items():
        row = rooms(p).get(name)
        got = None
        if row:
            p.ev(f"document.querySelector('{n('f/rooms')} tr[data-key=\"{row['key']}\"]').click()")
            wait(p, f"!!document.querySelector('{n('f/room/fixtures')}')", 5)
            got = set(filter(None, fact(p, "f/room/fixtures", "kinds").split(",")))
        check(f"{name}: {area} m² wall to wall, {kind}, its fixtures",
              row and abs(float(row["cells"][2]) - area) < 0.15 and row["cells"][1] == kind and got == things, (row and row["cells"][:3], got))
    dashed = p.ev(f"document.querySelectorAll('{n('f/plan')} .ui-graphic-over [stroke-dasharray]').length")
    check("fixtures drawn on the plan", dashed == 10, dashed)
    p.pump(2.0)
    open_floor_view(p)
    check("after a reload: fixtures kept", wait(p, f"document.querySelectorAll('{n('f/plan')} .ui-graphic-over [stroke-dasharray]').length === 10", 20))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def from_the_menu():
    print("== two floors; one opened from the project menu while the other is shown")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    check("the floor", open_floor_view(p))
    plan_file(p, "flat.svg")
    wait(p, f"(document.querySelector('{n('f/scale')}') || {{dataset: {{}}}}).dataset.from === 'note:50'", 20)
    press(p, "f/find")
    wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '3'", 30)
    p.pump(2.0)
    press(p, "f/new")
    check("a new empty floor", wait(p, f"!document.querySelector('{n('f/rooms')}')", 6))
    p.pump(2.0)
    p.ev("[...document.querySelectorAll('button')].find(b => b.innerText.includes('📁')).click()")
    p.pump(0.6)
    sections = p.ev("[...document.querySelectorAll('.templates-dropdown .menu-section')].map(s => s.innerText)") or []
    check("📁 menu: a Floors section", any("Floors" in s for s in sections), sections)
    p.ev("""(() => { const s = [...document.querySelectorAll('.templates-dropdown .menu-section')].find(s => s.innerText.includes('Floors'));
        let e = s && s.nextElementSibling; while (e && !e.classList.contains('menu-item')) e = e.nextElementSibling; if (e) e.click(); })()""")
    check("opened from the menu: the floor with its rooms", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '3'", 15),
          list(rooms(p)))
    check("…and its plan", wait(p, PLAN_DRAWN, 15))
    # from another tab
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'Info').click()")
    p.pump(1.0)
    press_menu = "[...document.querySelectorAll('button')].find(b => b.innerText.includes('📁')).click()"
    p.ev(press_menu)
    p.pump(0.6)
    p.ev("""(() => { const s = [...document.querySelectorAll('.templates-dropdown .menu-section')].find(s => s.innerText.includes('Floors'));
        let e = s && s.nextElementSibling; while (e && !e.classList.contains('menu-item')) e = e.nextElementSibling; if (e) e.click(); })()""")
    check("opened from the menu on another tab: the Interior tab's floor", wait(p, f"(document.querySelector('{n('f/rooms')}') || {{dataset: {{}}}}).dataset.rooms === '3'", 15),
          p.ev("location.hash"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    only = sys.argv[1:]
    for part in (dxf_floor, other_plans, escape_and_3d, reading, fixtures, from_the_menu):
        if not only or part.__name__ in only:
            part()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the whole floor is the shared screen's")
