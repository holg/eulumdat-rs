"""The Street Design tab is the shared screen `street` (eulumdat_app): the editor's luminaire on
poles along a road, the standard of a region with its questions (RP-8, EN 13201, CJJ 45), the
roadway's illuminance as a plan with failing cells marked, the checks and the advice, the
optimizer with its three cheapest layouts and the trade-off chart (a layout pressed there is
taken), the observer comparison for the road, the exports, the street handed to the Light scene
and back; the standard in the address bar; by itself in process and through JSON.

    python3 crates/eulumdat-wasm/checks/street.py [--shots]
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


TAB = ".street-page [data-screen=\"street\"]"
ALONE = "[data-screen=\"street\"]"


def tools(p, root=TAB):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    FACT = lambda node, key: f"(({N(node)} || {{dataset: {{}}}}).dataset[{json.dumps(key)}] || '')"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"

    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def typed(node, value):
        return p.ev(f"""(() => {{ const i = {N(node)}.querySelector('input'); if (!i) return false; i.focus(); i.value = {json.dumps(str(value))};
            i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); return true; }})()""")

    return N, TEXT, FACT, VALUE, click, choose, typed


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"street_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.arrayBuffer()).then(b => {
                const bytes = new Uint8Array(b);
                window.__saved.push({name, size: bytes.length, head: String.fromCharCode(...bytes.slice(0, 5)),
                    text: bytes.length < 400000 ? new TextDecoder().decode(bytes) : ''});
            });
        }; })()""")


def saved(p, name, secs=20):
    wait(p, f"window.__saved.some(s => s.name === {json.dumps(name)})", secs)
    return p.ev(f"window.__saved.find(s => s.name === {json.dumps(name)}) || null")


def number(text):
    try:
        return float(text)
    except (TypeError, ValueError):
        return float("nan")


def the_tab():
    print("== the editor's Street Design tab")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/#tab=street&sample=road-luminaire", settle=8)
    N, TEXT, FACT, VALUE, click, choose, typed = tools(p)
    check("the tab is the shared screen (no bundle to launch)", wait(p, f"!!{N('standard')} && !!{N('plan')}", 40)
          and p.ev("!document.querySelector('.street-launcher-button')"))
    check("the editor's luminaire lights the street", "SON" in p.ev(TEXT("source")) or "Road" in p.ev(TEXT("source")) or len(p.ev(TEXT("source"))) > 20, p.ev(TEXT("source")))
    avg = number(p.ev(FACT("stats", "avg")))
    check("the roadway's illuminance", avg > 1 and 0 < number(p.ev(FACT("stats", "min"))) < avg and p.ev(TEXT("stats")).endswith("lx"), p.ev(TEXT("stats")))
    check("the plan is drawn", p.ev(f"{N('plan')}.querySelector('svg').outerHTML.length > 3000"))
    checks = p.ev(f"[...document.querySelectorAll('{TAB} .street-check')].map(c => c.innerText.split('\\n')[0])")
    check("the ordinance and RP-8 are checked", len(checks) == 2 and "MLO" in checks[0] and "RP-8" in checks[1], str(checks))
    catch_downloads(p)
    shot(p, "rp8")

    # another region: its questions, in the address bar
    choose("standard", "en13201")
    check("EN 13201 asks its questions", wait(p, f"!!{N('tree/family')} && !!{N('tree/speed')} && !{N('tree/road')}", 6))
    check("the address bar names the standard", wait(p, "location.hash.includes('tab=street') && location.hash.includes('standard=en13201')", 6), p.ev("location.hash"))
    first = p.ev(FACT("tree/class", "class"))
    choose("tree/speed", "very_high")
    choose("tree/volume", "very_high")
    check("the answers give the class", first.startswith("C") and wait(p, f"{FACT('tree/class', 'class')} !== {json.dumps(first)}", 6), f"{first} {p.ev(FACT('tree/class', 'class'))}")
    check("the check is against that class", wait(p, f"[...document.querySelectorAll('{TAB} .street-check')].some(c => c.innerText.includes({FACT('tree/class', 'class')}))", 6))
    choose("tree/family", "p")
    check("the pedestrian family asks other questions", wait(p, f"!!{N('tree/walking')} && !{N('tree/speed')} && {FACT('tree/class', 'class')}.startsWith('P')", 6))
    choose("standard", "cjj45")
    check("CJJ 45 asks the road's grade", wait(p, f"!!{N('tree/grade')} && !{N('tree/family')}", 6))
    choose("standard", "en13201")
    choose("tree/family", "c")

    # the geometry
    typed("layout/spacing", 20)
    check("closer poles: more light", wait(p, f"parseFloat({FACT('stats', 'avg')}) > {avg * 1.2}", 8), p.ev(TEXT("stats")))
    choose("layout/arrangement", "opposite")
    wait(p, f"{VALUE('layout/arrangement')} === 'opposite'", 4)

    # failing cells
    before = p.ev(f"{N('plan')}.querySelector('svg').outerHTML")
    choose("threshold", "custom")
    check("a custom floor: its ratio and what it means", wait(p, f"!!{N('ratio')} && {TEXT('threshold_note')}.includes('40%')", 6), p.ev(TEXT("threshold_note")))
    click("grid", "input")
    check("the plan follows", wait(p, f"{N('plan')}.querySelector('svg').outerHTML !== {json.dumps(before[:0])} && {N('plan')}.querySelector('svg').outerHTML.length !== {len(before)}", 8))
    click("save_plan")
    plan = saved(p, "street-plan-view.svg")
    check("the plan as a file", bool(plan) and plan["head"].startswith("<svg") and plan["size"] > 3000, str(plan and plan["size"]))
    click("planes")
    check("the luminaire along and across the road", wait(p, f"!!{N('planes_chart')} && {N('planes_chart')}.querySelector('svg').outerHTML.length > 2000", 8))
    shot(p, "en13201")

    # the optimizer
    check("nothing found yet", p.ev(f"!!{N('optimizer/none')} && !{N('optimizer/results')}"))
    click("optimizer/run")
    check("the optimizer finds layouts that pass", wait(p, f"!!{N('optimizer/results')} && parseInt({FACT('optimizer/results', 'passing')}) > 3", 120), p.ev(TEXT("optimizer")))
    cands = p.ev(f"[...document.querySelectorAll('{TAB} .street-candidate')].map(c => ({{s: c.dataset.spacing, h: c.dataset.height, a: c.dataset.arrangement}}))")
    check("its three cheapest", len(cands or []) == 3, str(cands))
    click("optimizer/results/c0/apply")
    check("one applied is the design", wait(p, f"Math.abs(parseFloat({VALUE('layout/spacing')}) - {float(cands[0]['s'])}) < 0.01 && {VALUE('layout/arrangement')} === {json.dumps(cands[0]['a'])}", 8),
          f"{p.ev(VALUE('layout/spacing'))} {cands[0]}")
    check("and it passes the standard", wait(p, f"[...document.querySelectorAll('{TAB} .street-check')].slice(-1)[0].dataset.passed === 'true'", 8))
    click("optimizer/tradeoff")
    check("every passing layout in one chart", wait(p, f"!!{N('optimizer/tradeoff_chart')} && {N('optimizer/tradeoff_chart')}.querySelectorAll('.tradeoff-marker').length > 3", 8))
    # a marker pressed (a real click at its centre)
    spot = p.ev(f"""(() => {{ const ms = [...{N('optimizer/tradeoff_chart')}.querySelectorAll('.tradeoff-marker')]; const m = ms[ms.length - 1];
        const r = m.querySelector('circle:last-of-type').getBoundingClientRect(); m.scrollIntoView({{block: 'center'}});
        const q = m.querySelector('circle:last-of-type').getBoundingClientRect();
        return {{x: q.left + q.width / 2, y: q.top + q.height / 2, s: m.dataset.spacing, h: m.dataset.height}}; }})()""")
    for kind in ["mousePressed", "mouseReleased"]:
        p.send("Input.dispatchMouseEvent", {"type": kind, "x": spot["x"], "y": spot["y"], "button": "left", "clickCount": 1})
    check("a layout pressed in the chart is taken", wait(p, f"Math.abs(parseFloat({VALUE('layout/height')}) - {float(spot['h'])}) < 0.01", 8),
          f"{p.ev(VALUE('layout/spacing'))} {p.ev(VALUE('layout/height'))} {spot}")
    shot(p, "optimizer")
    click("exports/csv")
    csv = saved(p, "street-optimizer.csv")
    check("the optimizer's table as CSV", bool(csv) and csv["text"].startswith("spacing_m,") and len(csv["text"].splitlines()) > 4, str(csv and csv["size"]))
    click("exports/json")
    js = saved(p, "street-optimizer.json")
    check("and as JSON", bool(js) and len(json.loads(js["text"])["candidates"]) == len(csv["text"].splitlines()) - 1, str(js and js["size"]))
    click("exports/report")
    pdf = saved(p, "street-report.pdf", 120)
    check("the report as a PDF", bool(pdf) and pdf["head"].startswith("%PDF") and pdf["size"] > 20000, str(pdf and (pdf["head"], pdf["size"])))

    # the observer comparison
    click("observer", "[data-part=fold]")
    check("the observer comparison for the road", wait(p, f"!!{N('observer/scenarios')} && {TEXT('observer/class')}.includes('Class')", 8), p.ev(TEXT("observer"))[:200])
    check("its state is in the address bar", wait(p, "location.hash.includes('obs=1')", 6), p.ev("location.hash"))

    # to the Light scene and back: the design is as it was left
    spacing = p.ev(VALUE("layout/spacing"))
    click("scene")
    check("the street opens in the Light scene", wait(p, "!!document.querySelector('.rt-scene') && document.body.innerText.includes('Street designer')", 30))
    p.ev("[...document.querySelectorAll('button.tab')].find(b => /Street Design/.test(b.innerText)).click()")
    check("back in the tab the design is as it was left", wait(p, f"!!{N('layout/spacing')} && {VALUE('layout/spacing')} === {json.dumps(spacing)} && !!{N('optimizer/results')}", 20),
          f"{p.ev(VALUE('layout/spacing'))} {spacing}")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # a link opens the standard and the panel
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/#tab=street&sample=demo-led-3000k&standard=en13201&obs=1", settle=8)
    N, TEXT, FACT, VALUE, click, choose, typed = tools(p)
    check("a link's standard and panel", wait(p, f"{VALUE('standard')} === 'en13201' && !!{N('observer/scenarios')}", 40), p.ev("location.hash"))
    gross = number(p.ev(FACT("observer/scenarios", "deltaGross")))
    check("the demo LED: 4.6 % between the observers", abs(gross - 4.64) < 0.1, str(gross))
    # German
    p.ev("(() => { const s = [...document.querySelectorAll('header select, .app-header select')].find(s => [...s.options].some(o => o.value === 'de')); s.value = 'de'; s.dispatchEvent(new Event('change', {bubbles: true})); })()")
    check("in German", wait(p, f"{TEXT('layout')}.includes('Mastabstand') || {TEXT('layout')}.includes('Lichtpunkt')", 10), p.ev(TEXT("layout"))[:120])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_itself():
    for q, how in [("", "in process"), ("&wire=1", "through JSON")]:
        print(f"== the street designer by itself, {how}")
        p = browser.Page("wide", "en", viewport=(1300, 1300))
        p.open(f"/app/?screen=luminaire{q}", settle=6)
        p.open(f"/app/?screen=street{q}#standard=en13201", settle=6)
        N, TEXT, FACT, VALUE, click, choose, typed = tools(p, ALONE)
        check("it opens with the link's standard", wait(p, f"{VALUE('standard')} === 'en13201'", 30), p.ev("location.hash"))
        check("without a luminaire it says what it needs", p.ev(f"!!{N('none')} && !{N('plan')}"))
        p.close()


if __name__ == "__main__":
    the_tab()
    by_itself()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the street designer as a shared screen")
