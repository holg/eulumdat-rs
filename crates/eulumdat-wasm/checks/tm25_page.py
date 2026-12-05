"""The TM-25 ray viewer's page (`?wasm=tm25`): the shared panel `tm25-panel`
(eulumdat_app, the same the native apps show beside their view) reads the ray file,
and the rays are drawn under it with WebGPU by the Light scene's engine
(`eulumdat_rt::rays`; no Bevy bundle is loaded). A sample read, a picked file read
by the page in slices, the panel's analysis (quality, far field, cross sections,
spectrum), a drag on the picture, the camera's luminance map, the far field's files
and the PDF report, the channel mixer (two files mixed and opened), the kept rays
handed to the goniometer, the far field as the editor's luminaire.

    python3 crates/eulumdat-wasm/checks/tm25_page.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []
ROOT = '[data-screen="tm25-panel"]'
RAYS = browser.fixture("two_colours.TM25RAY")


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


def N(node):
    return f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"


def TEXT(node):
    return f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"


def FACT(node, key):
    return f"(({N(node)} || {{dataset: {{}}}}).dataset[{json.dumps(key)}] || '')"


def click(p, node, sel="[data-part]"):
    return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"tm25_{name}.png")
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
                window.__saved.push({name, size: bytes.length, head: Array.from(bytes.slice(0, 5)),
                    text: bytes.length < 400000 ? new TextDecoder().decode(bytes) : ''});
            });
        }; })()""")


def saved(p, name, secs=15):
    wait(p, f"window.__saved.some(s => s.name === {json.dumps(name)})", secs)
    return p.ev(f"window.__saved.find(s => s.name === {json.dumps(name)}) || null")


def pick_files(p, node, paths):
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{ROOT} [data-node=\"{node}\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(x) for x in paths], "nodeId": found["nodeId"]})


def the_page():
    p = browser.Page("wide", "en", viewport=(1500, 1100))
    p.open("/app/?wasm=tm25", settle=6)
    check("the page hosts the shared panel", p.ev(f"!!document.querySelector('.tm25-panel {ROOT}')"))
    check("no file yet: it says what to open", p.ev(f"!!{N('none')}"))
    check("the page's own hand-built panel is gone", not p.ev("[...document.querySelectorAll('div')].some(d => d.innerText === 'Ray File Viewer')"))
    catch_downloads(p)

    # the sample: the panel reads it, the rays are drawn
    check("the sample is opened", click(p, "sample"))
    loaded = wait(p, f"{FACT('info', 'rays')} === '2000'", 60)
    check("the panel read it (2000 rays)", loaded, p.ev(TEXT("file")))
    pictures = "Number(document.querySelector('.tm25-canvas').dataset.pictures || 0)"
    check("the rays are drawn with WebGPU", wait(p, f"{pictures} > 0", 20), p.ev("document.body.innerText.slice(0, 200)"))
    # (the small loader scripts are always in the page; the bundle is a .wasm of its own)
    check("  no Bevy bundle was loaded", not p.ev("performance.getEntriesByType('resource').some(e => /\\.wasm/.test(e.name) && !/eulumdat-wasm-/.test(e.name))"),
          str(p.ev("performance.getEntriesByType('resource').map(e => e.name.split('/').pop()).filter(n => n.includes('.wasm'))")))
    # a drag on the picture turns the camera: drawn again
    before = p.ev(pictures)
    box = p.ev("(() => { const r = document.querySelector('.tm25-canvas').getBoundingClientRect(); return [r.left + r.width * 0.7, r.top + r.height * 0.5]; })()")
    p.send("Input.dispatchMouseEvent", {"type": "mousePressed", "x": box[0], "y": box[1], "button": "left", "clickCount": 1})
    for i in range(1, 8):
        p.send("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": box[0] + i * 12, "y": box[1] + i * 3, "button": "left", "buttons": 1})
        p.pump(0.05)
    p.send("Input.dispatchMouseEvent", {"type": "mouseReleased", "x": box[0] + 84, "y": box[1] + 21, "button": "left", "clickCount": 1})
    check("  a drag on the picture draws it again", wait(p, f"{pictures} > {before}", 5), f"{before} → {p.ev(pictures)}")
    check("the analysis: the quality check's verdict", wait(p, f"{TEXT('analysis/verdict')}.length > 3", 10), p.ev(TEXT("analysis")))
    for node in ["analysis/far_field", "analysis/cuts", "analysis/spectrum_chart"]:
        check(f"the chart {node} is drawn", p.ev(f"!!({N(node)} && {N(node)}.querySelector('svg polyline'))"))
    check("the cross sections have a legend for x and y", p.ev(f"(() => {{ const t = ({N('analysis/cuts')} || {{}}).innerHTML || ''; return t.includes('C 0 / 180') && t.includes('C 90 / 270'); }})()"))
    shot(p, "sample")

    # the far field's files and the report
    check("files: the far field as EULUMDAT", click(p, "files/save_ldt"))
    ldt = saved(p, "two_colours.ldt")
    check("  saved two_colours.ldt", bool(ldt) and ldt["size"] > 500, str(ldt)[:120])
    check("the PDF report is asked for", click(p, "files/report"))
    pdf = saved(p, "two_colours_report.pdf", 90)
    check("  the browser's Typst made the PDF", bool(pdf) and pdf["head"][:4] == [37, 80, 68, 70], str(pdf)[:120])
    check("  the button is free again", wait(p, f"!{N('files/report')}.querySelector('[data-part]').disabled", 10))

    # the camera's view: the luminance map from the picture's camera
    check("the camera view is switched on", click(p, "camera/on", "input"))
    check("the luminance map is shown", wait(p, f"!!({N('camera/luminance')} && {N('camera/luminance')}.querySelector('img'))", 20))
    check("and how many rays head for the camera", wait(p, f"{TEXT('camera/camera_line')}.includes('of 2000')", 10), p.ev(TEXT("camera/camera_line")))
    shot(p, "camera")

    # a picked file: read by the page in slices
    pick_files(p, "open", [RAYS])
    check("a picked file is read (in slices by the page)", wait(p, f"{TEXT('file')}.includes('two_colours') && {FACT('info', 'rays')} === '2000'", 30),
          p.ev(TEXT("file")))

    # the mixer: the sample twice (a radiometric file: split by watts)
    p.ev(f"(() => {{ const f = {N('mixer')}.querySelector('[data-part=fold]'); if (f) f.click(); }})()")
    p.pump(0.5)
    pick_files(p, "mixer/add", [RAYS, RAYS])
    check("two channels read", wait(p, f"{FACT('mixer', 'channels')} === '2'", 30), p.ev(TEXT("mixer")))
    check("their shares: half and half", wait(p, f"({N('mixer/c0/share')} || {{}}).querySelector && {N('mixer/c0/share')}.querySelector('input').value.startsWith('50')", 5),
          p.ev(f"({N('mixer/c0/share')} || {{}}).innerText"))
    check("the mix is opened in the viewer", click(p, "mixer/open"))
    check("  the panel reads the mix (4000 rays)", wait(p, f"{FACT('info', 'rays')} === '4000'", 60), p.ev(TEXT("file")))
    check("  under the mix's name", "two_colours_mix" in (p.ev(TEXT("file")) or ""), p.ev(TEXT("file")))
    shot(p, "mix")

    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))

    # the kept rays to the goniometer
    check("the goniometer is asked for", click(p, "files/goniometer"))
    gonio = '[data-screen="goniometer"]'
    check("  the goniometer's page traces the viewer's rays", wait(p, f"((document.querySelector('{gonio} [data-node=\"source/rays\"]') || {{dataset: {{}}}}).dataset.total || '') === '4000'", 40),
          p.ev("location.href"))
    p.close()

    # the far field as the editor's luminaire
    p = browser.Page("wide", "en", viewport=(1500, 1100))
    p.open("/app/?wasm=tm25", settle=6)
    click(p, "sample")
    wait(p, f"{FACT('info', 'rays')} === '2000'", 60)
    wait(p, f"!!{N('files/use')}", 10)
    check("the far field becomes the editor's luminaire", click(p, "files/use"))
    check("  the editor opens its diagrams", wait(p, "location.hash.includes('tab=diagrams') && !!document.querySelector('[data-screen=\"diagrams\"]')", 30), p.ev("location.href"))
    check("  with the far field's name", wait(p, "document.body.innerText.includes('two_colours')", 10))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    the_page()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the TM-25 viewer's page: the shared panel, the rays drawn with WebGPU")
