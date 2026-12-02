"""The Light scene's control panel as a shared screen (eulumdat_app::screens::
light_scene) drawn by the web's screen renderer.

Drives the panel through its data attributes (data-node, data-kind,
data-part) the way a user does, and looks at what the tab does with it.

    python3 crates/eulumdat-wasm/checks/light_panel.py [--shots]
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


def wait(p, js, secs=15):
    for _ in range(int(secs * 4)):
        p.pump(0.25)
        if p.ev(js):
            return True
    return False


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"panel_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


N = lambda node: f"document.querySelector('[data-screen=\"light-scene-panel\"] [data-node=\"{node}\"]')"
HAS = lambda node: f"!!{N(node)}"


def click(p, node, key=None):
    sel = f"[data-key=\"{key}\"]" if key is not None else "[data-part]"
    return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")


def slide(p, node, value, final=True):
    """Move a slider like a drag does: input events, then change."""
    kinds = "['input', 'change']" if final else "['input']"
    return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input[type=range]'); if (!e) return null;
        e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}}));
        e.value = '{value}';
        for (const k of {kinds}) e.dispatchEvent(new Event(k, {{bubbles: true}}));
        return e.value; }})()""")


def text_of(p, node):
    return p.ev(f"({N(node)} || {{innerText: ''}}).innerText") or ""


p = browser.Page("wide", "en")
p.open("/app/#tab=light-scene&scene=office&quality=quick", settle=6)
print("panel")
check("the panel is the shared screen", wait(p, HAS("root"), 30), p.ev("location.hash"))
check("the luminaire is named in the summary", wait(p, f"{N('summary')}.innerText.includes('lm')", 30), text_of(p, "summary"))
shot(p, "office")
errors0 = p.page_errors()
check("no errors while loading", not errors0, str(errors0[:2]))
kinds = p.ev("JSON.stringify([...new Set([...document.querySelectorAll('[data-screen=\"light-scene-panel\"] [data-kind]')].map(e => e.dataset.kind))].sort())")
print("  kinds:", kinds)
count = p.ev("document.querySelectorAll('[data-screen=\"light-scene-panel\"] [data-node]').length")
print("  nodes:", count)

print("sliders")
p.ev(f"window.__h = {N('placement/height')}.querySelector('input[type=range]')")
same = True
for i in range(60):
    v = 1.8 + i * 0.01
    slide(p, "placement/height", f"{v:.2f}", final=(i == 59))
    p.pump(0.02)
    same = same and p.ev(f"window.__h === {N('placement/height')}.querySelector('input[type=range]') && window.__h.isConnected")
check("a slider keeps its element over a 60-step drag", same)
# 2.39 asked for: the range input snaps to its step of 0.05
check("the value reads as set", "2.40 m" in text_of(p, "placement/height"), text_of(p, "placement/height"))
check("the address bar's tab stays", "light-scene" in (p.ev("location.hash") or ""))
# the ceiling pulls the luminaire down with it
slide(p, "placement/ceiling", "2.45")
p.pump(0.4)
check("the ceiling holds the luminaire under it", "2.33 m" in text_of(p, "placement/height"), text_of(p, "placement/height"))
check("the height slider follows the node after the drag (to a step)", abs(float(p.ev("window.__h.value")) - 2.33) <= 0.05, str(p.ev("window.__h.value")))

print("scene and view")
check("a scene chip", click(p, "scene/kind", "street"))
check("street: mounting height from 4 m", wait(p, f"{N('placement/height')}.querySelector('input').min === '4'", 8), p.ev(f"{N('placement/height')}.querySelector('input').min"))
check("the street chip is on", p.ev(f"{N('scene/kind')}.querySelector('[data-key=street]').classList.contains('on')"))
check("no spacing with one luminaire", not p.ev(HAS("placement/spacing")))
click(p, "placement/count", "3")
check("spacing with three", wait(p, HAS("placement/spacing"), 5))
click(p, "view/mode", "isolux")
check("the legend is drawn", wait(p, f"!!{N('view/legend')} && !!{N('view/legend')}.querySelector('svg linearGradient')", 8))
shot(p, "street_isolux")
click(p, "view/mode", "points")
check("the grid table appears", wait(p, HAS("view/grids"), 5))
check("measured grids arrive", wait(p, f"{N('view/grids')}.querySelectorAll('tbody tr[data-key]').length >= 2", 90), text_of(p, "view/grids")[:120])
print("  grids:", text_of(p, "view/grids").replace("\n", " | ")[:200])
shot(p, "street_points")

print("toggles, sensors, moon")
p.ev(f"window.__fig = {N('placement/figure')}.querySelector('input')")
before = p.ev("window.__fig.checked")
click(p, "placement/figure")
p.pump(0.4)
check("a checkbox toggles and stays the same element", p.ev("window.__fig.checked") == (not before) and p.ev(f"window.__fig === {N('placement/figure')}.querySelector('input')"))
click(p, "sensors/count", "2")
check("sensor controls appear", wait(p, HAS("sensors/motion"), 5))
check("demo sensors are offered or a file is chosen", p.ev(HAS("sensors/demo")) or p.ev(HAS("sensors/file")))
if p.ev(HAS("sensors/demo")):
    click(p, "sensors/demo")
    check("the demo sensors arrive in the menu", wait(p, HAS("sensors/file"), 8))
    check("the menu shows the first sensor", (p.ev(f"{N('sensors/file')}.querySelector('select').value") or "") != "")
click(p, "sensors/count", "0")
# the moon section starts folded: its body is hidden until the head is pressed
check("the moon section starts folded", p.ev(f"{N('moon')}.querySelector('.ui-section-body').hidden"))
p.ev(f"{N('moon')}.querySelector('[data-part=fold]').click()")
p.pump(0.3)
check("it unfolds", not p.ev(f"{N('moon')}.querySelector('.ui-section-body').hidden"))
click(p, "moon/on")
check("the night's controls appear", wait(p, HAS("moon/time"), 5))
check("the date is today's", p.ev(f"{N('moon/date')}.querySelector('input').value") == p.ev("new Date().toLocaleDateString('sv')"),
      str(p.ev(f"{N('moon/date')}.querySelector('input').value")))
check("the readout names the sky", wait(p, f"!!{N('moon/readout')} && {N('moon/readout')}.innerText.length > 8", 20), text_of(p, "moon/readout"))
print("  sky:", text_of(p, "moon/readout")[:120])
check("the globe can be opened", click(p, "moon/pick") and wait(p, "!!document.querySelector('.modal-overlay iframe, iframe[src*=globe]')", 8))
shot(p, "moon")
p.ev("(document.querySelector('.modal-overlay .modal-close, .modal-overlay button') || {click(){}}).click()")
p.pump(0.5)

print("the scene's name")
p.ev(f"""(() => {{ const e = {N('scene/name')}.querySelector('input'); e.focus(); e.value = 'Car park east';
    e.dispatchEvent(new Event('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); }})()""")
p.pump(0.5)
click(p, "scene/save")
check("saved: the save button goes", wait(p, f"!{N('scene/save')}", 8))
check("the project is named", "Untitled" in text_of(p, "scene/saved") or len(text_of(p, "scene/saved")) > 10, text_of(p, "scene/saved"))
check("the name stays in its field", p.ev(f"{N('scene/name')}.querySelector('input').value") == "Car park east")

errors = p.page_errors()
check("no errors from the panel", not errors, str(errors[:3]))
p.close()

print("German")
p = browser.Page("wide", "de")
p.open("/app/#tab=light-scene&scene=parking&quality=quick", settle=6)
check("the panel in German", wait(p, f"{HAS('root')} && /Qualität|Szene/.test({N('root')}.innerText)", 30), text_of(p, "root")[:100])
shot(p, "de")
check("no errors", not p.page_errors())
p.close()

print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
