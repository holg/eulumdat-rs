"""The web's start page (its dashboard) is the shared screen `overview` of eulumdat_app (the old
Leptos dashboard is gone): the Demo's luminaires in a table, a row picked is the editor's
luminaire, the three layouts (standard, AEC, alternative) with their columns and diagrams, a
diagram's own page, compare with another luminaire, the project bar (a new project, renamed, its
luminaire removed), the sensors compared in a pair, every tool as a card leading to its tab, the
web's own pages, the PDF report; `?template=aec` chooses the layout.

    python3 crates/eulumdat-wasm/checks/start_page.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

S = '[data-screen="overview"]'
fails = []
LDT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..",
                                   "eulumdat-scene", "samples", "road_luminaire.ldt"))


def check(what, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + what + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        fails.append(what)


def n(node):
    return f'{S} [data-node="{node}"]'


def wait(p, js, secs=10):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


def press(p, node):
    return p.ev(f"""(() => {{ const e = document.querySelector('{n(node)}');
        const b = e && (e.matches('button') ? e : e.querySelector('button')); if (!b || b.disabled) return false;
        b.click(); return true; }})()""")


def choose(p, node, key):
    return p.ev(f"""(() => {{ const e = document.querySelector('{n(node)}'); if (!e) return false;
        const s = e.querySelector('select');
        if (s) {{ s.value = {json.dumps(key)}; s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }}
        const o = e.querySelector('[data-part=option][data-key="{key}"]'); if (!o) return false; o.click(); return true; }})()""")


def menu(p, node, key):
    """A menu button's or a card's item."""
    p.ev(f"""(() => {{ const e = document.querySelector('{n(node)}'); const d = e && e.querySelector('details'); if (d) d.open = true; }})()""")
    p.pump(0.3)
    return p.ev(f"""(() => {{ const e = document.querySelector('{n(node)}');
        const i = e && e.querySelector('[data-part=menu-item][data-key="{key}"]'); if (!i) return false; i.click(); return true; }})()""")


def columns(p):
    return p.ev(f"[...document.querySelectorAll('{n('luminaires/table')} th')].map(t => t.dataset.key || t.innerText.trim())") or []


def row_keys(p):
    return p.ev(f"[...document.querySelectorAll('{n('luminaires/table')} tr[data-key]')].map(r => r.dataset.key)") or []


def tab_shown(p):
    return p.ev("(document.querySelector('button.tab.active') || {innerText: ''}).innerText.trim()") or ""


def back_to_start(p):
    p.ev("[...document.querySelectorAll('button')].find(b => b.innerText.includes('Dashboard')).click()")
    return wait(p, f"!!document.querySelector('{n('luminaires/table')}')", 10)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => b.slice(0, 8).text().then(head => window.__saved.push({name, head, size: b.size})));
        }; })()""")


def run():
    print("== the start page is the shared overview")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/", settle=10)
    check("the start page is the shared screen", wait(p, f"!!document.querySelector('{n('guide/title')}') && !!document.querySelector('{n('luminaires/table')}')", 30))
    check("the old dashboard is gone", p.ev("!document.querySelector('.dashboard-layout, .feature-card, .params-header')"))
    keys = row_keys(p)
    check("the Demo's luminaires are listed", len(keys) >= 10 and all(k.startswith("sample:") for k in keys), keys[:4])
    check("the Demo's project bar", p.ev(f"!!document.querySelector('{n('luminaires/project')}') && !!document.querySelector('{n('luminaires/project_note')}')"))
    # a row picked: the editor's luminaire
    p.ev(f"document.querySelector('{n('luminaires/table')} tr[data-key=\"sample:road-luminaire\"]').click()")
    check("a row picked: its diagrams", wait(p, f"!!document.querySelector('{n('luminaires/polar/card/diagram')}')", 10))
    check("…and it is chosen", p.ev(f"(document.querySelector('{n('luminaires/table')} tr.on') || {{dataset: {{}}}}).dataset.key") == "sample:road-luminaire")
    press(p, "guide/editor")
    check("the editor shows it", wait(p, "document.body.innerText.includes('road_luminaire')", 10) and tab_shown(p) != "", tab_shown(p))
    check("back on the start page: still chosen", back_to_start(p)
          and wait(p, f"(document.querySelector('{n('luminaires/table')} tr.on') || {{dataset: {{}}}}).dataset.key === 'sample:road-luminaire'", 8))
    # the layouts
    choose(p, "luminaires/layout", "aec")
    check("AEC: the light distribution and its optics", wait(p, f"[...document.querySelectorAll('{n('luminaires/table')} th')].some(t => t.innerText.includes('Optics'))", 6), columns(p))
    check("AEC: isometric view, polar, isolux bands, BUG",
          wait(p, f"!!document.querySelector('{n('luminaires/iso-view/card/diagram')}') && !!document.querySelector('{n('luminaires/isolux-bands/card/diagram')}')", 10))
    choose(p, "luminaires/diagram_set", "beam")
    check("two beam angle diagrams", wait(p, f"!!document.querySelector('{n('luminaires/beam/card/diagram')}') && !!document.querySelector('{n('luminaires/beam-2/card/diagram')}')", 10))
    choose(p, "luminaires/layout", "alternative")
    check("alternative: the number of lamps", wait(p, f"[...document.querySelectorAll('{n('luminaires/table')} th')].some(t => t.innerText.includes('Modules') || t.innerText.includes('Lamps'))", 6), columns(p))
    p.pump(0.5)
    kept = p.ev("localStorage.getItem('eulumdat_dashboard_template')")
    check("the layout is kept", kept == "alternative", kept)
    choose(p, "luminaires/layout", "default")
    # a diagram's own page
    press(p, "luminaires/isolux/open")
    check("a diagram's own page (the editor's tab)", wait(p, "location.hash.includes('isolux')", 8), p.ev("location.hash"))
    back_to_start(p)
    # compare with another
    check("compare with another", menu(p, "luminaires/compare_with", "sample:projector"))
    check("the Compare tab with both", wait(p, "!!document.querySelector('[data-screen=\"compare\"]')", 10)
          and wait(p, "[...document.querySelectorAll('[data-screen=\"compare\"] [data-kind=label], [data-screen=\"compare\"] [data-kind=value], [data-screen=\"compare\"] h1, [data-screen=\"compare\"] h2, [data-screen=\"compare\"] h3')].some(e => e.innerText.includes('projector'))", 10))
    back_to_start(p)
    # sensors: one opened, a pair compared
    p.ev(f"document.querySelector('{n('sensors')}').scrollIntoView({{block: 'center'}})")
    cards = p.ev(f"[...document.querySelectorAll('{n('sensors/list')} [data-kind=card]')].map(c => c.dataset.node)") or []
    check("the Demo's sensors as cards", len(cards) == 6, cards)
    names = p.ev(f"[...document.querySelectorAll('{n('sensors/pair_a')} option')].map(o => o.value)") or []
    if len(names) >= 5:
        choose(p, "sensors/pair_a", names[3])
        choose(p, "sensors/pair_b", names[4])
        p.pump(0.3)
        check("two sensors chosen: compare them", press(p, "sensors/compare"), names)
        check("the two sensors compared", wait(p, "!!document.querySelector('[data-screen=\"sensor-compare\"] [data-node=\"numbers\"]')", 30))
        a_now = p.ev("(document.querySelector('[data-screen=\"sensor-compare\"] [data-node=\"a\"] select') || {value: ''}).value")
        check("…the ones chosen", a_now == names[3], a_now)
        back_to_start(p)
    # every tool as a card: one opens its tab
    p.ev(f"(() => {{ const b = document.querySelector('{n('showcase')} [data-part=fold]'); if (b && b.getAttribute('aria-expanded') === 'false') b.click(); }})()")
    tools = p.ev(f"document.querySelectorAll('{n('showcase')} [data-kind=card]').length") or 0
    check("every tool as a card", tools >= 20, tools)
    demos = p.ev(f"[...document.querySelectorAll('{n('showcase')} [data-kind=card]')].map(c => c.dataset.node).filter(n => /\\/(greenhouse|scene3d|skyglow|tm25)$/.test(n))") or []
    check("the Bevy tools as cards (greenhouse, 3D scene, Skyglow, TM-25)", len(demos) == 4, demos)
    lab = p.ev(f"(document.querySelector('{S} [data-node$=\"/spectrum-lab\"]') || {{dataset: {{}}}}).dataset.node")
    p.ev(f"document.querySelector('{n(lab)}').querySelector('[data-part]').click()" if lab else "0")
    check("a tool's card opens its tab", wait(p, "!!document.querySelector('[data-screen=\"spectrum-lab\"]')", 10), lab)
    back_to_start(p)
    # the PDF report
    catch_downloads(p)
    press(p, "guide/report")
    check("the PDF report", wait(p, "(window.__saved || []).some(s => s.name.endsWith('.pdf') && s.head.startsWith('%PDF'))", 90),
          p.ev("JSON.stringify(window.__saved || [])"))
    # a project of the user's own: new, renamed, a luminaire, removed
    press(p, "luminaires/new_project")
    check("a new project: the user's own", wait(p, f"!!document.querySelector('{n('luminaires/project_name')} input')", 8))
    p.ev(f"""(() => {{ const i = document.querySelector('{n('luminaires/project_name')} input'); i.focus(); i.value = 'Start check';
        i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); }})()""")
    check("renamed", wait(p, "document.body.innerText.includes('Start check')", 6))
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": "input[type=file]"})
    if found.get("nodeId"):
        p.send("DOM.setFileInputFiles", {"files": [LDT], "nodeId": found["nodeId"]})
    check("a file opened joins it", wait(p, f"[...document.querySelectorAll('{n('luminaires/table')} tr[data-key]')].some(r => r.dataset.key.startsWith('item:'))", 15),
          row_keys(p))
    back_to_start(p)
    item = [k for k in row_keys(p) if k.startswith("item:")]
    if item:
        p.ev(f"document.querySelector('{n('luminaires/table')} tr[data-key=\"{item[0]}\"]').click()")
        wait(p, f"!!document.querySelector('{n('luminaires/remove')}')", 6)
        press(p, "luminaires/remove")
        p.pump(0.3)
        press(p, "luminaires/remove")
        check("its luminaire removed (two presses)", wait(p, f"![...document.querySelectorAll('{n('luminaires/table')} tr[data-key]')].some(r => r.dataset.key === {json.dumps(item[0])})", 8),
              row_keys(p))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()
    # a link's layout
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/?template=aec", settle=10)
    check("?template=aec: the AEC layout", wait(p, f"[...document.querySelectorAll('{n('luminaires/table')} th')].some(t => t.innerText.includes('Optics'))", 20), columns(p))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    run()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the start page is the shared overview")
