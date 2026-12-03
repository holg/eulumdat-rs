"""The virtual goniophotometer is the shared screen `goniometer` (eulumdat_app): the editor's
tab traces the editor's luminaire photon by photon, bare or behind a cover (a preset, own
values, a transmittance curve), in batches that can be paused; with the luminaire's spectrum
the traced spectrum is weighted per zone, and the traced luminaire opens in the editor. The
browser's GPU is its second engine. By itself (`?wasm=goniosim`) it offers samples and takes
a ray file's near field in the luminaire's place, also the rays the TM-25 viewer left.

    python3 crates/eulumdat-wasm/checks/goniometer.py [--shots]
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


TAB = ".goniometer-page [data-screen=\"goniometer\"]"


def tools(p, root=TAB):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    FACT = lambda node, key: f"(({N(node)} || {{dataset: {{}}}}).dataset[{json.dumps(key)}] || '')"

    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def chip(node, key):
        return click(node, f"[data-part=option][data-key=\"{key}\"]")

    def slide(node, value):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('input[type=range]'); if (!s) return false;
            s.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}})); s.value = {json.dumps(str(value))};
            s.dispatchEvent(new Event('input', {{bubbles: true}})); s.dispatchEvent(new Event('change', {{bubbles: true}}));
            s.dispatchEvent(new PointerEvent('pointerup', {{bubbles: true}})); return true; }})()""")

    def typed(node, text):
        return p.ev(f"""(() => {{ const t = {N(node)}.querySelector('textarea'); if (!t) return false; t.focus(); t.value = {json.dumps(text)};
            t.dispatchEvent(new Event('input', {{bubbles: true}})); t.blur(); return true; }})()""")

    return N, TEXT, FACT, click, choose, chip, slide, typed


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"goniometer_{name}.png")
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
                window.__saved.push({name, size: bytes.length, text: bytes.length < 400000 ? new TextDecoder().decode(bytes) : ''});
            });
        }; })()""")


def saved(p, name, secs=15):
    wait(p, f"window.__saved.some(s => s.name === {json.dumps(name)})", secs)
    return p.ev(f"window.__saved.find(s => s.name === {json.dumps(name)}) || null")


def pick_file(p, root, node, path):
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{root} [data-node=\"{node}\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(path)], "nodeId": found["nodeId"]})


def done(FACT):
    return f"parseInt({FACT('progress', 'done')} || '0')"


def traced(p, FACT, photons, secs=180):
    """Wait until `photons` are traced and the trace has stopped."""
    return wait(p, f"{done(FACT)} === {photons} && {FACT('progress', 'running')} === 'false'", secs)


def percent(text):
    try:
        return float(text.split("\n")[-1].replace("%", "").strip())
    except ValueError:
        return float("nan")


def picture(N, pane):
    return f"(({N(pane + '/picture')} || document.createElement('i')).querySelector('svg') || {{outerHTML: ''}}).outerHTML"


def the_tab():
    print("== the editor's Goniophotometer tab")
    p = browser.Page("wide", "en", viewport=(1500, 1300))
    p.open("/app/#tab=goniosim&sample=demo-led-3000k", settle=8)
    N, TEXT, FACT, click, choose, chip, slide, typed = tools(p)
    check("the tab is the shared screen", wait(p, f"!!{N('trace')} && !!{N('cover/material')}", 40))
    check("the editor's luminaire is the source", "demo_led_3000" in p.ev(TEXT("source/name")), p.ev(TEXT("source/name")))
    check("its spectrum goes into the trace unless switched off", p.ev(f"!!{N('source/use_spectrum')} && {N('source/use_spectrum')}.querySelector('input').checked"))
    check("nothing traced yet", p.ev(f"!!{N('simulated/none')} && !{N('simulated/picture')} && !{N('spectral')}") and p.ev(TEXT("progress")).endswith("0 / 1,000,000"),
          p.ev(TEXT("progress")))
    check("the original is drawn", wait(p, f"{picture(N, 'original')}.length > 2000", 10))
    catch_downloads(p)
    shot(p, "start")

    # a bare luminaire, with its spectrum
    chip("photons", "10000")
    click("trace")
    check("10 000 photons are traced", traced(p, FACT, 10000), p.ev(TEXT("progress")))
    check("every photon of a bare luminaire comes out", percent(p.ev(TEXT("stats/detected"))) > 99.9 and percent(p.ev(TEXT("stats/absorbed"))) < 0.1,
          p.ev(TEXT("stats/detected")))
    check("the traced distribution is drawn beside the original", wait(p, f"{picture(N, 'simulated')}.length > 2000", 10) and p.ev(FACT("simulated", "photons")) == "10000")
    check("the address bar has the photon count", wait(p, "location.hash.includes('tab=goniosim') && location.hash.includes('photons=10000')", 6), p.ev("location.hash"))
    ratio = float(p.ev("(document.querySelector('.gonio-dose') || {dataset: {}}).dataset.ratio || '0'"))
    check("the traced spectrum's porphyrin dose is the luminaire's (0.68 × A)", abs(ratio - 0.68) < 0.06, str(ratio))
    rows = p.ev(f"{N('spectral/dose/zones')} ? {N('spectral/dose/zones')}.querySelectorAll('tbody tr').length : 0")
    check("the dose per zone of γ", rows >= 5 and "0–10°" in p.ev(TEXT("spectral/dose/zones")), str(rows))
    check("emitted and traced spectrum are drawn", p.ev(f"{N('spectral/spectra')}.querySelector('svg').outerHTML.length > 800"))
    choose("spectral/dose/curve", "builtin:melanopic")
    check("another weighting curve: another dose", wait(p, f"Math.abs(parseFloat(document.querySelector('.gonio-dose').dataset.ratio) - {ratio}) > 0.05", 6),
          p.ev("document.querySelector('.gonio-dose').dataset.ratio"))
    shot(p, "bare")

    # the traced files
    click("export")
    ldt = saved(p, "goniosim-export.ldt")
    lines = ldt["text"].splitlines() if ldt else []
    check("the traced distribution as an LDT file", len(lines) > 60, f"{len(lines)} lines: {lines[:3]}")
    click("spectral/save_traced")
    xml = saved(p, "goniosim_simulated.xml")
    check("the traced luminaire with its spectrum as a document", bool(xml) and "SpectralDistribution" in xml["text"], str(xml and xml["size"]))

    # a cover
    choose("cover/material", "opal-pmma")
    check("a cover: its values are shown, the trace starts anew", wait(p, f"!!{N('cover/transmittance')} && {done(FACT)} === 0 && !!{N('simulated/none')}", 6))
    check("the address bar names the cover", wait(p, "location.hash.includes('cover=opal-pmma')", 6), p.ev("location.hash"))
    click("trace")
    check("traced behind opal PMMA", traced(p, FACT, 10000), p.ev(TEXT("progress")))
    through, back = percent(p.ev(TEXT("stats/detected"))), percent(p.ev(TEXT("stats/returned")))
    check("about half comes through, most of the rest goes back into the luminaire", 38 < through < 62 and back > 30, f"{through} {back}")
    shot(p, "opal")
    slide("cover/transmittance", 80)
    check("a value changed by hand: the cover is the user's own", wait(p, f"{N('cover/material')}.querySelector('select').value === 'custom' && {done(FACT)} === 0", 6),
          p.ev(f"{N('cover/material')}.querySelector('select').value"))
    check("the address bar follows", wait(p, "location.hash.includes('cover=custom')", 6), p.ev("location.hash"))

    # a transmittance curve
    typed("cover/filter", "380 0\n490 0\n510 90\n600 90\n780 90\n")
    check("a transmittance curve is read", wait(p, "!!document.querySelector('.gonio-filter-ok')", 6) and "5" in p.ev("document.querySelector('.gonio-filter-ok').innerText"))
    click("trace")
    check("traced through the curve", traced(p, FACT, 10000), p.ev(TEXT("progress")))
    typed("cover/filter", "380 x\n")
    check("what cannot be read is said", wait(p, "!!document.querySelector('.gonio-filter-error') && !document.querySelector('.gonio-filter-ok')", 6))
    typed("cover/filter", "")
    choose("cover/material", "none")
    check("no cover: its values are gone", wait(p, f"!{N('cover/transmittance')} && !{N('cover/filter')}", 6))

    # the views
    before = p.ev(picture(N, "original"))
    chip("diagram", "cartesian")
    check("another view of both distributions", wait(p, f"{picture(N, 'original')} !== {json.dumps(before)} && {picture(N, 'original')}.length > 2000", 8)
          and wait(p, "location.hash.includes('gdiagram=cartesian')", 6), p.ev("location.hash"))
    chip("diagram", "polar")
    check("the usual view leaves the address bar", wait(p, "!location.hash.includes('gdiagram')", 6), p.ev("location.hash"))

    # paused and taken up again
    chip("photons", "1000000")
    click("trace")
    check("a long trace is seen growing", wait(p, f"{done(FACT)} > 0 && {done(FACT)} < 1000000", 60), p.ev(TEXT("progress")))
    check("while it runs the button pauses", p.ev(TEXT("trace")) == "Pause", p.ev(TEXT("trace")))
    click("trace")
    wait(p, f"{FACT('progress', 'running')} === 'false'", 10)
    p.pump(1.5)
    at = p.ev(done(FACT))
    p.pump(1.5)
    check("paused: it stands still", 0 < at < 1000000 and p.ev(done(FACT)) == at and p.ev(TEXT("trace")) == "Resume", f"{at} {p.ev(done(FACT))} {p.ev(TEXT('trace'))}")
    click("trace")
    check("taken up again: it goes on from there", wait(p, f"{done(FACT)} > {at}", 60), p.ev(TEXT("progress")))
    click("reset")
    check("reset: nothing traced", wait(p, f"{done(FACT)} === 0 && !!{N('simulated/none')}", 6) and p.ev(TEXT("trace")) == "Trace", p.ev(TEXT("progress")))
    p.pump(1.0)
    check("and it stays so (a batch that was at work is dropped)", p.ev(done(FACT)) == 0)

    # the traced luminaire opens in the editor
    chip("photons", "10000")
    click("trace")
    traced(p, FACT, 10000)
    click("spectral/open_traced")
    check("the traced luminaire with its spectrum opens in the editor", wait(p, "document.body.innerText.includes('_simulated.xml')", 15),
          p.ev("(document.querySelector('.current-file, .file-info') || document.body).innerText.slice(0, 200)"))
    check("the goniometer then has that luminaire", wait(p, f"{TEXT('source/name')}.includes('_simulated') && {done(FACT)} === 0", 10), p.ev(TEXT("source/name")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def the_gpu():
    print("== the browser's GPU as the second engine")
    p = browser.Page("wide", "en", viewport=(1500, 1300))
    p.open("/app/#tab=goniosim&sample=fluorescent-luminaire&photons=100000", settle=8)
    N, TEXT, FACT, click, choose, chip, slide, typed = tools(p)
    wait(p, f"!!{N('trace')}", 40)
    check("a luminaire without a spectrum says so", p.ev(f"!!{N('source/no_spectrum')} && !{N('source/use_spectrum')}"))
    if not p.ev("!!navigator.gpu"):
        check("without WebGPU no engine is offered", p.ev(f"!{N('engine')}"))
        p.close()
        return
    check("the engine can be chosen, and a picture of a room", p.ev(f"!!{N('engine')}") and p.ev(f"!!{N('diagram')}.querySelector('[data-key=render]')"))
    chip("engine", "gpu")
    chip("diagram", "render")
    check("the room's picture waits for a trace", wait(p, f"!!{N('simulated/render_hint')} && !!{N('camera')}", 6))
    click("trace")
    check("the GPU's answer is taken (or the CPU traced in its place)", traced(p, FACT, 100000, 240), p.ev(TEXT("progress")))
    fell_back = p.ev(f"!!{N('gpu_failed')}")
    print("     (the GPU " + ("gave up: the CPU traced" if fell_back else "traced") + ")")
    through = percent(p.ev(TEXT("stats/detected")))
    check("the bare luminaire's light comes out", through > 95, str(through))
    if not fell_back:
        check("the room is drawn", wait(p, f"!!{N('simulated/render')} && !{N('simulated/render_hint')}", 30))
        shot(p, "room")
        chip("camera", "top")
        check("another camera: the picture is the next trace's", wait(p, f"!!{N('simulated/render_hint')}", 6))
    chip("diagram", "polar")
    check("the traced distribution in the usual view", wait(p, f"{picture(N, 'simulated')}.length > 2000", 10))
    # a cover with a transmittance curve is the CPU's
    choose("cover/material", "clear-pmma")
    typed("cover/filter", "380 0\n490 0\n510 90\n600 90\n780 90\n")
    if not fell_back:
        check("a curve is the CPU's work, and without a spectrum it has nothing to act on", wait(p, f"!!{N('cpu_note')} && !!{N('cover/filter_unused')}", 6))
    errors = [e for e in p.page_errors() if "GPU tracer" not in e]
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_itself():
    print("== the goniophotometer as the whole page")
    ALONE = ".goniometer-alone [data-screen=\"goniometer\"]"
    p = browser.Page("wide", "en", viewport=(1500, 1300))
    p.open("/app/?wasm=goniosim", settle=8)
    N, TEXT, FACT, click, choose, chip, slide, typed = tools(p, ALONE)
    check("the page is the shared screen", wait(p, f"!!{N('trace')} && !!{N('source/sample')}", 40))
    check("it has its title and the language", "Virtual Goniophotometer" in p.ev("document.querySelector('.goniometer-alone').innerText")
          and p.ev("!!document.querySelector('.goniometer-alone-bar select')"))
    check("a sample is there to trace", wait(p, f"{TEXT('source/name')}.includes('fluorescent')", 10), p.ev(TEXT("source/name")))
    choose("source/sample", "projector")
    check("another sample", wait(p, f"{TEXT('source/name')}.includes('projector')", 10), p.ev(TEXT("source/name")))
    chip("photons", "10000")
    check("the page's link is its state", wait(p, "location.hash.includes('photons=10000')", 6), p.ev("location.hash"))
    click("trace")
    check("traced", traced(p, FACT, 10000), p.ev(TEXT("progress")))
    shot(p, "alone")

    # a ray file in the luminaire's place
    pick_file(p, ALONE, "source/open", browser.fixture("two_colours.TM25RAY"))
    check("a ray file takes the luminaire's place", wait(p, f"!!{N('source/rays')} && {FACT('source/rays', 'total')} === '2000'", 20), p.ev(TEXT("source/name")))
    check("its rays' colours are told", p.ev("(document.querySelector('.gonio-ray-colour') || {dataset: {}}).dataset.coloured") == "true"
          and "450" in p.ev("document.querySelector('.gonio-ray-colour').innerText"), p.ev("(document.querySelector('.gonio-ray-colour') || {innerText: ''}).innerText"))
    check("the trace starts anew", p.ev(done(FACT)) == 0)
    click("trace")
    check("the rays are replayed", traced(p, FACT, 10000), p.ev(TEXT("progress")))
    zones = p.ev(f"[...{N('spectral/dose/zones')}.querySelectorAll('tbody tr')].map(r => [...r.querySelectorAll('td')].map(c => c.innerText.trim()))")
    by_zone = {z[0]: z for z in zones or []}
    check("blue on the axis, amber at the side: the dose differs by zone", "0–10°" in by_zone and "50–60°" in by_zone and by_zone["0–10°"][1] != by_zone["50–60°"][1], str(zones)[:300])
    shot(p, "rays")
    click("source/no_rays")
    check("the luminaire again", wait(p, f"!{N('source/rays')} && {TEXT('source/name')}.includes('projector')", 8), p.ev(TEXT("source/name")))

    # German
    p.ev("(() => { const s = document.querySelector('.goniometer-alone-bar select'); s.value = 'de'; s.dispatchEvent(new Event('change', {bubbles: true})); })()")
    check("in German", wait(p, f"{TEXT('source/sample')}.includes('Beispiel') && document.querySelector('.goniometer-alone').innerText.includes('Goniophotometer')", 10),
          p.ev(TEXT("source/sample"))[:80])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # the rays the TM-25 viewer left
    p = browser.Page("wide", "en", viewport=(1500, 1300))
    p.open("/app/?wasm=goniosim", settle=6)
    data = base64.b64encode(open(browser.fixture("two_colours.TM25RAY"), "rb").read()).decode()
    stashed = p.ev(f"""(async () => {{ const bytes = Uint8Array.from(atob({json.dumps(data)}), c => c.charCodeAt(0));
        await window.tm25StashFile(bytes, 'gonio'); localStorage.setItem('tm25_exports', JSON.stringify({{name: 'viewer_rays'}})); return bytes.length; }})()""")
    p.send("Page.navigate", {"url": browser.SITE + "/app/?wasm=goniosim&source=tm25"})
    p.pump(6)
    N, TEXT, FACT, click, choose, chip, slide, typed = tools(p, ALONE)
    check("the TM-25 viewer's rays are the source", stashed == 100288 and wait(p, f"{TEXT('source/name')} === 'viewer_rays.TM25RAY' && {FACT('source/rays', 'total')} === '2000'", 30),
          f"{stashed} {p.ev(TEXT('source/name'))}")
    check("samples are offered beside them", p.ev(f"!!{N('source/sample')}"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    the_tab()
    the_gpu()
    by_itself()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the goniophotometer as a shared screen")
