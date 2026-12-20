"""Luminaires for a room (Interior designer → "Luminaires for this room"):
the designer asks the calculation API (`products.suggest` in
candelabra.config.json) for products of the product database laid out in
its room, lists them, and a row clicked becomes the luminaire in work.

Needs a site whose config names a running index and calculation API:

    CHECK_SITE=http://127.0.0.1:8090 python3 crates/eulumdat-wasm/checks/room_products.py [--shots]
"""
import json, os, sys, urllib.request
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


ROOT = '[data-screen="interior"]'
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"rp/products/{node}\"]')"
SECTION = f"document.querySelector('{ROOT} [data-node=\"rp/products\"]')"

suggest = json.loads(browser.site_text("/app/candelabra.config.json")).get("products", {}).get("suggest", "")

p = browser.Page("wide", "en", viewport=(1400, 1000))
p.open("/app/#interior?preset=1&sample=demo-led-3000k&sensor=none", settle=8)
check("the Interior designer is up", wait(p, f"!!document.querySelector('{ROOT}')", 30))
if not suggest:
    check("no calculation API set up: the part is not offered", not p.ev(f"!!{SECTION}"))
else:
    check("the part is in the designer", wait(p, f"!!{SECTION}", 10))
    p.ev(f"{SECTION}.querySelector('[data-part=\"fold\"]').click()")
    check("…and opens", wait(p, f"!!{N('find')}", 5))
    p.ev(f"{N('find')}.scrollIntoView({{block: 'center'}})")
    p.ev(f"{N('find')}.querySelector('[data-part]').click()")
    ROWS = f"parseInt(({N('found')} || {{dataset: {{}}}}).dataset.rows || '0')"
    check("products are calculated for the room", wait(p, f"{ROWS} > 0", 40),
          p.ev(f"({N('status')} || {{}}).innerText || ''"))
    cells = json.loads(p.ev(f"""(() => {{ const r = {N('found')}.querySelector('tbody tr');
        return JSON.stringify([...r.querySelectorAll('td')].map(c => c.innerText.trim())); }})()""") or "[]")
    check("a row has product, count and illuminance",
          len(cells) >= 5 and cells[1] and cells[2] and float(cells[3] or 0) > 0, str(cells))
    read = p.ev(f"({N('understood')} || {{}}).innerText || ''")
    check("the room's profile is told", "ceiling" in read and "lm" in read, read)
    if SHOTS:
        p.ev(f"{N('found')}.scrollIntoView({{block: 'center'}})")
        p.shot("room_products_found.png")
    p.ev(f"{N('found')}.querySelector('tbody tr').click()")
    check("the row clicked is the luminaire in work", wait(p, f"!!{N('taken')}", 20),
          p.ev(f"({N('error')} || {{}}).innerText || ''"))
    name = cells[1] if len(cells) > 1 else ""
    shown = f"(document.querySelector('{ROOT} [data-node=\"luminaire/name\"]') || {{}}).innerText || ''"
    check("…and the designer designs with it",
          wait(p, f"({shown}).includes({json.dumps(name.split(' ')[-1])})", 20), p.ev(shown))
    if SHOTS:
        p.ev("window.scrollTo(0, 0)")
        p.shot("room_products_taken.png")
errors = p.page_errors()
check("no errors on the page", not errors, "; ".join(errors)[:300])
p.close()
print(f"\n{'FAILED: ' + ', '.join(fails) if fails else 'all passed'}")
sys.exit(1 if fails else 0)
