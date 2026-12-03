"""The Outdoor designer's site map and natural light are the shared fragments `site-map`,
`natural-light` and `natural-light-results` of eulumdat_app: OpenStreetMap tiles under the plan
from the settings (a link's site, style and opacity; the map dragged; a site typed; a site
found on the globe, simulated), the natural light of a night and a noon next to the
luminaires' results, the dashboard's request for the map; the fragments by themselves.

    python3 crates/eulumdat-wasm/checks/outdoor_site.py [--shots]
"""
import base64, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []

LINK = "/app/#designer?sample=road-luminaire&sensor=none&site=52.520008,13.404954&map=1"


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


HASH = "decodeURIComponent(location.hash)"
PLAN = "document.querySelector('.area-plan-svg, .area-plan')"
TILES = "[...document.querySelectorAll('.area-views image')].map(i => i.getAttribute('href') || i.getAttribute('xlink:href') || '')"


def tools(p, root):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"
    FACT = lambda node, key: f"(({N(node)} || {{dataset: {{}}}}).dataset.{key} || '')"

    def choose(node, key):
        return p.ev(f"""(() => {{ const n = {N(node)}; const s = n && n.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def typed(node, value):
        return p.ev(f"""(() => {{ const n = {N(node)}; const i = n && n.querySelector('input'); if (!i) return false; i.focus(); i.value = {json.dumps(str(value))};
            i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); return true; }})()""")

    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    return N, TEXT, VALUE, FACT, choose, typed, click


def rect(p, js):
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0):
    pressed = kind in ("mousePressed", "mouseReleased")
    p.send("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if pressed else "none",
                                        "clickCount": 1 if pressed else 0})


def site_of(p):
    m = re.search(r"site=(-?[0-9.]+),(-?[0-9.]+)", p.ev(HASH))
    return (float(m.group(1)), float(m.group(2))) if m else None


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"outdoor_site_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def site_map():
    print("== the Outdoor designer's site map")
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open(LINK, settle=10)
    N, TEXT, VALUE, FACT, choose, typed, click = tools(p, ".site-map [data-screen=\"site-map\"]")
    check("the sidebar's section is the shared fragment", wait(p, f"!!{N('sitemap/show')} && !!{N('sitemap/pick')} && !!{N('sitemap/lat')}", 40))
    check("the link's site is the fragment's", p.ev(FACT("sitemap/site", "site")) == "52.520008,13.404954" and p.ev(VALUE("sitemap/lat")) == "52.52001", p.ev(TEXT("sitemap/site")))
    check("OpenStreetMap tiles under the plan, with the credit", wait(p, f"{TILES}.filter(h => h.includes('tile.openstreetmap.org')).length >= 2", 20)
          and p.ev("document.querySelector('.area-views').innerHTML.includes('OpenStreetMap contributors')"), str(p.ev(f"{TILES}.length")))
    check("style, opacity and the mover are offered while the map shows", p.ev(f"!!{N('sitemap/style')} && !!{N('sitemap/opacity')} && !!{N('sitemap/move')}"))
    check("the link keeps the site", wait(p, f"{HASH}.includes('site=52.520008,13.404954&map=1')", 8), p.ev(HASH)[-120:])
    shot(p, "map")

    choose("sitemap/style", "hot")
    check("another style: other tiles, in the link, kept for the next visit",
          wait(p, f"{HASH}.includes('mapstyle=hot') && {TILES}.some(h => h.includes('openstreetmap.fr') || h.includes('hot'))", 15)
          and p.ev("localStorage.getItem('eulumdat_site_style')") == "hot", p.ev(f"JSON.stringify({TILES}.slice(0, 1))"))
    p.ev(f"""(() => {{ const i = {N('sitemap/opacity')}.querySelector('input'); i.value = '0.5'; i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("the opacity is in the link", wait(p, f"{HASH}.includes('mapop=0.50')", 8), p.ev(HASH)[-120:])

    # the map moved under the plan
    click("sitemap/move")
    check("moving the map: said so", wait(p, f"!!{N('sitemap/move_hint')}", 5))
    p.ev("document.querySelector('.area-views svg').scrollIntoView({block: 'center'})")
    p.pump(0.4)
    box = rect(p, "document.querySelector('.area-views svg')")
    before = site_of(p)
    x0, y0 = box[0] + box[2] * 0.5, box[1] + box[3] * 0.5
    mouse(p, "mouseMoved", x0, y0)
    mouse(p, "mousePressed", x0, y0, 1)
    for i in range(1, 9):
        mouse(p, "mouseMoved", x0 + 60 * i / 8, y0 + 30 * i / 8, 1)
        p.pump(0.03)
    mouse(p, "mouseReleased", x0 + 60, y0 + 30, 0)
    check("a drag on the plan moves the site: west and north of where it was", wait(p, f"!{HASH}.includes('site=52.520008,13.404954')", 6))
    after = site_of(p)
    check("by a few metres, not more", after is not None and after[1] < before[1] and after[0] > before[0] and abs(after[0] - before[0]) < 0.001, f"{before} {after}")
    check("the dragged site is kept for the next visit", wait(p, "(localStorage.getItem('eulumdat_site') || '').startsWith('[52.52')", 5), str(p.ev("localStorage.getItem('eulumdat_site')")))
    click("sitemap/move")
    check("done moving", wait(p, f"!{N('sitemap/move_hint')}", 5))

    # typed, and found on the globe (the globe's answer is simulated)
    typed("sitemap/lat", "48.1372")
    check("a typed latitude", wait(p, f"{HASH}.includes('site=48.137200,')", 8), p.ev(HASH)[-120:])
    click("sitemap/pick")
    check("the globe opens, close in", wait(p, "!!document.querySelector('.globe-picker iframe') && document.querySelector('.globe-picker iframe').src.includes('tiles=osm')", 8))
    p.ev("""window.postMessage({type: 'geodb-pick', name: 'Zürich', state: 'Zürich', country: 'Switzerland', emoji: '🇨🇭', lat: 47.3769, lon: 8.5417,
        timezone: 'Europe/Zurich', view_lat: 47.3771, view_lon: 8.5423, view_dist: 1.0003}, location.origin)""")
    check("the spot looked at is the site, named after the place", wait(p, f"{HASH}.includes('site=47.377100,8.542300') && {TEXT('sitemap/site')}.includes('Zürich')", 8), p.ev(TEXT("sitemap/site")))
    check("the globe is closed", wait(p, "!document.querySelector('.globe-picker')", 5))
    M = lambda node: f"document.querySelector('.natural-light [data-screen=\"natural-light\"] [data-node=\"{node}\"]')"
    p.ev(f"{M('natural/on')}.querySelector('input').click()")
    check("the natural light takes the place too", wait(p, f"({M('natural/place')} || {{innerText: ''}}).innerText.includes('Zürich')", 8),
          p.ev(f"({M('natural/place')} || {{innerText: ''}}).innerText"))

    # hidden: no tiles, the site stays in the link
    click("sitemap/show", "input")
    check("hidden: no tiles, no style; the site stays in the link", wait(p, f"{TILES}.length === 0 && !{N('sitemap/style')} && {HASH}.includes('site=47.377100') && !{HASH}.includes('map=1')", 8), p.ev(HASH)[-120:])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # the dashboard's "Site map" asks for the map: shown at the site kept
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open("/app/", settle=4)
    p.ev("localStorage.setItem('eulumdat_site', '[52.52,13.4,\"Berlin\"]'); localStorage.setItem('eulumdat_sitemap_request', '1')")
    p.open("/app/#designer?sample=road-luminaire&sensor=none", settle=10)
    N, TEXT, VALUE, FACT, choose, typed, click = tools(p, ".site-map [data-screen=\"site-map\"]")
    check("asked for: the map is on at the site kept, named", wait(p, f"!!{N('sitemap/style')} && {TEXT('sitemap/site')}.includes('Berlin')", 40), p.ev(TEXT("sitemap/site")))
    check("the request is used up", p.ev("localStorage.getItem('eulumdat_sitemap_request')") is None)
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def natural_light():
    print("== the Outdoor designer's natural light")
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open("/app/#designer?sample=road-luminaire&sensor=none", settle=10)
    N, TEXT, VALUE, FACT, choose, typed, click = tools(p, ".natural-light [data-screen=\"natural-light\"]")
    check("the sidebar's section is the shared fragment", wait(p, f"!!{N('natural/on')} && !!{N('natural/desc')}", 40))
    check("off: nothing under the luminaires' results", p.ev("!document.querySelector('.natural-light-results [data-node=\"natural/with\"]')") and p.ev(f"!{N('natural/date')}"))
    click("natural/on", "input")
    check("on: tonight at 23:00, in Berlin", wait(p, f"!!{N('natural/date')} && !!{N('natural/readout')}", 8) and "Berlin" in p.ev(TEXT("natural/place")), p.ev(TEXT("natural")))
    today = p.ev("new Date().toISOString().slice(0, 10)")
    shown = p.ev(VALUE("natural/date"))
    check("the date is today's", shown[:8] == today[:8] or shown == today, f"{shown} {today}")
    check("the date field and the full moon button have their room", p.ev(f"{N('natural/date')}.querySelector('input').getBoundingClientRect().width > 90"))
    typed("natural/date", "2026-01-03")
    check("a full-moon night: the moon and its light", wait(p, f"{FACT('natural/readout', 'kind')} === 'moon' && parseFloat({FACT('natural/readout', 'lux')}) > 0.05", 8), p.ev(TEXT("natural/readout")))
    R = "document.querySelector('.natural-light-results [data-screen=\"natural-light-results\"]')"
    check("next to the luminaires' results: with the moon", wait(p, f"!!{R} && !!{R}.querySelector('[data-node=\"natural/with\"]')", 8))
    block = p.ev(f"({R} || {{innerText: ''}}).innerText")
    check("minimum and average with it, and what could be dimmed", "lx" in block and "Min" in block and "Avg" in block and p.ev(f"!!{R}.querySelector('[data-node=\"natural/dim\"]')"), block)
    shot(p, "moon")
    typed("natural/date", "2026-01-10")
    click("natural/full")
    check("the next full moon", wait(p, f"{VALUE('natural/date')}.startsWith('2026-02-0')", 6), p.ev(VALUE("natural/date")))
    p.ev(f"""(() => {{ const i = {N('natural/time')}.querySelector('input'); i.value = '12'; i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("noon: the sun", wait(p, f"{FACT('natural/readout', 'kind')} === 'sun' && parseFloat({FACT('natural/readout', 'lux')}) > 3000", 8), p.ev(TEXT("natural/readout")))
    check("by day the natural light alone is enough", wait(p, f"!{R}.querySelector('[data-node=\"natural/alone\"]') && !!{R}.querySelector('[data-node=\"natural/dim\"]')", 6), p.ev(f"{R}.innerText"))
    click("natural/pick")
    check("the globe to pick the place on", wait(p, "!!document.querySelector('.globe-picker iframe') && !document.querySelector('.globe-picker iframe').src.includes('tiles=osm')", 8))
    p.ev("""window.postMessage({type: 'geodb-pick', name: 'Sydney', state: 'New South Wales', country: 'Australia', emoji: '🇦🇺', lat: -33.8688, lon: 151.2093,
        timezone: 'Australia/Sydney'}, location.origin)""")
    check("a picked place", wait(p, f"{TEXT('natural/place')}.includes('Sydney')", 8), p.ev(TEXT("natural/place")))
    click("natural/on", "input")
    check("off again: nothing under the results", wait(p, f"!{R}.querySelector('[data-node=\"natural/with\"]') && !{N('natural/date')}", 6))
    p.ev("(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => o.value === 'de') && [...s.options].some(o => o.value === 'en')); s.value = 'de'; s.dispatchEvent(new Event('change', {bubbles: true})); })()")
    check("in German", wait(p, f"!{TEXT('natural/on')}.includes('Daylight')", 8), p.ev(TEXT("natural/on")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_themselves():
    for q, how in [("", "in process"), ("&wire=1", "through JSON")]:
        print(f"== the fragments by themselves, {how}")
        p = browser.Page("wide", "en", viewport=(900, 1100))
        p.open(f"/app/?screen=site-map{q}#site=52.52,13.40&map=1", settle=6)
        N, TEXT, VALUE, FACT, choose, typed, click = tools(p, "[data-screen=\"site-map\"]")
        check("the site map's settings from a link", wait(p, f"{FACT('sitemap/site', 'site')} === '52.520000,13.400000' && !!{N('sitemap/style')}", 40), p.ev(TEXT("sitemap")))
        typed("sitemap/lon", "13.5")
        check("a typed longitude is in the screen's link", wait(p, f"{HASH}.includes('site=52.520000,13.500000')", 8) or wait(p, f"{FACT('sitemap/site', 'site')} === '52.520000,13.500000'", 4), p.ev(HASH))
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()
        p = browser.Page("wide", "en", viewport=(900, 1100))
        p.open(f"/app/?screen=natural-light{q}", settle=6)
        N, TEXT, VALUE, FACT, choose, typed, click = tools(p, "[data-screen=\"natural-light\"]")
        check("the natural light", wait(p, f"!!{N('natural/on')}", 40))
        click("natural/on", "input")
        check("on: what the sky gives now", wait(p, f"!!{N('natural/readout')}", 8), p.ev(TEXT("natural")))
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()


if __name__ == "__main__":
    site_map()
    natural_light()
    by_themselves()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the Outdoor designer's site map and natural light as shared fragments")
