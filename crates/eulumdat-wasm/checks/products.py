"""The product database's picker (Info → Product database): the app searches
a gldf-search index named in candelabra.config.json (`products.url`), lists
the variants found, and a row clicked becomes the luminaire in work.

Needs a site whose config names a running index (the usual build names
none: the check then only sees that the tab is hidden):

    CHECK_SITE=http://127.0.0.1:8090 python3 crates/eulumdat-wasm/checks/products.py [--shots] [words]
"""
import json, os, sys, urllib.request
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
WORDS = next((a for a in sys.argv[1:] if not a.startswith("--")), "downlight")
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


ROOT = '[data-screen="products"]'
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
ROWS = f"parseInt(({N('found')} || {{dataset: {{}}}}).dataset.rows || '0')"

config = json.loads(browser.site_text("/app/candelabra.config.json"))
index = config.get("products", {}).get("url", "")

p = browser.Page("wide", "en", viewport=(1300, 900))
if not index:
    p.open("/app/#tab=general&sample=road-luminaire", settle=8)
    wait(p, "!!document.querySelector('[data-tab]')", 30)
    shown = p.ev("""(() => { const e = document.querySelector('[data-tool="products"]');
        return e ? getComputedStyle(e).display !== 'none' : false; })()""")
    check("no index set up: the tab is not offered", not shown)
else:
    p.open("/app/#tab=products", settle=8)
    check("the picker is a tab of the Info group", wait(p, f"!!document.querySelector('.products-tab {ROOT}')", 30))
    p.ev(f"""(() => {{ const e = {N('q')}.querySelector('input'); e.focus(); e.value = {json.dumps(WORDS)};
        e.dispatchEvent(new InputEvent('input', {{bubbles: true}})); }})()""")
    check(f"'{WORDS}' finds variants", wait(p, f"{ROWS} > 0", 20), p.ev(f"({N('status')} || {{}}).innerText || ''"))
    rows = p.ev(ROWS)
    first = p.ev(f"""(() => {{ const r = {N('found')}.querySelector('tbody tr');
        return JSON.stringify([...r.querySelectorAll('td')].map(c => c.innerText.trim())); }})()""")
    cells = json.loads(first or "[]")
    check("a row names manufacturer and product", len(cells) >= 4 and cells[0] and cells[1], first)
    if SHOTS:
        p.shot("products_found.png")
    if p.ev(f"!!{N('more')}"):
        p.ev(f"{N('more')}.querySelector('[data-part]').click()")
        check("more of them on request", wait(p, f"{ROWS} > {rows}", 20), str(p.ev(ROWS)))
    p.ev(f"{N('found')}.querySelector('tbody tr').click()")
    check("the row clicked is the luminaire in work", wait(p, f"!!{N('taken')}", 20),
          p.ev(f"({N('error')} || {{}}).innerText || ''"))
    if SHOTS:
        p.shot("products_taken.png")
    p.ev(f"{N('diagrams')}.querySelector('[data-part]').click()")
    check("…and its diagrams open", wait(p, "!!document.querySelector('[data-screen=\"diagrams\"] svg')", 20))
    p.ev("""(() => { const s = [...document.querySelectorAll('[data-screen="diagrams"] svg text')]
        .map(t => t.textContent).join(' '); window.__diagram = s; })()""")
    if SHOTS:
        p.shot("products_diagram.png")
errors = p.page_errors()
check("no errors on the page", not errors, "; ".join(errors)[:300])
p.close()
print(f"\n{'FAILED: ' + ', '.join(fails) if fails else 'all passed'}")
sys.exit(1 if fails else 0)
