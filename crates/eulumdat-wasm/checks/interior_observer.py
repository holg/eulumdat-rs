"""The Interior designer's "Observer comparison" is the shared screen `interior-observer`
(eulumdat_app), hosted under the designer's results: what the design means under the CIE 10°
observer (gross and net scenario, flux-equivalent count, smallest whole layout, dimming
fraction, ΔAECLD). Its settings stay in the designer's link; folded, it computes nothing.

    python3 crates/eulumdat-wasm/checks/interior_observer.py [--shots]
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


# (in the Interior designer the comparison is the designer's part `o`)
PAGE = ".interior-designer [data-screen=\"interior\"]"
ALONE = "[data-screen=\"interior-observer\"]"


def tools(p, root, prefix=""):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{prefix}{node}\"]')"

    def text(node):
        return p.ev(f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()")

    def rows():
        return p.ev(f"[...({N('observer/scenarios')} || document.createElement('i')).querySelectorAll('tbody tr')].map(r => [...r.querySelectorAll('td')].map(c => c.innerText.trim()))")

    def fact(key):
        return p.ev(f"parseFloat(({N('observer/scenarios')} || {{dataset: {{}}}}).dataset[{json.dumps(key)}] || 'NaN')")

    def type_in(node, value):
        return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input'); if (!e) return false; e.focus();
            e.value = {json.dumps(value)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
            e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); return true; }})()""")

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return true; }})()""")

    def fold():
        return p.ev(f"(() => {{ const e = {N('observer')}.querySelector('[data-part=fold]'); if (!e) return false; e.click(); return true; }})()")

    return N, text, rows, fact, type_in, choose, fold


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"interior_observer_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def in_the_designer():
    print("== under the Interior designer's results")
    p = browser.Page("wide", "en", viewport=(1400, 1200))
    p.open("/app/#interior?preset=2&sample=demo-led-3000k&sensor=none&obs=1", settle=10)
    N, text, rows, fact, type_in, choose, fold = tools(p, PAGE, "o/")
    check("the panel is the shared screen, open as the link says", wait(p, f"!!{N('observer/scenarios')}", 40))
    check("the older panel is gone", not p.ev("!!document.querySelector('details.observer-panel, .observer-row, .observer-hours')"))
    r = rows()
    check("gross and net scenario", len(r) == 2 and r[0][0].startswith("Gross") and r[1][0].startswith("Net"), str(r))
    check("the demo LED: 4.64 % between the observers", abs(fact("deltaGross") - 4.64) < 0.05 and r[0][1] == "4.64 %", str(fact("deltaGross")))
    check("whole-luminaire layouts were found", all("lx" in row[3] for row in r), str([row[3] for row in r]))
    check("the classroom's baseline", "24 luminaires" in text("observer/baseline") and "AECLD 12.15" in text("observer/baseline"), text("observer/baseline"))
    check("held to the design's own uniformity", "0.52" in text("observer/u0_note"), text("observer/u0_note"))
    check("the panel was brought into view", wait(p, "(() => { const t = document.querySelector('.observer-panel').getBoundingClientRect().top; return t > -5 && t < 900; })()", 6))
    check("the address keeps it open", "obs=1" in p.ev("location.hash"), p.ev("location.hash")[-60:])
    shot(p, "classroom")
    # the paper
    p.ev("window.__opened = []; window.open = (url) => { window.__opened.push(url); return null; }")
    p.ev(f"{N('observer/method')}.querySelector('[data-part=button]').click()")
    check("the method's line opens the paper", wait(p, "window.__opened.length === 1 && window.__opened[0].includes('10.1038/s41598-026-79196-5')", 4), str(p.ev("window.__opened")))

    # ---- settings: the comparison follows, the designer's link carries them
    type_in("observer/hours", "4000")
    check("more hours: more consumption", wait(p, f"{N('observer/baseline')}.innerText.includes('AECLD 21.6')", 6) and "obsh=4000" in p.ev("location.hash"), text("observer/baseline"))
    choose("observer/reference", "none")
    check("no reference: the gross scenario alone", wait(p, f"{N('observer/scenarios')}.querySelectorAll('tbody tr').length === 1", 6) and "obsref=none" in p.ev("location.hash"), p.ev("location.hash")[-80:])
    choose("observer/reference", "FL")
    check("a fluorescent reference", wait(p, f"{N('observer/scenarios')}.querySelectorAll('tbody tr').length === 2", 6) and "fluorescent" in rows()[1][0], str(rows()))
    type_in("observer/u0", "0,2")
    check("a uniformity the design reaches: no note", wait(p, f"!{N('observer/u0_note')}", 6) and "obsu0=0.20" in p.ev("location.hash"), p.ev("location.hash")[-80:])

    # ---- the 10° setting: its illuminance is named, the design's results stay
    lux = "[...document.querySelectorAll('td.val')].map(e => e.innerText).filter(t => t.endsWith('lux')).slice(0, 2)"
    before = p.ev(lux)
    p.ev("""(() => { const s = document.querySelector('[data-screen="app-bar"] [data-node="observer"] select'); s.value = 'v10'; s.dispatchEvent(new Event('change', {bubbles: true})); })()""")
    check("under the 10° setting its illuminance is shown", wait(p, f"!!{N('observer/em10')} && {N('observer/em10')}.innerText.includes('593 lx')", 6), text("observer/em10"))
    check("the design's own results stay on the 2° observer", p.ev(lux) == before, f"{before} → {p.ev(lux)}")
    p.ev("""(() => { const s = document.querySelector('[data-screen="app-bar"] [data-node="observer"] select'); s.value = 'v2'; s.dispatchEvent(new Event('change', {bubbles: true})); })()""")
    wait(p, f"!{N('observer/em10')}", 6)

    # ---- the design changes: the comparison follows
    p.ev("""(() => { const i = document.querySelector('.interior-designer [data-node="room/target"] input'); i.focus(); i.value = '300';
        i.dispatchEvent(new Event('input', {bubbles: true})); i.dispatchEvent(new Event('change', {bubbles: true})); i.blur(); })()""")
    check("another target: another installation", wait(p, f"!{N('observer/baseline')}.innerText.includes('24 luminaires')", 8), text("observer/baseline"))

    # ---- folded: nothing drawn, the link says so; open again
    fold()
    check("folded: nothing of it is drawn", wait(p, f"!{N('observer/scenarios')} && !{N('observer/hours')} && !location.hash.includes('obs=1')", 6), p.ev("location.hash")[-60:])
    fold()
    check("open again", wait(p, f"!!{N('observer/scenarios')} && location.hash.includes('obs=1')", 6))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # ---- a link's settings; a luminaire with a colour temperature only
    p = browser.Page("wide", "de", viewport=(1400, 1200))
    p.open("/app/#interior?preset=2&sample=fluorescent-luminaire&sensor=none&obs=1&obsh=3000&obsref=none", settle=10)
    N, text, rows, fact, type_in, choose, fold = tools(p, PAGE, "o/")
    check("a link's settings", wait(p, f"!!{N('observer/hours')}", 40) and p.ev(f"{N('observer/hours')}.querySelector('input').value") == "3000"
          and p.ev(f"{N('observer/reference')}.querySelector('select').value") == "none", p.ev("location.hash")[-80:])
    check("a spectrum made from the colour temperature is said to be one", wait(p, f"!!{N('observer/synthesized')} || !!{N('observer/none')}", 8),
          text("observer"))
    check("in German", "Beobachter" in text("observer"), text("observer")[:60])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # ---- closed from the start: there, folded, and quiet
    p = browser.Page("wide", "en", viewport=(1400, 1200))
    p.open("/app/#interior?preset=2&sample=demo-led-3000k&sensor=none", settle=10)
    N, text, rows, fact, type_in, choose, fold = tools(p, PAGE, "o/")
    check("without obs=1 the panel is folded", wait(p, f"!!{N('observer')}", 40) and not p.ev(f"!!{N('observer/scenarios')}"))
    fold()
    check("opened by hand", wait(p, f"!!{N('observer/scenarios')} && location.hash.includes('obs=1')", 8))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    for q in ["", "&wire=1"]:
        tag = "alone" + (" (through JSON)" if q else "")
        p = browser.Page("wide", "en", viewport=(1400, 1000))
        p.open(f"/app/?screen=interior-observer{q}#preset=2", settle=4)
        N, text, rows, fact, type_in, choose, fold = tools(p, ALONE)
        check(f"{tag}: without a luminaire it says what it needs", wait(p, f"!!{N('observer/none')} && !!{N('observer/hours')}", 30))
        check(f"{tag}: no report to go into", not p.ev(f"!!{N('observer/include')}"))
        errors = p.page_errors()
        check(f"{tag}: no errors", not errors, str(errors[:3]))
        p.close()


in_the_designer()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
