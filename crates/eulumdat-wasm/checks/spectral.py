"""The Spectral tab is the shared screen `spectral` (eulumdat_app): the spectrum's picture, its
metrics, its colour quality and the TM-30 values hue by hue; spectral weighting (its own
screen, `weighting.py`) is offered in the screen's chooser and shown below it; the File menu saves the picture
shown; a spectrum file is attached through the editor; a dashboard tile asks for a view.

    python3 crates/eulumdat-wasm/checks/spectral.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
HERE = os.path.dirname(os.path.abspath(__file__))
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


PAGE = ".spectral-page [data-screen=\"spectral\"]"
N = lambda node, root=PAGE: f"document.querySelector('{root} [data-node=\"{node}\"]')"
TEXT = lambda node, root=PAGE: f"(({N(node, root)} || {{innerText: ''}}).innerText || '').trim()"
SVG = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('.ui-graphic-base svg') || {{outerHTML: ''}}).outerHTML"
VIEWS = f"[...{N('view')}.querySelectorAll('[data-part=option]')].map(o => o.dataset.key)"
SHOWN = f"(({N('view')}.querySelector('[data-part=option].is-on, [data-part=option][aria-pressed=true], [data-part=option][aria-checked=true]') || {{dataset: {{}}}}).dataset.key || '')"
MENU = "[...document.querySelectorAll('[data-screen=\"app-bar\"] [data-node=\"file\"] [data-part=menu-item]')]"
EXPORT = f"({MENU}.find(e => e.dataset.key === 'svg') || {{innerText: '', textContent: '', disabled: true}})"
WEIGHTING = "document.querySelector('.spectral-tab .weighting-page [data-screen=weighting]')"


def view(p, key):
    return p.ev(f"(() => {{ const e = {N('view')}.querySelector('[data-part=option][data-key=\"{key}\"]'); if (!e) return false; e.click(); return true; }})()")


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"spectral_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.text()).then(text => window.__saved.push({name, text}));
        }; })()""")


def measured():
    print("== a luminaire with a measured spectrum")
    p = browser.Page("wide", "en", viewport=(1400, 1250))
    p.open("/app/#tab=spectral&sample=demo-led-3000k", settle=8)
    check("the tab is the shared screen", wait(p, f"!!{N('view')} && {SVG('spd')}.startsWith('<svg')", 30))
    check("the older tab's markup is gone", not p.ev("!!document.querySelector('.spectral-sub-tabs, .spectral-tab-container, .metrics-grid')"))
    check("five views: the screen's four and the host's weighting", p.ev(VIEWS) == ["spd", "metrics", "weighting", "colour-quality", "tm30-hue"], str(p.ev(VIEWS)))
    check("what the spectrum is, at a glance", p.ev(f"{N('origin')}.dataset.origin") == "measured" and p.ev(TEXT("origin")) == "Direct SPD", p.ev(TEXT("origin")))
    check("its colour quality in a line", p.ev(f"{N('summary')}.dataset.rf") == "82.6" and p.ev(f"{N('summary')}.dataset.cct") == "3021" and p.ev(TEXT("ra")).endswith("82"),
          str(p.ev(f"{N('summary')}.dataset.rf")))
    check("nothing to attach: it has its spectrum", not p.ev(f"!!{N('attach')}"))
    check("the address bar says the view", wait(p, "location.hash.includes('spectralview=spd')", 6), p.ev("location.hash"))
    check("the File menu saves the spectrum's picture", wait(p, f"{EXPORT}.textContent.trim() === 'Export SVG (Spectral)' && !{EXPORT}.disabled", 5), p.ev(f"{EXPORT}.textContent"))
    catch_downloads(p)
    p.ev(f"{EXPORT}.click()")
    check("as a file of its own", wait(p, "window.__saved.length === 1 && window.__saved[0].text.startsWith('<svg')", 6), str(p.ev("window.__saved.map(s => s.name)")))
    shot(p, "spd")

    view(p, "metrics")
    check("the metrics: range, melanopic, shares", wait(p, f"!!{N('range')} && !!{N('melanopic')} && {SVG('par/bars')}.startsWith('<svg')", 6))
    der = float(p.ev(f"{N('melanopic')}.dataset.der") or 0)
    check("the melanopic DER of a warm white LED", 0.3 < der < 0.6 and "lx" in p.ev(TEXT("melanopic")), str(der))
    check("a detail keeps its lines", p.ev(f"getComputedStyle({N('melanopic')}.querySelector('.ui-value-detail')).whiteSpace") == "pre-line")
    check("far red and R:FR for plants", p.ev(f"!!{N('plants/far_red')}"))
    shot(p, "metrics")

    view(p, "colour-quality")
    check("colour quality: the card", wait(p, f"{SVG('card')}.startsWith('<svg') && {N('card')}.dataset.rf === '82.6'", 8))
    check("R1 to R15", p.ev(f"{N('ri/values')}.querySelectorAll('thead th').length") == 15 and p.ev(f"{N('ri/values')}.querySelectorAll('tbody td')[8].innerText.trim()") == "10")
    check("the address bar follows", wait(p, "location.hash.includes('spectralview=colour-quality')", 6), p.ev("location.hash"))
    p.ev("window.__saved = []")
    p.ev(f"{N('save')}.querySelector('[data-part]').click()")
    check("the card is saved, the light one", wait(p, "window.__saved.length === 1 && window.__saved[0].name === 'colour_quality.svg' && window.__saved[0].text.includes('Colour quality')", 6),
          str(p.ev("window.__saved.map(s => s.name)")))
    p.ev("window.__saved = []")
    p.ev(f"{EXPORT}.click()")
    # (the File menu names its files after the opened file)
    check("the File menu saves the card too", wait(p, "window.__saved.length === 1 && window.__saved[0].name.endsWith('.svg') && window.__saved[0].text.includes('Colour quality')", 6),
          str(p.ev("window.__saved.map(s => s.name)")))
    shot(p, "colour_quality")

    view(p, "tm30-hue")
    check("hue by hue: the bars and sixteen bins", wait(p, f"{SVG('hue')}.startsWith('<svg') && {N('bins')}.querySelectorAll('tbody tr').length === 16", 6))

    # the host's own view: the older weighting view below, nothing of the screen's
    view(p, "weighting")
    check("the weighting view takes the place", wait(p, f"!!{WEIGHTING} && !{N('spd')} && !{N('hue')}", 8))
    check("its result for this spectrum", wait(p, "!!document.querySelector('.spectral-tab [data-ratio]')", 10))
    check("the address bar says so", wait(p, "location.hash.includes('spectralview=weighting')", 6), p.ev("location.hash"))
    check("the File menu has no picture of the screen's then", wait(p, f"{EXPORT}.disabled === true || !{EXPORT}.textContent", 5), p.ev(f"{EXPORT}.textContent"))
    shot(p, "weighting")
    view(p, "spd")
    check("back to the spectrum: the weighting view is gone", wait(p, f"!{WEIGHTING} && {SVG('spd')}.startsWith('<svg')", 6))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def links():
    print("== links and requests")
    p = browser.Page("wide", "de", viewport=(1400, 1250))
    p.open("/app/#tab=spectral&sample=demo-led-3000k&spectralview=colour-quality", settle=8)
    check("a link's view", wait(p, f"{SVG('card')}.startsWith('<svg')", 30))
    check("the card in German", "Farbqualität" in p.ev(SVG("card")) or "Farb" in p.ev(SVG("card")), p.ev(SVG("card"))[:200])
    p.close()
    p = browser.Page("wide", "en", viewport=(1400, 1250))
    p.open("/app/#tab=spectral&sample=demo-led-3000k&spectralview=porphyrin", settle=8)
    check("an older link's name of the weighting view", wait(p, f"!!{WEIGHTING}", 30))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # the start page's colour quality card (it brings a luminaire with a spectrum)
    p = browser.Page("wide", "en", viewport=(1400, 1250))
    p.open("/app/", settle=8)
    cards = "[...document.querySelectorAll('[data-screen=\"overview\"] [data-kind=card]')]"
    check("the start page's tools", wait(p, f"{cards}.length > 10", 30))
    p.ev(f"{cards}.find(c => c.dataset.node.endsWith('/hl_colour')).querySelector('[data-part]').click()")
    check("a card opens the tab on its view", wait(p, f"{SVG('card')}.startsWith('<svg')", 30), p.ev("location.hash"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def made_up():
    print("== a luminaire without a spectrum")
    p = browser.Page("wide", "en", viewport=(1400, 1250))
    p.open("/app/#tab=spectral&sample=fluorescent-luminaire&spectralview=colour-quality", settle=8)
    check("no colour quality without a measured spectrum: the SPD", wait(p, f"!!{N('view')} && {SVG('spd')}.startsWith('<svg')", 30)
          and p.ev(VIEWS) == ["spd", "metrics", "weighting"], str(p.ev(VIEWS)))
    check("it says where the spectrum is from", p.ev(f"{N('origin')}.dataset.origin") in ("synthesized", "sample"), str(p.ev(f"{N('origin')}.dataset.origin")))
    check("a file can be attached, a chart digitized", p.ev(f"!!{N('attach')} && !!{N('chart')}"))
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{PAGE} [data-node=\"attach\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(os.path.join(HERE, "..", "..", "eulumdat-app", "demo", "demo_led_3000k.spd"))], "nodeId": found["nodeId"]})
    check("an attached spectrum is measured: colour quality is offered", wait(p, f"{N('origin')}.dataset.origin === 'measured' && {VIEWS}.length === 5", 15), str(p.ev(VIEWS)))
    check("the editor says where it went", wait(p, "!!document.querySelector('.spectrum-notice')", 6))
    # (the view the link asked for is there now)
    check("and the colour quality the link asked for", wait(p, f"{SVG('card')}.startsWith('<svg') && {N('card')}.dataset.rf === '82.6'", 8), p.ev("location.hash"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    S = "[data-screen=\"spectral\"]"
    for q in ["", "&wire=1"]:
        p = browser.Page("wide", "en", viewport=(1400, 1000))
        p.open(f"/app/?screen=spectral{q}", settle=4)
        check("without a luminaire it says so" + (" (through JSON)" if q else ""), wait(p, f"!!{N('empty', S)}", 30))
        p.close()


measured()
links()
made_up()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
