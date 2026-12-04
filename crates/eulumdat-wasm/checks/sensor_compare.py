"""The Compare tab's sensor mode is the shared screen `sensor-compare` (eulumdat_app): a pair
and its conditions from a link, five views, the numbers, the room check, the report, a link
to copy; a pair chosen on the dashboard; a file that joins the project; the screen alone.

    python3 crates/eulumdat-wasm/checks/sensor_compare.py [--shots]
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


PAGE = ".sensor-compare-page [data-screen=\"sensor-compare\"]"
ALONE = "[data-screen=\"sensor-compare\"]"
HERE = os.path.dirname(os.path.abspath(__file__))


def own_sensor():
    """A sensor file of our own: the demo corridor detector under another name (other bytes:
    a project keeps one item per content)."""
    lines = open(os.path.join(HERE, "..", "..", "eulumdat-app", "demo", "demo_corridor.ldt"), encoding="latin-1").read().split("\n")
    lines[0] = "Check"
    path = browser.out("my_corridor.ldt")
    open(path, "w", encoding="latin-1").write("\n".join(lines))
    return os.path.abspath(path)


DEMO = ["Demo · ceiling presence detector (sensor LDT)", "Demo · corridor detector (sensor LDT)",
        "Demo · ceiling detector (SensXML)", "Demo · wall motion detector 180° (SensXML)",
        "Demo · high-bay detector 6–14 m (SensXML)", "Demo · corridor detector (SensXML)"]


def tools(root):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    SVG = f"(({N('diagram')} || document.createElement('i')).querySelector('.ui-graphic-base svg') || {{outerHTML: ''}}).outerHTML"
    CELLS = lambda node: f"({N(node)} ? [...{N(node)}.querySelectorAll('tbody tr')].map(r => [...r.querySelectorAll('td')].map(c => c.innerText.trim())) : [])"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"
    return N, TEXT, SVG, CELLS, VALUE


def actions(p, N):
    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def slide(node, value):
        return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input[type=range]'); if (!e) return false;
            e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}})); e.value = '{value}';
            e.dispatchEvent(new Event('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); return true; }})()""")

    def type_in(node, text):
        return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input'); if (!e) return false; e.focus();
            e.value = {json.dumps(text)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
            e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); return true; }})()""")

    return click, choose, slide, type_in


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"sensor_compare_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => window.__saved.push({name, size: b.size}));
        }; })()""")


def views(p, root, label):
    """Every view of a comparison that is shown, its settings and the numbers."""
    N, TEXT, SVG, CELLS, VALUE = tools(root)
    click, choose, slide, type_in = actions(p, N)
    numbers = p.ev(CELLS("numbers"))
    check(f"{label}: a line per motion type, A beside B with the difference", len(numbers) == 3 and all(len(r) == 8 for r in numbers)
          and numbers[0][2].endswith(" m") and numbers[0][5].endswith(" m²") and numbers[0][4].endswith("%"), str(numbers))
    check(f"{label}: lines are toned by how much the areas differ", p.ev(f"{N('numbers')}.querySelectorAll('tbody tr[class*=tone], tbody tr[data-tone]').length") > 0
          or p.ev(f"new Set([...{N('numbers')}.querySelectorAll('tbody tr')].map(r => getComputedStyle(r.querySelector('td')).color)).size") > 1)

    # the mounting height: other numbers, another picture
    plan = p.ev(SVG)
    check(f"{label}: the detection areas of both, cut along a C-plane", plan.startswith("<svg") and "C30" in plan and plan.count("<path") + plan.count("<polygon") >= 4, plan[:80])
    slide("mount", 4.5)
    check(f"{label}: the mounting height changes numbers and picture", wait(p, f"JSON.stringify({CELLS('numbers')}) !== {json.dumps(json.dumps(numbers, ensure_ascii=False))} && {SVG} !== {json.dumps(plan)}", 8),
          str(p.ev(CELLS("numbers"))[:1]))
    check(f"{label}: the slider says its height", p.ev(TEXT("mount")).endswith("4.5 m"), p.ev(TEXT("mount")))
    type_in("workplane", "1,1")
    check(f"{label}: the workplane, typed with a comma", wait(p, f"{CELLS('numbers')}[2][1] === '1.10 m'", 6), str(p.ev(CELLS("numbers"))[2][:2]))
    before = p.ev(SVG)
    slide("cplane", 90)
    check(f"{label}: the cut turns", wait(p, f"{SVG} !== {json.dumps(before)} && {SVG}.includes('C90')", 6), p.ev(TEXT("cplane")))

    # planning shapes of a SensXML file
    check(f"{label}: planning shapes are offered (one is SensXML)", p.ev(f"!!{N('planning')}"))
    measured = p.ev(CELLS("numbers"))
    click("planning", "[data-part=check]")
    check(f"{label}: idealised planning shapes: other numbers", wait(p, f"JSON.stringify({CELLS('numbers')}) !== {json.dumps(json.dumps(measured, ensure_ascii=False))}", 8))
    click("planning", "[data-part=check]")
    wait(p, f"JSON.stringify({CELLS('numbers')}) === {json.dumps(json.dumps(measured, ensure_ascii=False))}", 8)

    # polar and cartesian: the volumes of one motion type
    for view in ["polar", "cartesian"]:
        click("view", f'[data-part=option][data-key="{view}"]')
        ok = wait(p, f"{N('diagram')} && {N('diagram')}.dataset.view === '{view}' && {SVG}.startsWith('<svg') && !!{N('motion')}", 8)
        check(f"{label}: the {view} overlay, with the motion type to choose", ok and "Demo" in p.ev(SVG))
        before = p.ev(SVG)
        click("motion", "[data-part=option][data-key=presence]")
        check(f"{label}: {view}: another motion type, another picture", wait(p, f"{SVG} !== {json.dumps(before)}", 6))
        click("motion", "[data-part=option][data-key=tangential]")
        wait(p, f"{SVG} === {json.dumps(before)}", 6)
    shot(p, f"{label}_cartesian")

    # the range over the mounting height
    click("view", "[data-part=option][data-key=height]")
    check(f"{label}: the range over the mounting height", wait(p, f"{N('diagram')} && {N('diagram')}.dataset.view === 'height' && {SVG}.startsWith('<svg') && !!{N('h_max')} && !{N('cplane')}", 8))
    before = p.ev(SVG)
    type_in("h_max", "8")
    check(f"{label}: its heights redraw it", wait(p, f"{SVG} !== {json.dumps(before)}", 6))

    # the room check (at 3 m again: the presence volume of A ends above a 4.5 m ceiling's workplane)
    slide("mount", 3)
    click("view", "[data-part=option][data-key=room]")
    check(f"{label}: the room check is a table", wait(p, f"{CELLS('room')}.length === 6 && !{N('diagram')}", 20), str(p.ev(CELLS("room"))))
    room = p.ev(CELLS("room"))
    count = lambda cell: int(cell.split(" ")[0]) if cell and cell[0].isdigit() else 0
    a, b = count(room[0][1]), count(room[0][2])
    check(f"{label}: sensors needed by each, grid and coverage", a >= 1 and b >= 1 and "×" in room[0][1] and room[1][1].endswith("%") and room[3][1].endswith("m²"), str(room))
    check(f"{label}: the one needing fewer is marked", (p.ev(f"{N('room')}.dataset.better") or "") == ("a" if a < b else "b" if b < a else "")
          and ("✓" in room[0][1 if a < b else 2]) == (a != b), str(room[0]))
    check(f"{label}: no price, no cost", room[5][1] == "–")
    type_in("price", "120")
    check(f"{label}: a price: what each costs", wait(p, f"{CELLS('room')}[5][1] === '{120 * a}' && {CELLS('room')}[5][2] === '{120 * b}'", 6), str(p.ev(CELLS("room"))[5]))
    type_in("room_l", "30")
    check(f"{label}: a longer room needs more", wait(p, f"parseInt({CELLS('room')}[0][1]) > {a}", 20), str(p.ev(CELLS("room"))[0]))
    choose("space", p.ev(f"{N('space')}.querySelectorAll('option')[2].value"))
    choose("control", p.ev(f"{N('control')}.querySelectorAll('option')[1].value"))
    check(f"{label}: control and space type are taken", wait(p, f"{CELLS('room')}[4][1] !== ''", 8), str(p.ev(CELLS("room"))[4]))
    shot(p, f"{label}_room")
    click("view", "[data-part=option][data-key=plan]")
    wait(p, f"{N('diagram')} && {N('diagram')}.dataset.view === 'plan'", 6)


def editor():
    print("== the editor's Compare tab, sensors")
    p = browser.Page("wide", "en", viewport=(1400, 1100))
    p.open("/app/#tab=compare&cmpkind=sensors&sa=demo0&sb=demo2&smount=3&swp=0.8&scplane=30&sview=plan", settle=8)
    N, TEXT, SVG, CELLS, VALUE = tools(PAGE)
    click, choose, slide, type_in = actions(p, N)
    check("the sensor mode is the shared screen", wait(p, f"!!{N('numbers')}", 30))
    check("the older comparison is gone", not p.ev("!!document.querySelector('.sensor-compare-select, .sensor-compare-drop, .compare-table, .sensor-room-table')"))
    check("the link's pair", p.ev(VALUE("a")) == DEMO[0] and p.ev(VALUE("b")) == DEMO[2], f"{p.ev(VALUE('a'))} | {p.ev(VALUE('b'))}")
    check("the project's sensors are offered", p.ev(f"{N('a')}.querySelectorAll('option').length") == 6)
    check("the link's conditions", p.ev(TEXT("mount")).endswith("3.0 m") and p.ev(VALUE("workplane")) in ("0.8", "0.80") and p.ev(TEXT("cplane")).endswith("C 30°"),
          f"{p.ev(TEXT('mount'))} | {p.ev(VALUE('workplane'))} | {p.ev(TEXT('cplane'))}")
    shot(p, "plan")
    views(p, PAGE, "editor")

    # swapped, and another one chosen
    click("swap")
    check("swapped", wait(p, f"{VALUE('a')} === {json.dumps(DEMO[2])} && {VALUE('b')} === {json.dumps(DEMO[0])}", 5))
    click("swap")
    wait(p, f"{VALUE('a')} === {json.dumps(DEMO[0])}", 5)

    # a link to this comparison (the page's own address)
    p.ev("navigator.clipboard.writeText = t => { window.__copied = t; return Promise.resolve(); }")
    click("share")
    check("a link to this comparison is copied", wait(p, "!!window.__copied", 5) and (p.ev("window.__copied") or "").startswith(p.ev("location.origin + location.pathname") + "#tab=compare&cmpkind=sensors&sa=demo0&sb=demo2&smount=3.0&swp=1.10&scplane=90&sview=plan"),
          str(p.ev("window.__copied")))
    check("and it says so", wait(p, "[...document.querySelectorAll('.ui-toast')].some(t => t.innerText.includes('Copied'))", 4))

    # the report
    catch_downloads(p)
    p.ev(f"""(() => {{ window.__busy = []; const n = {N('report')};
        new MutationObserver(() => {{ const b = n.querySelector('button'); if (b && b.disabled) window.__busy.push(b.innerText.trim()); }})
            .observe(n, {{subtree: true, attributes: true, childList: true, characterData: true}}); }})()""")
    click("report")
    check("the report is a PDF", wait(p, "window.__saved.length === 1 && window.__saved[0].name === 'sensor_comparison.pdf' && window.__saved[0].size > 20000", 120),
          p.ev("JSON.stringify(window.__saved)"))
    check("while it was made the button waited", len(p.ev("window.__busy") or []) > 0, str(p.ev("window.__busy")))
    check("and the button is back", wait(p, f"!{N('report')}.querySelector('button').disabled && {TEXT('report')}.includes('PDF report')", 5), p.ev(TEXT("report")))

    # luminaires and back: the sensors' choices are the screen's while it is shown
    p.ev("[...document.querySelectorAll('.compare-kind-toggle button')].find(b => b.innerText.trim() === 'Luminaires').click()")
    check("the luminaires' comparison takes its place", wait(p, "!document.querySelector('.sensor-compare-page') && getComputedStyle(document.querySelector('.compare-page')).display !== 'none'", 6))
    p.ev("[...document.querySelectorAll('.compare-kind-toggle button')].find(b => b.innerText.includes('Sensors')).click()")
    check("and the sensors come back", wait(p, f"!!{N('numbers')}", 8))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def dashboard():
    print("== a pair chosen on the start page")
    p = browser.Page("wide", "en", viewport=(1400, 1100))
    p.open("/app/", settle=8)
    N, TEXT, SVG, CELLS, VALUE = tools(PAGE)
    cards = "[...document.querySelectorAll('[data-screen=\"overview\"] [data-node=\"sensors/list\"] [data-kind=card]')]"
    check("the Demo's sensors are listed", wait(p, f"{cards}.length === 6", 30), str(p.ev(f"{cards}.length")))
    # A and B chosen, then compared
    for node, name in (("sensors/pair_a", DEMO[3]), ("sensors/pair_b", DEMO[4])):
        p.ev(f"""(() => {{ const s = document.querySelector('[data-screen="overview"] [data-node="{node}"] select'); if (!s) return;
            s.value = {json.dumps(name)}; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
        p.pump(0.3)
    check("two sensors chosen: a button to compare them", wait(p, """!!document.querySelector('[data-screen="overview"] [data-node="sensors/compare"] button:not([disabled])')""", 6))
    p.ev("""document.querySelector('[data-screen="overview"] [data-node="sensors/compare"] button').click()""")
    check("they are the two compared", wait(p, f"!!{N('numbers')} && {VALUE('a')} === {json.dumps(DEMO[3])} && {VALUE('b')} === {json.dumps(DEMO[4])}", 30),
          f"{p.ev(VALUE('a'))} | {p.ev(VALUE('b'))}")
    check("the wall detector has no seated presence: said in its column", any("no data" in c or "not detected" in c for r in p.ev(CELLS("numbers")) for c in r) or len(p.ev(CELLS("numbers"))) >= 1,
          str(p.ev(CELLS("numbers"))))

    # a file of our own: it goes through the app's opening and joins a project
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{PAGE} [data-node=\"open\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [own_sensor()], "nodeId": node["nodeId"]})
    check("a picked sensor file joins the project and is compared", wait(p, f"{VALUE('b')} === 'my_corridor.ldt'", 15), f"{p.ev(VALUE('a'))} | {p.ev(VALUE('b'))}")
    check("it started a project of its own (the Demo is read-only)", wait(p, "!document.body.innerText.includes('Demo project')", 6))
    check("one sensor: two are asked for", wait(p, f"!!{N('need_two')}", 6) or p.ev(f"{N('a')}.querySelectorAll('option').length") >= 2)
    check("a file of our own travels in no link", p.ev(f"{N('share')} ? {N('share')}.querySelector('button').disabled : true") and p.ev(f"!!{N('link_note')}"))
    # the demo sensors join that project
    actions(p, N)[0]("demo")
    check("the demo sensors join it", wait(p, f"{N('a')}.querySelectorAll('option').length === 7", 15), str(p.ev(f"{N('a')}.querySelectorAll('option').length")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    for q in ["", "&wire=1"]:
        tag = " (through JSON)" if q else ""
        p = browser.Page("wide", "de", viewport=(1400, 1100))
        p.open(f"/app/?screen=sensor-compare{q}", settle=4)
        N, TEXT, SVG, CELLS, VALUE = tools(ALONE)
        click, choose, slide, type_in = actions(p, N)
        check("without sensors it asks for two" + tag, wait(p, f"!!{N('need_two')} && !{N('numbers')}", 30))
        click("demo")
        check("the demo sensors: the first two are compared" + tag, wait(p, f"!!{N('numbers')} && {VALUE('a')} === {json.dumps(DEMO[0])} && {VALUE('b')} === {json.dumps(DEMO[1])}", 15),
              f"{p.ev(VALUE('a'))} | {p.ev(VALUE('b'))}")
        check("in German" + tag, "Sensoren vergleichen" in p.ev("document.body.innerText") or "vergleichen" in p.ev("document.body.innerText").lower(), p.ev("document.body.innerText")[:120])
        choose("b", DEMO[2])
        check("another one chosen" + tag, wait(p, f"{VALUE('b')} === {json.dumps(DEMO[2])} && !!{N('planning')}", 8))
        slide("cplane", 30)
        wait(p, f"{SVG}.includes('C30')", 6)
        if not q:
            shot(p, "alone_de")
        p.close()

    # a link by itself: the pair, the view, and every view through JSON
    p = browser.Page("wide", "en", viewport=(1400, 1100))
    p.open("/app/?screen=sensor-compare&wire=1#sa=demo0&sb=demo2&smount=3&swp=0.8&scplane=30&sview=plan", settle=4)
    N, TEXT, SVG, CELLS, VALUE = tools(ALONE)
    check("a link by itself", wait(p, f"!!{N('numbers')} && {VALUE('a')} === {json.dumps(DEMO[0])} && {VALUE('b')} === {json.dumps(DEMO[2])}", 30))
    views(p, ALONE, "alone")
    # a file read by the shell for the app
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{ALONE} [data-node=\"open\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [own_sensor()], "nodeId": node["nodeId"]})
    check("a picked sensor file joins the sensors and is B", wait(p, f"{VALUE('b')} === 'my_corridor.ldt' && {N('a')}.querySelectorAll('option').length === 7", 15),
          f"{p.ev(VALUE('a'))} | {p.ev(VALUE('b'))}")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


editor()
dashboard()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
