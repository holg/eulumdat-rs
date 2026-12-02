"""The editor's Compare tab compares two luminaires by the shared screen `compare`
(eulumdat_app): the second one from the project, from a file or from a link; ten views;
cuts that go together; the numbers; the report. The sensors' comparison is beside it
(`sensor_compare.py`).

    python3 crates/eulumdat-wasm/checks/compare.py [--shots]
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


PAGE = ".compare-page [data-screen=\"compare\"]"
N = lambda node, root=PAGE: f"document.querySelector('{root} [data-node=\"{node}\"]')"
TEXT = lambda node, root=PAGE: f"(({N(node, root)} || {{innerText: ''}}).innerText || '').trim()"
SVG = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('.ui-graphic-base svg') || {{outerHTML: ''}}).outerHTML"
ROWS = f"({N('metrics')} ? {N('metrics')}.querySelectorAll('tbody tr').length : 0)"


def click(p, node, sel="[data-part]"):
    return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")


def choose(p, node, key):
    return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
        s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")


def slide(p, node, value):
    return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input[type=range]'); if (!e) return false;
        e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}})); e.value = '{value}';
        e.dispatchEvent(new Event('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); return true; }})()""")


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"compare_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => b.size < 400000 ? b.text().then(text => window.__saved.push({name, text, size: b.size}))
                : window.__saved.push({name, text: '', size: b.size}));
        }; })()""")


def editor():
    print("== the editor's Compare tab")
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=compare&sample=road-luminaire", settle=8)
    check("the tab is the shared screen", wait(p, f"!!{N('with/other')}", 30))
    check("nothing to compare with yet", p.ev(f"!!{N('none')} && !{N('metrics')}"))
    check("the older panel is gone", not p.ev("!!document.querySelector('.compare-panel, .compare-drop-zone, .compare-table')"))
    offered = p.ev(f"[...{N('with/other')}.querySelectorAll('option')].map(o => o.value).filter(v => v).length")
    check("the project's luminaires are offered", offered > 10 and p.ev(f"[...{N('with/other')}.querySelectorAll('option')].some(o => o.value === 'tpl:fluorescent-luminaire')"), str(offered))

    # one of the project's: the numbers and an overlay of both
    choose(p, "with/other", "tpl:fluorescent-luminaire")
    check("a luminaire of the project is compared with", wait(p, f"{ROWS} > 20 && {SVG('overlay')}.startsWith('<svg')", 10), str(p.ev(ROWS)))
    check("it is named", "fluorescent" in p.ev(TEXT("with/second")).lower(), p.ev(TEXT("with/second")))
    sim = float(p.ev(f"{N('metrics')}.dataset.similarity") or 0)
    check("how alike they are", 0.2 < sim < 0.95 and f"{sim * 100:.1f}" in p.ev(TEXT("similarity")), f"{sim} / {p.ev(TEXT('similarity'))}")
    check("both names in the overlay", "road_luminaire.ldt" in p.ev(SVG("overlay")) and "luorescent" in p.ev(SVG("overlay")))
    check("rows are toned by how much they differ", p.ev(f"{N('metrics')}.querySelectorAll('tbody tr.ui-tone-error, tbody tr[class*=error]').length") > 0
          or p.ev(f"{N('metrics')}.querySelectorAll('tbody [class*=tone]').length") > 0)
    shot(p, "overlay")

    # cuts that go together, and each by itself
    before = p.ev(SVG("overlay"))
    slide(p, "c_a", 2)
    # (to the plane of its own that is nearest: the files' planes differ)
    check("a cut of the first: the second follows", wait(p, f"{SVG('overlay')} !== {json.dumps(before)}", 4)
          and p.ev(TEXT("c_a")).endswith("C 10°") and p.ev(TEXT("c_b")).endswith("C 15°"), p.ev(TEXT("c_a")) + " | " + p.ev(TEXT("c_b")))
    click(p, "linked", "[data-part=check]")
    held = p.ev(TEXT("c_b"))
    slide(p, "c_a", 0)
    check("unlinked: each by itself", wait(p, f"{TEXT('c_a')}.endsWith('C 0°')", 4) and p.ev(TEXT("c_b")) == held, p.ev(TEXT("c_a")) + " | " + p.ev(TEXT("c_b")))

    # every view
    for mode in ["cartesian", "heatmap", "3d", "cone", "isocandela", "isolux", "floodlight", "bug", "lcs"]:
        click(p, "mode", f'[data-part=option][data-key="{mode}"]')
        if mode == "cartesian":
            ok = wait(p, f"{SVG('overlay')}.startsWith('<svg') && {N('overlay')}.dataset.mode === 'cartesian'", 6)
        else:
            ok = wait(p, f"{SVG('a')}.startsWith('<svg') && {SVG('b')}.startsWith('<svg') && {N('a')}.dataset.mode === '{mode}' && {SVG('a')} !== {SVG('b')}", 8)
        check(f"the {mode} view", ok)
    click(p, "mode", "[data-part=option][data-key=isolux]")
    wait(p, f"!!{N('tilt')}", 4)
    before = p.ev(SVG("a"))
    slide(p, "tilt", 30)
    check("a view's setting redraws both", wait(p, f"{SVG('a')} !== {json.dumps(before)}", 5))
    shot(p, "pair")

    # the sensors' comparison beside it; the luminaires' choices stay
    p.ev("[...document.querySelectorAll('.compare-kind-toggle button')].find(b => b.innerText.includes('Sensors')).click()")
    check("the sensors' comparison takes its place", wait(p, "getComputedStyle(document.querySelector('.compare-page')).display === 'none' && !!document.querySelector('.sensor-compare-page [data-screen=sensor-compare]')", 6))
    p.ev("[...document.querySelectorAll('.compare-kind-toggle button')].find(b => b.innerText.trim() === 'Luminaires').click()")
    check("back: the view chosen is still there", wait(p, f"getComputedStyle(document.querySelector('.compare-page')).display !== 'none' && {N('a')}.dataset.mode === 'isolux'", 4))

    # another tab and back: what it is compared with is the app's, it stays
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'Validation').click()")
    wait(p, "!!document.querySelector('.validation-page')", 6)
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'Compare').click()")
    check("after another tab the second luminaire is still there", wait(p, f"{ROWS} > 20 && {TEXT('with/second')}.toLowerCase().includes('fluorescent')", 8), p.ev(TEXT("with/second")))

    # the report, and its source
    catch_downloads(p)
    click(p, "typst_file")
    check("the report's source is saved", wait(p, "window.__saved.length === 1 && window.__saved[0].name === 'comparison_report.typ' && window.__saved[0].size > 2000", 6),
          p.ev("JSON.stringify(window.__saved.map(s => [s.name, s.size]))"))
    # (the compiler keeps the page busy: what the button showed meanwhile is recorded)
    p.ev(f"""(() => {{ window.__busy = []; const n = {N('report')};
        new MutationObserver(() => {{ const b = n.querySelector('button'); if (b && b.disabled) window.__busy.push(b.innerText.trim()); }})
            .observe(n, {{subtree: true, attributes: true, childList: true, characterData: true}}); }})()""")
    click(p, "report")
    check("the report is a PDF", wait(p, "window.__saved.length === 2 && window.__saved[1].name === 'comparison_report.pdf' && window.__saved[1].size > 20000", 90),
          p.ev("JSON.stringify(window.__saved.map(s => [s.name, s.size]))"))
    check("while it was made the button said so and waited", "Exporting..." in (p.ev("window.__busy") or []), str(p.ev("window.__busy")))
    check("and the button is back", wait(p, f"!{N('report')}.querySelector('button').disabled && {TEXT('report')} === 'Export Comparison (.pdf)'", 5))

    # a file as the second luminaire; and none
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "templates", "projector.ldt")
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{PAGE} [data-node=\"with/open\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(path)], "nodeId": node["nodeId"]})
    check("a picked file is compared with", wait(p, f"{TEXT('with/second')}.includes('projector.ldt')", 8), p.ev(TEXT("with/second")))
    check("the luminaire in work is the same", p.ev("document.body.innerText.includes('Road Runner')"))
    click(p, "with/clear")
    check("cleared: nothing to compare with", wait(p, f"!!{N('none')} && !{N('metrics')}", 4))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # a link names what to compare with and the view
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=compare&sample=road-luminaire&compare=wiki-flood&diagram=isocandela", settle=8)
    check("a link's second luminaire and view", wait(p, f"{SVG('b')}.startsWith('<svg') && {N('a')}.dataset.mode === 'isocandela'", 30) and "wiki-flood" in p.ev(TEXT("with/second")),
          p.ev(TEXT("with/second")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    S = "[data-screen=\"compare\"]"
    for q in ["", "&wire=1"]:
        p = browser.Page("wide", "de", viewport=(1400, 1000))
        p.open(f"/app/?screen=compare{q}", settle=4)
        check("without a luminaire it says so" + (" (through JSON)" if q else ""), wait(p, f"!!{N('empty', S)}", 30))
        p.close()


editor()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
