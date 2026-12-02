"""The Daylight & Sky tab is the shared screen `daylight-sky` (eulumdat_app): a place (built
in, typed, picked on the globe) and a moment, the sun and the moon there, six pictures, the
nights of a month to click, the sky traced onto open ground; its state in the address bar.

    python3 crates/eulumdat-wasm/checks/daylight.py [--shots]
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


PAGE = ".daylight-page [data-screen=\"daylight-sky\"]"
ALONE = "[data-screen=\"daylight-sky\"]"
PICTURES = ["dome", "scene_picture", "path", "timeline", "moonlight/night", "moonlight/month"]


def tools(root):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    SVG = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('.ui-graphic-base svg') || {{outerHTML: ''}}).outerHTML"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"
    return N, TEXT, SVG, VALUE


def actions(p, N):
    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def slide(node, value):
        return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input[type=range]'); if (!e) return false;
            e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}})); e.value = '{value}';
            e.dispatchEvent(new Event('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); return true; }})()""")

    def type_in(node, text):
        return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('input'); if (!e) return false; e.focus();
            e.value = {json.dumps(text)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
            e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); return true; }})()""")

    return click, choose, slide, type_in


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"daylight_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def tap_night(p, N, night, nights=30):
    """A real click on the month strip at a night's column."""
    r = json.loads(p.ev(f"""(() => {{ const e = {N('moonlight/month')}.querySelector('.ui-graphic-stage'); e.scrollIntoView({{block: 'center'}});
        const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"""))
    x, y = r[0] + r[2] * (night + 0.5) / nights, r[1] + r[3] * 0.5
    for kind in ("mouseMoved", "mousePressed", "mouseReleased"):
        p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "none" if kind == "mouseMoved" else "left",
                                            "buttons": 1 if kind == "mousePressed" else 0, "clickCount": 0 if kind == "mouseMoved" else 1})
    p.pump(0.3)


def the_screen(p, root, label, traced_secs=90):
    """What the screen does wherever it is shown."""
    N, TEXT, SVG, VALUE = tools(root)
    click, choose, slide, type_in = actions(p, N)
    check(f"{label}: a summer noon in Berlin", p.ev(VALUE("place")) == "berlin" and p.ev(VALUE("date")) == "2026-06-21" and p.ev(TEXT("hour")).endswith("13:00"),
          f"{p.ev(VALUE('place'))} | {p.ev(VALUE('date'))} | {p.ev(TEXT('hour'))}")
    check(f"{label}: the sun stands high", "Daylight" in p.ev(TEXT("regime")) and p.ev(TEXT("sun_altitude")).endswith("60.9°"), p.ev(TEXT("regime")) + " | " + p.ev(TEXT("sun_altitude")))
    for id in PICTURES:
        check(f"{label}: the picture {id}", p.ev(SVG(id)).startswith("<svg"))
    check(f"{label}: thirty nights in the strip", p.ev(f"{N('moonlight/month')}.querySelectorAll('[data-night]').length") == 30)

    # the clock: the sun sets, the pictures follow, the strip of nights stays
    dome, month = p.ev(SVG("dome")), p.ev(SVG("moonlight/month"))
    slide("hour", 22)
    check(f"{label}: the clock moves the sun", wait(p, f"{TEXT('hour')}.endsWith('22:00') && {SVG('dome')} !== {json.dumps(dome)}", 6) and "Twilight" in p.ev(TEXT("regime")),
          p.ev(TEXT("regime")))
    check(f"{label}: the nights stay as they are", p.ev(SVG("moonlight/month")) == month)
    slide("hour", 2)
    check(f"{label}: a morning hour belongs to the night before", wait(p, f"{SVG('moonlight/month')} !== {json.dumps(month)} && {SVG('moonlight/month')}.includes('>20.6<')", 6)
          and "Night" in p.ev(TEXT("regime")), p.ev(TEXT("regime")))
    slide("hour", 13)
    wait(p, f"{SVG('moonlight/month')} === {json.dumps(month)}", 6)

    # another place, typed coordinates
    choose("place", "sydney")
    check(f"{label}: another place: its winter sun", wait(p, f"{TEXT('regime')}.includes('-33.8')", 6) and float(p.ev(TEXT("sun_altitude")).split("\n")[-1].rstrip("°")) < 40,
          p.ev(TEXT("regime")) + " | " + p.ev(TEXT("sun_altitude")))
    check(f"{label}: no fields for coordinates of a named place", not p.ev(f"!!{N('lat')}"))
    choose("place", "custom")
    check(f"{label}: typed coordinates start from the place looked at", wait(p, f"!!{N('lat')} && !!{N('lon')} && !!{N('utc')}", 5) and p.ev(VALUE("lat")).startswith("-33.8"), str(p.ev(VALUE("lat"))))
    type_in("lat", "64,15")
    type_in("lon", "-21.94")
    type_in("utc", "0")
    check(f"{label}: a place typed with a comma", wait(p, f"{TEXT('regime')}.includes('64.1500°, -21.9400° · UTC+0.0')", 6), p.ev(TEXT("regime")))
    choose("place", "berlin")
    wait(p, f"!{N('lat')}", 5)

    # a date; a night of the strip
    night = p.ev(SVG("moonlight/night"))
    type_in("date", "2026-01-03")
    check(f"{label}: another date: other nights", wait(p, f"{VALUE('date')} === '2026-01-03' && {SVG('moonlight/night')} !== {json.dumps(night)}", 6))
    check(f"{label}: a full moon that night", "Full moon" in p.ev(TEXT("moonlight/summary")) and float(p.ev(f"{N('moonlight/hours')}.dataset.max")) > 0.15,
          p.ev(TEXT("moonlight/summary")) + " | " + str(p.ev(f"{N('moonlight/hours')}.dataset.max")))
    tap_night(p, N, 5)
    check(f"{label}: a click on the strip shows that night", wait(p, f"{VALUE('date')} === '2026-01-08'", 5), str(p.ev(VALUE("date"))))
    type_in("date", "2026-06-21")
    wait(p, f"{VALUE('date')} === '2026-06-21'", 5)

    # the scene
    road = p.ev(SVG("scene_picture"))
    click("scene", "[data-part=option][data-key=room]")
    check(f"{label}: another scene under the same sky", wait(p, f"{N('scene_picture')}.dataset.scene === 'room' && {SVG('scene_picture')} !== {json.dumps(road)}", 5))
    click("scene", "[data-part=option][data-key=road]")

    # the trace
    check(f"{label}: nothing traced yet", p.ev(f"!!{N('empty')} && !{N('sky_lux')}"))
    p.ev(f"""(() => {{ window.__busy = []; const n = {N('trace')};
        new MutationObserver(() => {{ const b = n.querySelector('button'); if (b && b.disabled) window.__busy.push(b.innerText.trim()); }})
            .observe(n, {{subtree: true, attributes: true, childList: true, characterData: true}}); }})()""")
    click("photons", "[data-part=option][data-key=\"50000\"]")
    click("trace")
    check(f"{label}: the sky is traced onto open ground", wait(p, f"!!{N('sky_lux')} && !{N('empty')}", traced_secs))
    lux = float(p.ev(f"{N('result')} ? {N('result')}.dataset.lux : '0'") or 0)
    check(f"{label}: about a hundred kilolux at a summer noon", 60000 < lux < 140000 and p.ev(f"{N('result')}.dataset.regime") == "day", str(lux))
    check(f"{label}: colour, S/P, melanopic and mesopic beside it", all(p.ev(f"!!{N(n)}") for n in ["cct", "sp", "melanopic", "mesopic"]) and "photons" in p.ev(TEXT("stats")),
          p.ev(TEXT("stats")))
    check(f"{label}: while it traced the button said so and waited", "Tracing…" in (p.ev("window.__busy") or []), str(p.ev("window.__busy")))
    check(f"{label}: and the button is back", wait(p, f"!{N('trace')}.querySelector('button').disabled", 5))


def editor():
    print("== the editor's Daylight & Sky tab")
    p = browser.Page("wide", "en", viewport=(1400, 1200))
    p.open("/app/#tab=daylight", settle=8)
    N, TEXT, SVG, VALUE = tools(PAGE)
    click, choose, slide, type_in = actions(p, N)
    check("the tab is the shared screen", wait(p, f"!!{N('moonlight/month')}", 30))
    check("the older tab's markup is gone", not p.ev("[...document.querySelectorAll('.daylight-page [style*=\"text-transform\"]')].length > 0"))
    shot(p, "noon")
    the_screen(p, PAGE, "editor")
    shot(p, "traced")

    # the address bar says the place and the moment
    slide("hour", 18.5)
    check("the address bar follows", wait(p, "location.hash.includes('skyplace=berlin') && location.hash.includes('skydate=2026-06-21') && location.hash.includes('skytime=18.5') && location.hash.startsWith('#tab=daylight')", 8),
          p.ev("location.hash"))

    # the globe: asked for by the screen, its answer is the place
    check("a button for the globe", p.ev(f"!!{N('globe')}"))
    click("globe")
    check("the globe opens where the place is", wait(p, "!!document.querySelector('.globe-picker iframe') && document.querySelector('.globe-picker iframe').src.includes('at=52.52')", 6),
          str(p.ev("(document.querySelector('.globe-picker iframe') || {src: ''}).src")))
    p.ev("""window.postMessage({type: 'geodb-pick', name: 'Zürich', state: 'Zürich', country: 'Switzerland', emoji: '🇨🇭', lat: 47.3769, lon: 8.5417,
        timezone: 'Europe/Zurich'}, location.origin)""")
    check("a picked place is the one looked at", wait(p, f"!document.querySelector('.globe-picker') && {VALUE('place')} === 'picked' && {TEXT('regime')}.includes('47.3769°, 8.5417° · UTC+1.0')", 8),
          p.ev(VALUE("place")) + " | " + p.ev(TEXT("regime")))
    check("it is named in the list", "Zürich" in p.ev(f"[...{N('place')}.querySelectorAll('option')].find(o => o.value === 'picked').innerText"))
    check("the link carries it", wait(p, "location.hash.includes('skylat=47.3769') && location.hash.includes('skyname=') && !location.hash.includes('skyplace=')", 6), p.ev("location.hash"))
    choose("place", "berlin")
    check("another place: it stays offered", wait(p, f"{VALUE('place')} === 'berlin'", 5) and p.ev(f"[...{N('place')}.querySelectorAll('option')].some(o => o.value === 'picked')"))

    # another tab: the keys leave the address bar; back: the place picked last
    p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'Validation').click()")
    check("another tab: its keys leave the address bar", wait(p, "!!document.querySelector('.validation-page') && !location.hash.includes('sky')", 8), p.ev("location.hash"))
    # the place picked last is kept in this browser: looked at when the app starts again
    p.ev("location.hash = '#tab=daylight'")
    p.send("Page.reload", {})
    p.pump(6)
    check("after a reload the place picked last is looked at", wait(p, f"{VALUE('place')} === 'picked' && {TEXT('regime')}.includes('47.3769')", 30),
          str(p.ev(VALUE("place"))) + " | " + p.ev(TEXT("regime")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # a link's place and moment
    p = browser.Page("wide", "de", viewport=(1400, 1200))
    p.open("/app/#tab=daylight&skyplace=sydney&skydate=2026-01-03&skytime=0.5&skyscene=plaza", settle=8)
    check("a link's place and moment", wait(p, f"{VALUE('place')} === 'sydney' && {VALUE('date')} === '2026-01-03' && {TEXT('hour')}.endsWith('00:30')", 30),
          f"{p.ev(VALUE('place'))} | {p.ev(VALUE('date'))} | {p.ev(TEXT('hour'))}")
    check("and its scene", p.ev(f"{N('scene_picture')}.dataset.scene") == "plaza")
    check("in German", "Tageslicht" in p.ev(TEXT("heading")) and "Nacht" in p.ev(TEXT("regime")), p.ev(TEXT("heading")) + " | " + p.ev(TEXT("regime")))
    shot(p, "sydney_de")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    for q in ["", "&wire=1"]:
        tag = "alone" + (" (through JSON)" if q else "")
        p = browser.Page("wide", "en", viewport=(1400, 1200))
        p.open(f"/app/?screen=daylight-sky{q}", settle=4)
        N, TEXT, SVG, VALUE = tools(ALONE)
        check(f"{tag}: the screen", wait(p, f"!!{N('moonlight/month')}", 30))
        check(f"{tag}: no picker of places in this shell: no button", not p.ev(f"!!{N('globe')}"))
        the_screen(p, ALONE, tag)
        errors = p.page_errors()
        check(f"{tag}: no errors", not errors, str(errors[:3]))
        p.close()


editor()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
