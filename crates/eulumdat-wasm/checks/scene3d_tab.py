"""The editor's 3D Scene tab: eulumdat-bevy's viewer as a lazily loaded bundle and beside it
the shared panel `scene3d-panel` (eulumdat_app, the same the native apps show beside their
viewer). The panel's settings reach the bundle through the browser's storage; the scene in a
link; the bundle loaded and drawing.

    python3 crates/eulumdat-wasm/checks/scene3d_tab.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []
ROOT = '.scene3d-panel [data-screen="scene3d-panel"]'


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


def stored(p):
    return json.loads(p.ev("localStorage.getItem('eulumdat_viewer_settings') || '{}'") or "{}")


def chip(p, node, key):
    return p.ev(f"(() => {{ const e = {N(node)} && {N(node)}.querySelector('[data-part=option][data-key=\"{key}\"]'); if (!e) return false; e.click(); return true; }})()")


def slide(p, node, value):
    return p.ev(f"""(() => {{ const s = {N(node)} && {N(node)}.querySelector('input[type=range]'); if (!s) return false;
        s.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}})); s.value = {json.dumps(str(value))};
        s.dispatchEvent(new Event('input', {{bubbles: true}})); s.dispatchEvent(new Event('change', {{bubbles: true}}));
        s.dispatchEvent(new PointerEvent('pointerup', {{bubbles: true}})); return true; }})()""")


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"scene3d_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def the_tab():
    p = browser.Page("wide", "en", viewport=(1500, 1000))
    p.open("/app/#tab=scene-3d&sample=road-luminaire", settle=8)
    check("the tab hosts the shared panel", wait(p, f"!!document.querySelector('{ROOT}')", 10))
    check("its settings are in the browser's storage for the bundle", stored(p).get("scene_type") == 0, str(stored(p)))
    check("the road scene is chosen", chip(p, "scene", "1"))
    check("  the road's controls are shown", wait(p, f"!!{N('road/lanes')} && !!{N('luminaire/tilt')}", 5))
    check("  the bundle's settings follow", wait(p, "JSON.parse(localStorage.getItem('eulumdat_viewer_settings') || '{}').scene_type === 1", 5), str(stored(p)))
    check("the mounting height is moved", slide(p, "luminaire/mounting", 10))
    check("  the bundle's settings follow", wait(p, "JSON.parse(localStorage.getItem('eulumdat_viewer_settings') || '{}').mounting_height === 10", 5), str(stored(p)))
    check("the road starts at its shortest (30 m, not the room's 5 m)", stored(p).get("room_length") == 30, str(stored(p)))
    check("  the road's summary says it", wait(p, f"({N('road_summary')} || {{innerText: ''}}).innerText.includes('35.0')", 5),
          p.ev(f"({N('road_summary')} || {{innerText: ''}}).innerText"))
    # the bundle: loaded on a click and drawing (WebGPU)
    check("the viewer is loaded", p.ev("(() => { const o = document.querySelector('.scene3d-overlay.clickable'); if (!o) return false; o.click(); return true; })()"))
    check("  and draws", wait(p, "!!document.querySelector('.scene3d-keys')", 90), p.ev("document.querySelector('.scene3d-stage').innerText"))
    p.pump(4)
    shot(p, "road")
    p.ev("document.querySelector('.scene3d-fold').click()")
    folded = wait(p, "document.querySelector('.scene3d-panel').classList.contains('folded')", 3)
    p.ev("document.querySelector('.scene3d-fold').click()")
    back = wait(p, "!document.querySelector('.scene3d-panel').classList.contains('folded')", 3)
    check("the panel folds away and back", folded and back)
    errors = [e for e in p.page_errors() if "WebGL" not in e]
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    the_tab()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the 3D Scene tab with the shared panel")
