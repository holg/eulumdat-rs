"""The Outdoor designer is the shared screen `outdoor` of eulumdat_app: the road luminaire's first
design (6 poles as handles over the plan, the illuminance and its numbers), a pole dragged with
the mouse and undone, another layout, a polygon drawn with taps, the optimizer run and a row
applied, the heights compared, the 3D view turned, the files and the report, the design in the
address bar and back from it; the screen by itself (no luminaire), in process and through JSON.

    python3 crates/eulumdat-wasm/checks/outdoor.py [--shots]
"""
import base64, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []

LINK = "/app/#designer?sample=road-luminaire&sensor=none"
SCREEN = ".outdoor-designer [data-screen=\"outdoor\"]"
HASH = "decodeURIComponent(location.hash)"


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


def tools(p, root):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    FACT = lambda node, key: f"(({N(node)} || {{dataset: {{}}}}).dataset.{key} || '')"

    def choose(node, key):
        return p.ev(f"""(() => {{ const n = {N(node)}; const s = n && n.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def typed(node, value):
        return p.ev(f"""(() => {{ const n = {N(node)}; const i = n && n.querySelector('input'); if (!i) return false; i.focus(); i.value = {json.dumps(str(value))};
            i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); return true; }})()""")

    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    return N, TEXT, FACT, choose, typed, click


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0, clicks=1):
    pressed = kind in ("mousePressed", "mouseReleased")
    p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if pressed else "none",
                                        "clickCount": clicks if pressed else 0})


def drag(p, x0, y0, x1, y1, steps=8):
    mouse(p, "mouseMoved", x0, y0)
    mouse(p, "mousePressed", x0, y0, 1)
    for i in range(1, steps + 1):
        mouse(p, "mouseMoved", x0 + (x1 - x0) * i / steps, y0 + (y1 - y0) * i / steps, 1)
        p.pump(0.03)
    mouse(p, "mouseReleased", x1, y1, 0)
    p.pump(0.3)


def tap(p, x, y):
    mouse(p, "mouseMoved", x, y)
    mouse(p, "mousePressed", x, y, 1)
    mouse(p, "mouseReleased", x, y, 0)
    p.pump(0.25)


def link_value(p, key):
    m = re.search(rf"[?&]{key}=([^&]*)", p.ev(HASH))
    return m.group(1) if m else None


def plan_point(p, x, y):
    """The page point of an area point (m) on the plan: the picture is 500 wide with a 40 margin,
    the area (no polygon) fills the rest."""
    stage = rect(p, f"document.querySelector('{SCREEN} .outdoor-plan [data-part=graphic]')")
    w, d = float(link_value(p, "w")), float(link_value(p, "d"))
    height = 500 * stage[3] / stage[2]
    px, py = 40 + x * 420 / w, 40 + y * (height - 80) / d
    return stage[0] + px / 500 * stage[2], stage[1] + py / height * stage[3]


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"outdoor_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => b.size < 900000 && !name.endsWith('.pdf') ? b.text().then(text => window.__saved.push({name, text, size: b.size}))
                : b.slice(0, 5).text().then(head => window.__saved.push({name, text: head, size: b.size})));
        }; })()""")


def saved(p, name):
    return json.loads(p.ev(f"JSON.stringify((window.__saved || []).find(s => s.name === {json.dumps(name)}) || null)"))


def designer():
    print("== the Outdoor designer in the editor")
    p = browser.Page("wide", "en", viewport=(1500, 1600))
    p.open(LINK, settle=10)
    N, TEXT, FACT, choose, typed, click = tools(p, SCREEN)
    check("the shared screen with its plan and numbers", wait(p, f"!!{N('plan')} && parseFloat({FACT('stats', 'avg')}) > 0", 60), p.ev(TEXT("stats")))
    PLAN = f"{N('plan')}"
    check("6 poles, each a handle over the plan", wait(p, f"{PLAN}.querySelectorAll('[data-handle^=p]').length === 6", 10),
          str(p.ev(f"{PLAN}.querySelectorAll('[data-handle]').length")))
    check("the design is in the address bar", wait(p, f"{HASH}.startsWith('#designer?layout=grid2x3') && {HASH}.includes('poles=')", 8), p.ev(HASH)[:80])
    check("the old component is gone", p.ev("!document.querySelector('.area-plan-svg, .area-toolbar')"))
    check("the parts are in it: detectors, map, natural light",
          p.ev(f"!!{N('s/sensors')} && !!{N('m/sitemap')} && !!{N('n/natural')}"))
    shot(p, "first")

    # a pole dragged with the mouse
    avg = p.ev(FACT("stats", "avg"))
    poles = link_value(p, "poles")
    p.ev(f"{PLAN}.scrollIntoView({{block: 'center'}})")
    p.pump(0.4)
    h = rect(p, f"{PLAN}.querySelector('[data-handle=\"p0\"]')")
    x0, y0 = h[0] + h[2] / 2, h[1] + h[3] / 2
    drag(p, x0, y0, x0 + 60, y0 + 40)
    check("dragged: selected, moved in the link, the illuminance follows",
          wait(p, f"{FACT('plan', 'selected')} === '1' && {FACT('stats', 'avg')} !== {json.dumps(avg)}", 8) and link_value(p, "poles") != poles,
          f"{p.ev(FACT('plan', 'selected'))} {p.ev(FACT('stats', 'avg'))}")
    check("the selected pole's section", wait(p, f"!!{N('pole/x')} && !!{N('pole/height')} && !!{N('pole/c')}", 5))
    click("design/undo", "button")
    check("undone: back where it stood", wait(p, f"{HASH}.includes({json.dumps('poles=' + poles)})", 8) or link_value(p, "poles") == poles, link_value(p, "poles"))

    # another layout
    choose("design/layout", "grid3x3")
    check("another layout: 9 poles", wait(p, f"{PLAN}.querySelectorAll('[data-handle^=p]').length === 9 && {HASH}.includes('layout=grid3x3')", 8))

    # a polygon drawn with taps
    click("design/polygon", "button")
    check("the polygon tool is on", wait(p, f"{FACT('design/polygon', 'state')} === 'drawing'", 5))
    corners = [(5, 5), (60, 5), (60, 40), (5, 40)]
    for (x, y) in corners:
        tap(p, *plan_point(p, x, y))
    tap(p, *plan_point(p, *corners[0]))
    check("closed: a polygon of 4 corners, in the link", wait(p, f"{FACT('plan', 'polygon')} === '4' && {HASH}.includes('poly=')", 8),
          f"{p.ev(FACT('plan', 'polygon'))} {p.ev(HASH)[-80:]}")
    shot(p, "polygon")
    click("design/polygon", "button")
    check("back to the rectangle", wait(p, f"{FACT('plan', 'polygon')} === '0' && !{HASH}.includes('poly=')", 8))

    # the optimizer
    typed("optimizer/target", 10)
    click("optimizer/run", "button")
    check("the optimizer found rows", wait(p, f"parseInt({FACT('optimizer/rows', 'rows')} || '0') > 0", 60), p.ev(TEXT("optimizer")))
    p.ev(f"(() => {{ const r = {N('optimizer/rows')}.querySelector('tr[data-key=\"0\"]'); r && r.click(); }})()")
    first_h = p.ev(f"{N('optimizer/rows')}.querySelector('tr[data-key=\"0\"] td').innerText")
    check("a row applied: its height in the link", wait(p, f"{HASH}.includes('h=' + parseFloat({json.dumps(first_h)}).toFixed(2))", 8),
          f"{first_h} {link_value(p, 'h')}")
    p.ev(f"(() => {{ const c = {N('compare')}; c && c.querySelector('[data-part=fold]') && c.querySelector('[data-part=fold]').click(); }})()")
    p.pump(0.3)
    p.ev(f"(() => {{ const o = {N('compare/heights')}.querySelector('[data-part=option][data-key=\"0\"]'); o && o.click(); }})()")
    check("a height compared: its contours over the illuminance", wait(p, f"{N('iso')}.innerHTML.includes('rgba(255,80,80')", 8))

    # the 3D view, turned
    az = p.ev(FACT("views/scene", "azimuth"))
    sc = rect(p, f"{N('views/scene')}.querySelector('[data-part=graphic]')")
    if sc:
        p.ev(f"{N('views/scene')}.scrollIntoView({{block: 'center'}})")
        p.pump(0.3)
        sc = rect(p, f"{N('views/scene')}.querySelector('[data-part=graphic]')")
        drag(p, sc[0] + sc[2] / 2, sc[1] + sc[3] / 2, sc[0] + sc[2] / 2 + 80, sc[1] + sc[3] / 2)
    check("the 3D scene turns with a drag", wait(p, f"{FACT('views/scene', 'azimuth')} !== {json.dumps(az)}", 5), f"{az} → {p.ev(FACT('views/scene', 'azimuth'))}")
    p.ev(f"(() => {{ const o = {N('views/view')}.querySelector('[data-part=option][data-key=\"room\"]'); o && o.click(); }})()")
    check("the room view", wait(p, f"!!{N('views/room')} && {N('views/room')}.innerHTML.includes('<svg')", 8))

    # files and the report
    catch_downloads(p)
    for node, name in [("export/csv", "illuminance_grid.csv"), ("export/plan", "area_plan.svg")]:
        click(node, "button")
        check(f"{name} saved", wait(p, f"(window.__saved || []).some(s => s.name === {json.dumps(name)})", 10))
    csv = saved(p, "illuminance_grid.csv")
    check("the grid as CSV with its numbers", csv is not None and "U0 (min/avg)" in csv["text"], str(csv and csv["text"][:60]))
    click("export/report", "button")
    check("the report is compiled and saved", wait(p, "(window.__saved || []).some(s => s.name === 'area_design_report.pdf' || s.name === 'area_design_report.typ')", 120))
    report = saved(p, "area_design_report.pdf")
    check("it is a PDF", report is not None and report["text"].startswith("%PDF") and report["size"] > 50_000, str(report and (report["text"], report["size"])))

    # the address bar brings it back
    hash_now = p.ev("location.hash")
    p.close()
    p = browser.Page("wide", "en", viewport=(1500, 1600))
    p.open("/app/" + hash_now, settle=10)
    N, TEXT, FACT, choose, typed, click = tools(p, SCREEN)
    check("the link opens the same design", wait(p, f"!!{N('plan')} && {N('plan')}.querySelectorAll('[data-handle^=p]').length > 0", 60)
          and link_value(p, "h") == re.search(r"h=([^&]*)", hash_now).group(1), f"{link_value(p, 'h')} {hash_now[:80]}")
    # in German
    p.ev("(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => o.value === 'de') && [...s.options].some(o => o.value === 'en')); s.value = 'de'; s.dispatchEvent(new Event('change', {bubbles: true})); })()")
    check("in German", wait(p, f"{TEXT('design/bay')}.includes('Einzelfeld')", 10), p.ev(TEXT("design/bay")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_itself():
    for q, how in [("", "in process"), ("&wire=1", "through JSON")]:
        print(f"== the designer by itself, {how}")
        p = browser.Page("wide", "en", viewport=(1300, 1500))
        p.open(f"/app/?screen=outdoor{q}#layout=pair&w=40&d=20", settle=8)
        N, TEXT, FACT, choose, typed, click = tools(p, "[data-screen=\"outdoor\"]")
        check("a link's design: its poles", wait(p, f"!!{N('plan')} && {N('plan')}.querySelectorAll('[data-handle^=p]').length === 2", 40),
              p.ev(TEXT("design")))
        check("without a luminaire it says so", wait(p, f"!!{N('no_luminaire')}", 10))
        choose("design/arrangement", "b2b")
        check("back to back: twice the luminaires", wait(p, f"{TEXT('placement')}.includes('= 4')", 8), p.ev(TEXT("placement")))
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
    print("ok: the Outdoor designer as a shared screen")
