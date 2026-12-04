"""The editor's chart dialog is the shared screen `chart-digitizer` of eulumdat_app in an overlay
(shell/chart.rs): a pasted screenshot opens it, a box and a tap on the curve, the ticks, the
trace, the spectrum attached to the editor's luminaire; the Spectral tab's chart button opens it
too; a project's document is digitized from the project editor, kept in the project with its
record, and done again (the box and the curve come back by themselves).

    python3 crates/eulumdat-wasm/checks/chart_dialog.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []
# a grow lamp's spectrum with drawn axes, 1372 x 742 pixels, ticks 200 … 800 nm (the
# digitizer's own test picture); its dark fill at (980, 400)
CHART = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..",
                                     "eulumdat-digitize", "tests", "fixtures", "grow_lamp_chart_half.png"))
W, H = 1372, 742
DIALOG = ".chart-dialog [data-screen=\"chart-digitizer\"]"
LIST = ".projects-overview [data-screen=\"projects\"]"
EDITOR = ".projects-overview [data-screen=\"project-editor\"]"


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
    return f"document.querySelector('{DIALOG} [data-node=\"{node}\"]')"


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0):
    pressed = kind in ("mousePressed", "mouseReleased")
    p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if pressed else "none",
                                        "clickCount": 1 if pressed else 0})


def at(p, x, y):
    """The page point of picture pixel (x, y) on the chart's stage."""
    r = rect(p, f"{N('chart')}.querySelector('[data-part=graphic]')")
    return r[0] + x / W * r[2], r[1] + y / H * r[3]


def drag(p, a, b, steps=8):
    mouse(p, "mouseMoved", *a)
    mouse(p, "mousePressed", *a, 1)
    for i in range(1, steps + 1):
        mouse(p, "mouseMoved", a[0] + (b[0] - a[0]) * i / steps, a[1] + (b[1] - a[1]) * i / steps, 1)
        p.pump(0.03)
    mouse(p, "mouseReleased", *b, 0)
    p.pump(0.3)


def tap(p, pt):
    mouse(p, "mouseMoved", *pt)
    mouse(p, "mousePressed", *pt, 1)
    mouse(p, "mouseReleased", *pt, 0)
    p.pump(0.3)


def typed(p, node, value):
    return p.ev(f"""(() => {{ const n = {N(node)}; const i = n && n.querySelector('input'); if (!i) return false; i.focus(); i.value = {json.dumps(str(value))};
        i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); return true; }})()""")


def press(p, node):
    return p.ev(f"(() => {{ const n = {N(node)}; const b = n && (n.matches('button') ? n : n.querySelector('button')); if (!b) return false; b.click(); return true; }})()")


def paste(p, path, name="image.png"):
    data = base64.b64encode(open(path, "rb").read()).decode()
    p.ev(f"""(async () => {{ const b = await (await fetch('data:image/png;base64,{data}')).blob();
      const f = new File([b], {json.dumps(name)}, {{type: 'image/png'}}); const dt = new DataTransfer(); dt.items.add(f);
      document.activeElement && document.activeElement.blur && document.activeElement.blur();
      document.dispatchEvent(new ClipboardEvent('paste', {{clipboardData: dt, bubbles: true}})); }})()""")


def trace_orange(p):
    """A box round the chart, a tap on its fill, the ticks, the trace."""
    p.ev(f"{N('chart')}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    drag(p, at(p, 30, 30), at(p, 1340, 715))
    tap(p, at(p, 980, 400))
    typed(p, "first_nm", 200)
    typed(p, "last_nm", 800)
    press(p, "trace")
    return wait(p, f"!!{N('result/preview')}", 15)


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"chart_dialog_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def pasted():
    print("== a pasted screenshot, in the editor")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/#tab=spectral&sample=fluorescent-luminaire&spectralview=spd", settle=12)
    # the Spectral tab's own chart button
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"],
                                       "selector": "[data-screen=\"spectral\"] [data-node=\"chart\"] input[type=file]"})
    if node.get("nodeId"):
        p.send("DOM.setFileInputFiles", {"files": [CHART], "nodeId": node["nodeId"]})
    check("the Spectral tab's chart button opens it with the file", wait(p, f"!!{N('chart')} && ({N('file')} || {{innerText: ''}}).innerText.includes('grow_lamp')", 15))
    p.ev("document.querySelector('.chart-dialog-close').click()")
    check("closed again", wait(p, "!document.querySelector('.chart-dialog')", 5))
    paste(p, CHART)
    check("a pasted screenshot opens the shared digitizer in the dialog", wait(p, f"!!{N('chart')}", 20))
    check("the file is the pasted one", "pasted-chart-" in (p.ev(f"({N('file')} || {{innerText: ''}}).innerText") or ""))
    check("the old dialog is gone", p.ev("!document.querySelector('.chart-import-modal, .digitize-modal')"))
    check("traced from a box, a tap and the ticks", trace_orange(p))
    shot(p, "traced")
    press(p, "result/attach")
    check("attached to the editor's luminaire: said so", wait(p, f"!!{N('result/note')}", 8),
          p.ev(f"({N('result')} || {{innerText: ''}}).innerText")[:200])
    p.ev("document.querySelector('.chart-dialog-close').click()")
    check("closed", wait(p, "!document.querySelector('.chart-dialog')", 5))
    check("the Spectral view shows a measured spectrum now",
          wait(p, "(document.querySelector('[data-screen=\"spectral\"] [data-node=\"origin\"]') || {dataset: {}}).dataset.origin === 'measured'", 10),
          str(p.ev("(document.querySelector('[data-screen=\"spectral\"] [data-node=\"origin\"]') || {dataset: {}}).dataset.origin")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def from_the_project():
    print("== a project's document, digitized from the project editor and again")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/#tab=spectral&sample=fluorescent-luminaire&spectralview=spd", settle=12)
    # a user project (the Demo keeps nothing)
    p.ev("""(() => { const b = document.querySelector('[data-screen="overview"] [data-node="luminaires/all_projects"] button');
        if (b) { b.click(); return; }
        const i = document.querySelector('[data-screen="app-bar"] [data-node="project"] [data-part=menu-item][data-key="all"]'); if (i) i.click(); })()""")
    p.pump(1.0)
    p.ev(f"document.querySelector('{LIST} [data-node=\"new\"] button, {LIST} button[data-node=\"new\"]').click()")
    check("a project of the user's", wait(p, f"!!document.querySelector('{LIST} [data-node=\"current/edit\"]')", 8))
    p.ev("(() => { const o = document.querySelector('.projects-overview'); o && o.click(); })()")
    p.pump(1.0)
    paste(p, CHART, "sheet.png")
    check("the dialog", wait(p, f"!!{N('chart')}", 20))
    p.ev("document.querySelector('.chart-dialog-close').click()")
    p.pump(1)
    # the project editor lists the chart as a document of the project
    p.ev("""(() => { const b = document.querySelector('[data-screen="overview"] [data-node="luminaires/all_projects"] button');
        if (b) { b.click(); return; }
        const i = document.querySelector('[data-screen="app-bar"] [data-node="project"] [data-part=menu-item][data-key="all"]'); if (i) i.click(); })()""")
    p.pump(1.0)
    p.ev(f"document.querySelector('{LIST} [data-node=\"current/edit\"] button, {LIST} button[data-node=\"current/edit\"]').click()")
    ok = wait(p, f"!!document.querySelector('{EDITOR} [data-node$=\"/spectrum\"]')", 10)
    check("the pasted chart is kept as a document of the project", ok)
    p.ev(f"document.querySelector('{EDITOR} [data-node$=\"/spectrum\"] button, {EDITOR} button[data-node$=\"/spectrum\"]').click()")
    check("digitize a spectrum: the dialog on the project's document, with the way back", wait(p, f"!!{N('chart')} && !!{N('back')}", 20))
    check("traced", trace_orange(p))
    press(p, "result/keep")
    check("kept in the project as a spectrum", wait(p, f"!!{N('result/note')}", 8))
    press(p, "back")
    check("back in the project editor", wait(p, f"!document.querySelector('.chart-dialog') && !!document.querySelector('{EDITOR}')", 10))
    again = wait(p, f"!!document.querySelector('{EDITOR} [data-node$=\"/again\"]')", 8)
    check("the kept spectrum can be digitized again", again)
    if again:
        p.ev(f"document.querySelector('{EDITOR} [data-node$=\"/again\"] button, {EDITOR} button[data-node$=\"/again\"]').click()")
        check("done again: the box and the curve come back, traced by themselves", wait(p, f"!!{N('result/preview')}", 20))
        shot(p, "again")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    pasted()
    from_the_project()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the chart dialog is the shared digitizer")
