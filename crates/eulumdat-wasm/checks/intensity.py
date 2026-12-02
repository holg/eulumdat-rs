"""The editor's intensity table is the shared screen `intensity-table` (eulumdat_app),
hosted in the Data tab: every value a cell, typed with real keys; the editor's luminaire
follows. And the screen by itself with the largest sample.

    python3 crates/eulumdat-wasm/checks/intensity.py [--shots]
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


T = "document.querySelector('[data-screen=\"intensity-table\"] [data-node=\"values\"]')"
CELL = lambda g, c: f"{T}.querySelector('tr[data-key=g{g}] input[data-key=c{c}]')"


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def click_at(p, js):
    r = rect(p, js)
    x, y = r[0] + r[2] / 2, r[1] + r[3] / 2
    for kind, buttons in (("mousePressed", 1), ("mouseReleased", 0)):
        p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "buttons": buttons, "clickCount": 1})


def key(p, name, vk):
    for kind in ("keyDown", "keyUp"):
        p.send("Input.dispatchKeyEvent", {"type": kind, "key": name, "code": name, "windowsVirtualKeyCode": vk})


def metric(p, name):
    return next(m["value"] for m in p.send("Performance.getMetrics")["metrics"] if m["name"] == name)


def shot(p, name, sel):
    if not SHOTS:
        return
    box = p.ev("""(() => { const e = document.querySelector(%s); if (!e) return null; const r = e.getBoundingClientRect();
        return {x: r.left + scrollX, y: r.top + scrollY, w: r.width, h: r.height}; })()""" % json.dumps(sel))
    if not box:
        return
    clip = {"x": box["x"] - 6, "y": box["y"] - 6, "width": box["w"] + 12, "height": min(box["h"], 900) + 12, "scale": 1}
    data = p.send("Page.captureScreenshot", {"format": "png", "clip": clip, "captureBeyondViewport": True})["data"]
    out = browser.out(f"intensity_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def hosted():
    print("== in the editor")
    p = browser.Page("wide", "en")
    p.open("/app/#tab=intensity&sample=road-luminaire", settle=8)
    check("the table is the shared screen", wait(p, f"!!{T} && !!{CELL(0, 0)}", 30))
    planes, angles = int(p.ev(f"{T}.dataset.planes") or 0), int(p.ev(f"{T}.dataset.angles") or 0)
    check("a row per γ angle, a column per stored plane", angles > 20 and planes > 3 and p.ev(f"{T}.querySelectorAll('tbody tr').length") == angles
          and p.ev(f"{T}.querySelectorAll('input.ui-cell').length") == angles * planes, f"{planes} x {angles}")
    check("the planes are named as the file stores them (C90 first for this symmetry)", p.ev(f"{T}.querySelectorAll('thead th')[1].innerText.trim()") == "90", p.ev(f"{T}.querySelectorAll('thead th')[1].innerText"))
    p.ev(f"{T}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    before = p.ev(f"{CELL(3, 1)}.value")
    p.ev(f"window.__cell = {CELL(3, 1)}")
    click_at(p, CELL(3, 1))
    p.send("Input.insertText", {"text": "123,5"})
    key(p, "Enter", 13)
    check("a typed value is taken and written the screen's way", wait(p, f"{CELL(3, 1)}.value === '123.5'", 3), p.ev(f"{CELL(3, 1)}.value"))
    check("the cell is the same element, the next one is being edited", p.ev(f"window.__cell === {CELL(3, 1)} && document.activeElement === {CELL(4, 1)}"))
    # the editor's luminaire has it: its LDT text (kept for the 3D viewer) carries the number
    check("the editor's luminaire follows", wait(p, "(localStorage.getItem('eulumdat_current_ldt') || '').split(/\\r?\\n/).some(l => l.trim() === '123.5')", 5), before)
    # walk on with the keyboard: three more values in a column
    for v in ("11", "22", "33"):
        p.send("Input.insertText", {"text": v})
        key(p, "Enter", 13)
    check("Enter walks down the column", wait(p, f"{CELL(4, 1)}.value === '11' && {CELL(5, 1)}.value === '22' && {CELL(6, 1)}.value === '33'", 3)
          and p.ev(f"document.activeElement === {CELL(7, 1)}"))
    # another luminaire: another table (the elements are made anew, nothing of the old one stays)
    shot(p, "editor", ".intensity-tab")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    for q in ["", "&wire=1"]:
        p = browser.Page("wide", "en")
        p.send("Performance.enable")
        p.open(f"/app/?screen=intensity-table{q}#sample=full", settle=4)
        check("a table as large as they come", wait(p, f"!!{T} && !!{CELL(0, 0)}", 30))
        cells = p.ev(f"{T}.querySelectorAll('input.ui-cell').length")
        check("all its 73 x 24 cells are there", cells == 1752, str(cells))
        p.ev(f"{T}.scrollIntoView({{block: 'start'}})")
        p.pump(0.3)
        click_at(p, CELL(2, 2))
        s0 = metric(p, "ScriptDuration")
        n = 20
        for i in range(n):
            p.send("Input.insertText", {"text": str(200 + i)})
            key(p, "Enter", 13)
        check("twenty values down a column", wait(p, f"{CELL(21, 2)}.value === '219'", 4), p.ev(f"{CELL(21, 2)}.value"))
        per = (metric(p, "ScriptDuration") - s0) * 1000 / n
        print(f"  {cells} cells: {per:.1f} ms of script per edited value" + (" (through JSON)" if q else ""))
        check("an edit stays quick in a large table", per < 40, f"{per:.1f} ms")
        if not q:
            shot(p, "alone", "[data-screen=\"intensity-table\"]")
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()


hosted()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
