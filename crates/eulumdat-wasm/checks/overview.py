"""The workbench's overview is the shared screen `overview` of eulumdat_app (the native apps'
start page beside the Help; the web's dashboard is still its own): the luminaires at hand in a
table (a row picked is every tool's luminaire, its diagrams drawn), sorted on request, what to
do with it, the sensors and every tool as a card.

    python3 crates/eulumdat-wasm/checks/overview.py
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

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


ROOT = "[data-screen=\"overview\"]"
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
ROWS = f"[...{N('luminaires/table')}.querySelectorAll('tbody tr')]"


def run(wire):
    how = "through JSON" if wire else "in process"
    print(f"== the overview, {how}")
    p = browser.Page("wide", "en", viewport=(1400, 1100))
    p.open(f"/app/?screen=overview{'&wire=1' if wire else ''}", settle=5)
    check("it is the shared screen", wait(p, f"!!{N('guide/title')} && !!{N('luminaires/table')}", 30))
    check("the samples are listed", wait(p, f"{ROWS}.length >= 8", 10), str(p.ev(f"{ROWS}.length")))
    p.ev(f"(() => {{ const r = {ROWS}.find(r => r.dataset.key === 'sample:road-luminaire'); r.click(); }})()")
    check("a row picked: its diagrams", wait(p, f"!!{N('luminaires/polar/card/diagram')} && !!{N('luminaires/polar/card/diagram')}.querySelector('svg')", 15))
    check("… and the guide names it", wait(p, f"{N('guide/selected')}.innerText.includes('Road Runner')", 5), p.ev(f"{N('guide/selected')}.innerText"))
    # sorted by the luminous flux, the brightest first
    p.ev(f"(() => {{ const h = {N('luminaires/table')}.querySelector('[data-part=sort][data-key=lumens]'); if (h) {{ h.click(); }} }})()")
    p.pump(0.5)
    p.ev(f"(() => {{ const h = {N('luminaires/table')}.querySelector('[data-part=sort][data-key=lumens]'); if (h) {{ h.click(); }} }})()")
    # (the lumens column read: the brightest sample changes as samples join)
    LUMENS = f"""(() => {{ const t = {N('luminaires/table')}; const heads = [...t.querySelectorAll('thead th, [data-part=sort]')];
        const i = heads.findIndex(h => (h.dataset.key || h.querySelector('[data-key]')?.dataset.key) === 'lumens');
        return {ROWS}.slice(0, 4).map(r => parseFloat((r.children[i]?.innerText || '').replace(/[^0-9.]/g, '')) || 0); }})()"""
    check("sorted by the luminous flux", wait(p, f"(() => {{ const v = {LUMENS}; return v.length >= 3 && v.every((x, k) => k === 0 || v[k - 1] >= x) && v[0] > 0; }})()", 5),
          str(p.ev(f"JSON.stringify({LUMENS})")))
    # a tool's card goes there
    check("every tool as a card", p.ev(f"!!{N('showcase/tools_analysis/spectrum-lab')} && !!{N('showcase/tools_design/interior')}"))
    # the luminaire in work drawn on its tools' cards
    check("a tool's card shows the luminaire", wait(p, f"!!{N('showcase/tools_analysis/diagrams')}.querySelector('.ui-card-pic svg')", 10))
    check("the showcase says what it is", p.ev(f"!!{N('showcase/intro')}"))
    p.ev(f"{N('showcase/tools_analysis/spectrum-lab')}.querySelector('[data-part=button], [data-part=card], button').click()")
    check("a card opens its tool", wait(p, "location.search.includes('screen=spectrum-lab')", 10), p.ev("location.href"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    run(False)
    run(True)
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the overview as a shared screen")
