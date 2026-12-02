"""The luminaire's diagrams and its validation are the shared screens `diagrams` and
`validation` (eulumdat_app): as pages of the editor's tabs, as cards of the dashboard's
detail row and its zoom overlay, and by themselves. Driven as a user does.

    python3 crates/eulumdat-wasm/checks/diagrams.py [--shots]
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


PAGE = ".diagram-page [data-screen=\"diagrams\"]"
N = lambda node, root=PAGE: f"document.querySelector('{root} [data-node=\"{node}\"]')"
TEXT = lambda node, root=PAGE: f"(({N(node, root)} || {{innerText: ''}}).innerText || '').trim()"
VIEW = lambda root=PAGE: f"(({N('diagram', root)} || {{dataset: {{}}}}).dataset.view || '')"
SVG = lambda root=PAGE: f"(({N('diagram', root)} || document.createElement('i')).querySelector('.ui-graphic-base svg') || {{outerHTML: ''}}).outerHTML"
CAM = lambda root=PAGE: f"(() => {{ const c = {N('diagram', root)}.querySelector('.ui-graphic-cam'); return c ? (c.style.transform || 'none') : 'no camera'; }})()"


def click(p, node, sel="[data-part]", root=PAGE):
    return p.ev(f"(() => {{ const n = {N(node, root)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")


def slide(p, node, value, root=PAGE):
    """Drag a slider to a value: pointer down, input events on the way, change."""
    return p.ev(f"""(() => {{ const e = {N(node, root)}.querySelector('input[type=range]'); if (!e) return false;
        window.__slider = e; e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}}));
        const from = parseFloat(e.value), to = {value};
        for (let i = 1; i <= 6; i++) {{ e.value = String(from + (to - from) * i / 6); e.dispatchEvent(new Event('input', {{bubbles: true}})); }}
        e.dispatchEvent(new Event('change', {{bubbles: true}})); return true; }})()""")


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0, **more):
    args = {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if kind in ("mousePressed", "mouseReleased") else "none",
            "clickCount": 1 if kind in ("mousePressed", "mouseReleased") else 0}
    args.update(more)
    p.send("Input.dispatchMouseEvent", args)


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"diagrams_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


MENU = "[...document.querySelectorAll('.file-menu-dropdown .menu-item')]"
EXPORT = f"({MENU}.find(e => e.innerText.trim().startsWith('Export SVG')) || {{innerText: '', disabled: true}})"


def catch_downloads(p):
    """What the page saves is kept in the page: its name and its text."""
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.text()).then(text => window.__saved.push({name, text}));
        }; })()""")


def editor():
    print("== the editor's diagram tabs")
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=diagrams&sample=road-luminaire", settle=8)
    check("the 2D tab is the shared screen", wait(p, f"{SVG()}.startsWith('<svg') && {VIEW()} === 'polar'", 30), p.ev(VIEW()))
    check("under the view's full name", p.ev(TEXT("heading")) == "Polar Diagram", p.ev(TEXT("heading")))
    keys = p.ev(f"[...{N('view')}.querySelectorAll('[data-part=option]')].map(e => e.dataset.key).join(',')")
    check("a switch between polar, cartesian and beam angle", keys == "polar,cartesian,beam", keys)
    check("the older components are gone", not p.ev("!!document.querySelector('.polar-diagram, .diagram-2d-tab, .btn-toggle')"))
    check("the picture wears the page's colours", "var(--" in p.ev(SVG()))
    check("the File menu names the view", wait(p, f"{EXPORT}.innerText.trim() === 'Export SVG (Polar)' && !{EXPORT}.disabled", 4), p.ev(f"{EXPORT}.innerText"))
    polar = p.ev(SVG())
    shot(p, "polar")

    click(p, "view", "[data-part=option][data-key=cartesian]")
    check("the cartesian view", wait(p, f"{VIEW()} === 'cartesian' && {TEXT('heading')} === 'Cartesian Diagram'", 4), p.ev(VIEW()))
    check("another picture", p.ev(SVG()) != polar and p.ev(SVG()).startswith("<svg"))
    check("the File menu follows", wait(p, f"{EXPORT}.innerText.trim() === 'Export SVG (Cartesian)'", 4), p.ev(f"{EXPORT}.innerText"))

    # a cut through one C-plane, stepped through with a slider that stays
    check("no cut at first", p.ev(f"!{N('cplane')} && !!{N('cplane_on')}"))
    click(p, "cplane_on")
    check("a cut: its slider, the plane in the picture's facts", wait(p, f"!!{N('cplane')} && {N('diagram')}.dataset.cplane === '0'", 4), p.ev(f"{N('diagram')}.dataset.cplane"))
    whole = p.ev(SVG())
    slide(p, "cplane", 6)
    check("stepped to another plane", wait(p, f"{N('diagram')}.dataset.cplane !== '0' && {N('diagram')}.dataset.cplane !== ''", 4), p.ev(f"{N('diagram')}.dataset.cplane"))
    check("the slider is the same element", p.ev(f"window.__slider === {N('cplane')}.querySelector('input[type=range]')"))
    check("and the picture is that plane's", p.ev(SVG()) != whole)
    click(p, "cplane_off")
    check("all planes again", wait(p, f"!{N('cplane')} && {N('diagram')}.dataset.cplane === ''", 4))

    # the File menu saves what is shown, on white
    catch_downloads(p)
    p.ev(f"{EXPORT}.click()")
    check("the picture is saved under the file's name", wait(p, "window.__saved.length === 1", 5), p.ev("JSON.stringify(window.__saved.map(s => s.name))"))
    saved = p.ev("window.__saved[0]") or {"name": "", "text": ""}
    check("as an SVG in colours of its own", saved["name"] == "road_luminaire.svg" and saved["text"].startswith("<svg") and "var(--" not in saved["text"], saved["name"])
    check("the view that is shown", "Gamma" in saved["text"] or "γ" in saved["text"], saved["text"][:120])

    # the wheel zooms the picture (it is its page's main thing), the button puts it back
    p.ev(f"{N('diagram')}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    r = rect(p, f"{N('diagram')}.querySelector('[data-part=graphic]')")
    check("the camera stands still", p.ev(CAM()) in ("none", ""), p.ev(CAM()))
    mouse(p, "mouseMoved", r[0] + r[2] / 2, r[1] + r[3] / 2)
    mouse(p, "mouseWheel", r[0] + r[2] / 2, r[1] + r[3] / 2, deltaX=0, deltaY=-300)
    check("the wheel zooms", wait(p, f"!['none', ''].includes({CAM()})", 3), p.ev(CAM()))
    click(p, "diagram", "[data-part=camera][data-key=reset]")
    check("and the button puts it back", wait(p, f"['none', ''].includes({CAM()})", 3), p.ev(CAM()))

    click(p, "view", "[data-part=option][data-key=beam]")
    check("the beam angle view says what it compares", wait(p, f"{VIEW()} === 'beam' && {TEXT('about')}.includes('IES')", 4), p.ev(TEXT("about")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # a link that names a view as its tab opens on it
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=cartesian&sample=road-luminaire", settle=8)
    check("#tab=cartesian opens the cartesian view", wait(p, f"{VIEW()} === 'cartesian'", 30), p.ev(VIEW()))

    def tab(link, view, heading):
        p.ev(f"location.hash = '#tab={link}&sample=road-luminaire'; location.reload()")
        ok = wait(p, f"{VIEW()} === '{view}' && {SVG()}.startsWith('<svg')", 30)
        check(f"the {link} tab", ok and p.ev(TEXT("heading")) == heading and not p.ev(f"!!{N('view')}"), f"{p.ev(VIEW())} / {p.ev(TEXT('heading'))}")

    tab("heatmap", "heatmap", "Intensity Heatmap")

    tab("cone", "cone", "Cone Diagram")
    rows = lambda: p.ev(f"{N('illuminance/table')}.querySelectorAll('tbody tr').length")
    check("its illuminance table over six heights", rows() == 6, str(rows()))
    before = p.ev(SVG())
    slide(p, "height", 8)
    check("a higher mounting: the cone and the table follow", wait(p, f"{N('illuminance/table')}.querySelectorAll('tbody tr').length === 8", 4) and p.ev(SVG()) != before, str(rows()))
    check("the slider kept its element", p.ev(f"window.__slider === {N('height')}.querySelector('input[type=range]')"))
    check("in metres", "m" in p.ev(TEXT("height")) and "ft" not in p.ev(TEXT("height")), p.ev(TEXT("height")))
    p.ev("[...document.querySelectorAll('.header-actions button')].find(b => b.innerText.trim() === 'SI').click()")
    check("the page's units are the screen's", wait(p, f"{TEXT('height')}.includes('ft')", 4), p.ev(TEXT("height")))
    shot(p, "cone")

    tab("vh", "vh", "Floodlight V-H Diagram")
    linear = p.ev(SVG())
    check("NEMA classification under the picture", p.ev(f"!!{N('nema')} && {N('spread')}.querySelectorAll('tbody tr').length === 2"))
    click(p, "scale", "[data-part=option][data-key=log]")
    check("a logarithmic axis", wait(p, f"{SVG()} !== {json.dumps(linear)}", 4))

    tab("isolux", "isolux", "Isolux Ground Footprint")
    before = p.ev(SVG())
    slide(p, "tilt", 30)
    check("tilted: another footprint", wait(p, f"{SVG()} !== {json.dumps(before)}", 4) and "30" in p.ev(TEXT("tilt")), p.ev(TEXT("tilt")))
    check("the footprint's three sliders", p.ev(f"!!{N('iso_height')} && !!{N('tilt')} && !!{N('area')}"))

    tab("iso-view", "iso-view", "ISO View")
    tab("isocandela", "isocandela", "Isocandela Contour Plot")

    tab("bug", "bug", "BUG Rating Analysis")
    check("the rating and the standard", p.ev(TEXT("rating")).endswith("B0 U0 G5") and p.ev(TEXT("about")) == "IES TM-15-11", p.ev(TEXT("rating")))
    narrow = rect(p, f"{N('diagram')}.querySelector('.ui-graphic-base svg')")
    click(p, "details", "[data-part=check]")
    check("with the zones' lumens the picture is wider", wait(p, f"{N('diagram')}.querySelector('.ui-graphic-base svg').getBoundingClientRect().width > {narrow[2] + 20}", 4))
    check("the File menu names it", wait(p, f"{EXPORT}.innerText.trim() === 'Export SVG (BUG)'", 4), p.ev(f"{EXPORT}.innerText"))

    tab("lcs", "lcs", "Luminaire Classification System")
    check("its footer", len(p.ev(TEXT("footer"))) > 10)
    # the 3D view: it turns once by itself when opened, then it is the user's to turn
    tab("3d", "3d", "3D Butterfly Diagram")
    TURN = f"parseFloat({N('diagram')}.dataset.turn || '0')"
    check("the older canvas is gone", not p.ev("!!document.querySelector('.diagram-3d-tab, canvas.butterfly-3d')"))
    t0 = p.ev(TURN)
    p.pump(1.0)
    t1 = p.ev(TURN)
    check("it turns by itself when opened", t1 != t0, f"{t0} -> {t1}")
    # grabbed with the mouse: the turning stops, the drag turns and tilts it
    p.ev(f"{N('diagram')}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    r = rect(p, f"{N('diagram')}.querySelector('[data-part=graphic]')")
    cx, cy = r[0] + r[2] / 2, r[1] + r[3] / 2
    mouse(p, "mouseMoved", cx, cy)
    mouse(p, "mousePressed", cx, cy, 1)
    p.pump(0.2)
    held = p.ev(TURN)
    for i in range(1, 9):
        mouse(p, "mouseMoved", cx + 10 * i, cy + 6 * i, 1)
        p.pump(0.03)
    mouse(p, "mouseReleased", cx + 80, cy + 48, 0)
    p.pump(0.4)
    dragged = p.ev(TURN)
    check("a drag turns it", dragged != held and wait(p, f"{TEXT('view_tilt')}.includes('°')", 2), f"{held} -> {dragged}")
    p.pump(1.0)
    check("and it stays where the user left it", p.ev(TURN) == dragged, f"{dragged} -> {p.ev(TURN)}")
    check("the sliders say the same", f"{dragged:.0f}" in p.ev(TEXT("turn")), p.ev(TEXT("turn")))
    click(p, "reset_view")
    check("the usual view again by its button", wait(p, f"{TURN} === 0 && !{N('reset_view')}", 4), str(p.ev(TURN)))
    check("and its export", wait(p, f"{EXPORT}.innerText.trim() === 'Export SVG (3D)' && !{EXPORT}.disabled", 4), p.ev(f"{EXPORT}.innerText"))
    shot(p, "3d")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # another language: the screen's words follow the page's
    p = browser.Page("wide", "de", viewport=(1400, 1000))
    p.open("/app/#tab=diagrams&sample=road-luminaire", settle=8)
    check("in German", wait(p, f"{TEXT('heading')} === 'Polardiagramm'", 30) and "Kartesisch" in p.ev(TEXT("view")), p.ev(TEXT("heading")))
    p.close()


def ppfd():
    print("== the greenhouse PPFD tab")
    G = ".ppfd-page [data-screen=\"ppfd\"]"
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=greenhouse-tab&sample=demo-led-3000k", settle=8)
    check("the tab is the shared screen", wait(p, f"{SVG(G)}.startsWith('<svg') && !!{N('levels', G)}", 30))
    check("the older component is gone", not p.ev("!!document.querySelector('.greenhouse-diagram, .greenhouse-tab')"))
    rows = lambda: json.loads(p.ev(f"JSON.stringify([...{N('levels', G)}.querySelectorAll('tbody tr')].map(r => r.innerText.trim().split(/\\s+/)))"))
    before, first = p.ev(SVG(G)), rows()
    check("PPFD falls with the distance", len(first) >= 4 and float(first[0][1]) > float(first[-1][1]) and first[-1][0] == "2.00", str(first))
    slide(p, "max_height", 4, G)
    check("a greater height: the picture and the table follow", wait(p, f"{SVG(G)} !== {json.dumps(before)}", 4) and rows()[-1][0] == "4.00", str(rows()[-1]))
    check("the slider kept its element", p.ev(f"window.__slider === {N('max_height', G)}.querySelector('input[type=range]')"))
    check("the File menu names it", wait(p, f"{EXPORT}.innerText.trim() === 'Export SVG (Greenhouse)' && !{EXPORT}.disabled", 4), p.ev(f"{EXPORT}.innerText"))
    catch_downloads(p)
    p.ev(f"{EXPORT}.click()")
    check("and saves the picture as it is set", wait(p, "window.__saved.length === 1", 5))
    saved = p.ev("window.__saved[0]") or {"name": "", "text": ""}
    check("on white, with the greater height", saved["text"].startswith("<svg") and "#f8fafc" in saved["text"] and "4.0" in saved["text"], saved["name"])
    shot(p, "ppfd")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def validation():
    print("== the validation tab")
    V = ".validation-page [data-screen=\"validation\"]"
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=validation&sample=road-luminaire", settle=8)
    check("the tab is the shared screen", wait(p, f"!!{N('schemas/s001', V)} && !!{N('ldt/passed', V)}", 30))
    check("three schemas, all valid for this file", all("Valid" in p.ev(TEXT(f"schemas/{c}", V)) for c in ("s001", "tm33", "tm32")),
          p.ev(TEXT("schemas", V)))
    check("the older panel is gone", not p.ev("!!document.querySelector('.validation-panel, .validation-tab')"))
    # a file with a name longer than the format allows: the finding is listed
    text = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "templates", "road_luminaire.ldt"), encoding="latin-1").read().split("\n")
    text[8] = "A luminaire name that is far longer than the format's field of this line can hold, by a lot more than a little"
    path = browser.out("long_name.ldt")
    open(path, "w", encoding="latin-1").write("\n".join(text))
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": ".file-menu-dropdown input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [path], "nodeId": node["nodeId"]})
    p.ev("location.hash = '#tab=validation'")
    p.ev("[...document.querySelectorAll('.main-tab, .tab-button, button')].find(b => b.innerText.trim() === 'Validation')?.click()")
    ok = wait(p, f"!!{N('ldt/list', V)} && {N('ldt/list', V)}.innerText.includes('W008')", 15)
    check("a finding is listed with its code", ok, p.ev(TEXT("ldt", V))[:160])
    check("counted in the screen's facts", p.ev(f"{N('ldt', V)}.dataset.warnings") == "1" and p.ev(f"{N('ldt', V)}.dataset.errors") == "0",
          f"{p.ev(f'{N(chr(108) + chr(100) + chr(116), V)}.dataset.warnings')}")
    shot(p, "validation")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def dashboard():
    print("== the dashboard's detail row")
    CARD = ".luminaire-detail .diagram-card [data-screen=\"diagrams\"]"
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/", settle=8)
    check("the dashboard", wait(p, "document.querySelectorAll('.luminaire-row').length > 5", 30))
    p.ev("document.querySelectorAll('.luminaire-row')[1].click()")
    check("a row's diagrams are cards of the shared screen", wait(p, f"document.querySelectorAll('{CARD} .ui-graphic-base svg').length >= 3", 15),
          str(p.ev(f"document.querySelectorAll('{CARD}').length")))
    views = p.ev(f"[...document.querySelectorAll('{CARD} [data-node=diagram]')].map(e => e.dataset.view).join(',')")
    check("each its view", "polar" in views and "isolux" in views and len(set(views.split(","))) == len(views.split(",")), views)
    check("cards have no heading, chooser or camera of their own",
          not p.ev(f"!!document.querySelector('{CARD} [data-node=heading], {CARD} [data-node=view], {CARD} [data-part=camera]')"))
    check("the older components are gone", not p.ev("!!document.querySelector('.polar-diagram, .isolux-container, .bug-rating-container')"))
    # the footprint card's sliders redraw its picture
    ISO = f"[...document.querySelectorAll('{CARD}')].find(s => s.querySelector('[data-node=diagram]').dataset.view === 'isolux')"
    before = p.ev(f"{ISO}.querySelector('.ui-graphic-base svg').outerHTML")
    p.ev(f"""(() => {{ const e = {ISO}.querySelector('[data-node=tilt] input[type=range]'); e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}}));
        e.value = '25'; e.dispatchEvent(new Event('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("a card's slider redraws its picture", wait(p, f"{ISO}.querySelector('.ui-graphic-base svg').outerHTML !== {json.dumps(before)}", 4))
    # the wheel over a card scrolls the list
    p.ev("document.querySelector('.luminaire-detail').scrollIntoView({block: 'center'})")
    p.pump(0.3)
    r = rect(p, f"document.querySelector('{CARD} [data-part=graphic]')")
    y0 = p.ev("(document.scrollingElement.scrollTop + [...document.querySelectorAll('*')].reduce((s, e) => s + e.scrollTop, 0))")
    mouse(p, "mouseMoved", r[0] + r[2] / 2, r[1] + r[3] / 2)
    mouse(p, "mouseWheel", r[0] + r[2] / 2, r[1] + r[3] / 2, deltaX=0, deltaY=240)
    p.pump(0.6)
    y1 = p.ev("(document.scrollingElement.scrollTop + [...document.querySelectorAll('*')].reduce((s, e) => s + e.scrollTop, 0))")
    check("the wheel over a card scrolls the page", y1 > y0, f"{y0} -> {y1}")
    shot(p, "dashboard")
    # the zoom overlay: one view large, to zoom
    p.ev("[...document.querySelectorAll('.sidebar-icon-btn')].find(b => b.title === 'Zoom active diagram' || b.innerText.includes('\\u{1F50D}')).click()")
    Z = ".zoom-overlay .diagram-page [data-screen=\"diagrams\"]"
    check("the zoom overlay shows a view large", wait(p, f"{SVG(Z)}.startsWith('<svg')", 6), p.ev(VIEW(Z)))
    check("with the camera's buttons", p.ev(f"!!{N('diagram', Z)}.querySelector('[data-part=camera][data-key=in]')"))
    shot(p, "overlay")
    p.ev("document.querySelector('.zoom-overlay-close').click()")
    check("and closes", wait(p, "!document.querySelector('.zoom-overlay')", 4))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by themselves")
    for q in ["", "&wire=1"]:
        S = "[data-screen=\"diagrams\"]"
        p = browser.Page("wide", "en", viewport=(1400, 1000))
        p.open(f"/app/?screen=luminaire{q}#sample=projector", settle=4)
        check("a sample opened in the luminaire hub" + (" (through JSON)" if q else ""), wait(p, "!!document.querySelector('[data-screen=\"luminaire\"] [data-node=\"numbers/flux\"]')", 30))
        p.close()
        # the tool alone has all its views; without a luminaire it says so
        p = browser.Page("wide", "en", viewport=(1400, 1000))
        p.open(f"/app/?screen=diagrams{q}", settle=4)
        check("without a luminaire it says so", wait(p, f"!!{N('empty', S)}", 30))
        p.close()


editor()
ppfd()
validation()
dashboard()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
