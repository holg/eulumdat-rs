"""The picture screen (`picture-colours`, eulumdat_app): a file picked in the browser is read
by the shell and given to the screen, decoded and searched beside the UI; a box dragged on
the picture with the mouse, a colour chosen. In process and through JSON.

    python3 crates/eulumdat-wasm/checks/picture.py [--shots]
"""
import base64, json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []
# a chart of 300 x 200 pixels (white, an orange and a blue curve) and the wavelength labels
# of the grow lamp chart (crates/eulumdat-digitize/tests/fixtures), a strip quick to read
CHART = browser.fixture("chart.png")
LABELS = browser.fixture("labels_strip.png")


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


N = lambda node: f"document.querySelector('[data-screen=\"picture-colours\"] [data-node=\"{node}\"]')"


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0):
    p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "buttons": buttons,
                                        "button": "left" if kind != "mouseMoved" else "none", "clickCount": 0 if kind == "mouseMoved" else 1})


def run(mode):
    print(f"== {mode}")
    p = browser.Page("wide", "en")
    p.open("/app/?screen=picture-colours" + ("&wire=1" if mode == "wire" else ""), settle=4)
    check("the screen", wait(p, f"!!{N('open')}", 30))
    check("nothing is shown before a file", p.ev(f"!{N('picture')} && !!{N('hint')}"))
    # a file through the page's own file input
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    inp = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": '[data-screen="picture-colours"] [data-node="open"] input[type=file]'})
    p.send("DOM.setFileInputFiles", {"files": [CHART], "nodeId": inp["nodeId"]})
    check("the picked file is read, decoded and shown", wait(p, f"!!{N('picture')} && !!{N('picture')}.querySelector('.ui-graphic-base img')", 10))
    check("with its name and size", "chart.png · 300 × 200" in (p.ev(f"({N('name')} || {{innerText: ''}}).innerText") or ""), p.ev(f"({N('name')} || {{innerText: ''}}).innerText"))
    check("no work is left showing", wait(p, f"!{N('working')}", 5))
    p.ev(f"{N('picture')}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    stage = f"{N('picture')}.querySelector('[data-part=graphic]')"
    box = rect(p, stage)
    per_px = box[2] / 300.0
    at = lambda x, y: (box[0] + x * per_px, box[1] + y * per_px)
    # a box round the plot, dragged with the mouse
    (x0, y0), (x1, y1) = at(10, 10), at(290, 190)
    mouse(p, "mouseMoved", x0, y0)
    mouse(p, "mousePressed", x0, y0, 1)
    for i in range(1, 9):
        mouse(p, "mouseMoved", x0 + (x1 - x0) * i / 8, y0 + (y1 - y0) * i / 8, 1)
        p.pump(0.03)
    check("the box is drawn while it is dragged", p.ev(f"{N('picture')}.querySelectorAll('.ui-graphic-over polygon').length") == 1)
    mouse(p, "mouseReleased", x1, y1, 0)
    check("its curve colours are found", wait(p, f"!!{N('colour')} && {N('colour')}.querySelectorAll('[data-part=option]').length === 2", 8),
          p.ev(f"({N('colour')} || {{innerText: 'none'}}).innerText"))
    check("the strongest is traced and drawn over the picture", wait(p, f"Number({N('picture')}.dataset.curve) > 200 && !!{N('picture')}.querySelector('.ui-graphic-over polyline')", 8),
          p.ev(f"{N('picture')}.dataset.curve"))
    first = p.ev(f"{N('picture')}.querySelector('.ui-graphic-over polyline').getAttribute('points').slice(0, 80)")
    p.ev(f"{N('colour')}.querySelectorAll('[data-part=option]')[1].click()")
    check("another colour, another curve", wait(p, f"{N('picture')}.querySelector('.ui-graphic-over polyline').getAttribute('points').slice(0, 80) !== {json.dumps(first)}", 8))
    swatch = p.ev(f"getComputedStyle({N('colour')}.querySelectorAll('[data-part=option]')[0]).color")
    check("the chips carry their colours", swatch not in ("", None), str(swatch))
    if SHOTS and mode != "wire":
        data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
        open(browser.out("picture_screen.png"), "wb").write(base64.b64decode(data))
        print("  shot", browser.out("picture_screen.png"))
    # the picture's text: the recognition's files are fetched by the shell (they lie beside the
    # app), the reading is work beside the UI
    if mode != "wire" and os.path.exists(os.path.join(browser.ROOT, "crates/eulumdat-wasm/dist/app/ocr/det.onnx")):
        doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
        inp = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": '[data-screen="picture-colours"] [data-node="open"] input[type=file]'})
        p.send("DOM.setFileInputFiles", {"files": [LABELS], "nodeId": inp["nodeId"]})
        check("a picture with text is shown", wait(p, f"!!{N('name')} && {N('name')}.innerText.includes('labels_strip.png')", 10))
        p.ev(f"{N('read')}.querySelector('[data-part=button]').click()")
        p.pump(0.1)
        check("it says that it loads the recognition, and can be stopped",
              p.ev(f"!!{N('reading')} && !!{N('reading')}.querySelector('[data-part=button]')") or p.ev(f"!!{N('lines')}"))
        t0 = time.time()
        check("the text is read", wait(p, f"!!{N('lines')}", 240), p.ev(f"({N('text_error')} || {{innerText: 'no error said'}}).innerText"))
        took = time.time() - t0
        text = p.ev(f"({N('lines')} || {{innerText: ''}}).innerText") or ""
        check("the axis labels are in it", all(label in text for label in ("200", "400", "800")), text.replace("\n", " "))
        done = p.ev(f"({N('read_done')} || {{innerText: ''}}).innerText") or ""
        check("with how long it took (the browser's clock)", any(ch.isdigit() for ch in done) and " 0.0 s" not in done and " 0,0 s" not in done, done)
        boxes = p.ev(f"{N('picture')}.querySelectorAll('.ui-graphic-over polygon').length")
        check("each line's box is drawn on the picture", boxes == len([l for l in text.splitlines() if l.strip()]), f"{boxes} boxes, text {text!r}")
        check("nothing is left working", p.ev(f"!{N('reading')}"))
        print(f"  ({done}; waited {took:.1f} s)")
        if SHOTS:
            data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
            open(browser.out("picture_text.png"), "wb").write(base64.b64decode(data))
            print("  shot", browser.out("picture_text.png"))
    # what is no picture says so
    bad = browser.out("not_a_picture.png")
    open(bad, "wb").write(b"not a picture")
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    inp = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": '[data-screen="picture-colours"] [data-node="open"] input[type=file]'})
    p.send("DOM.setFileInputFiles", {"files": [bad], "nodeId": inp["nodeId"]})
    check("a file that is no picture: an error, no picture", wait(p, f"!!{N('error')} && !{N('picture')}", 8))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


for mode in ["in process", "wire"]:
    run(mode)
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
