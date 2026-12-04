"""The editor's Info tabs (general, dimensions, lamp sets, direct ratios) are pages of the
shared screen `luminaire-data` (eulumdat_app) on the app's luminaire: a field changed there
is the editor's luminaire changed, through the one bridge between the two, and what an LDT
cannot hold (a spectrum) stays. The BIM tab is the shared screen `bim`. And both by
themselves.

    python3 crates/eulumdat-wasm/checks/data.py [--shots]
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


PAGE = ".data-page [data-screen=\"luminaire-data\"]"
N = lambda node, root=PAGE: f"document.querySelector('{root} [data-node=\"{node}\"]')"
TEXT = lambda node, root=PAGE: f"(({N(node, root)} || {{innerText: ''}}).innerText || '').trim()"
FIELD = lambda node, root=PAGE: f"(({N(node, root)} || document.createElement('i')).querySelector('input') || {{value: null}}).value"
# the editor's luminaire as the 3D viewer gets it: its LDT text, line by line
LDT = "(localStorage.getItem('eulumdat_current_ldt') || '').split(/\\r?\\n/).map(l => l.trim())"


def type_in(p, node, text, root=PAGE):
    """Type like a user: focus, the value, input events, then change + blur."""
    return p.ev(f"""(() => {{ const e = {N(node, root)}.querySelector('input'); if (!e) return false; e.focus();
        e.value = {json.dumps(text)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
        e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); return true; }})()""")


def click(p, node, sel="[data-part]", root=PAGE):
    return p.ev(f"(() => {{ const n = {N(node, root)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")


def go(p, tab, node):
    """Another of the editor's tabs, by its button (a reload would drop what was edited)."""
    p.ev(f"[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === {json.dumps(tab)}).click()")
    return wait(p, f"!!{N(node)}", 30)


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"data_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def editor():
    print("== the editor's Info tabs")
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=info&sample=road-luminaire", settle=8)
    check("the General tab is the shared screen", wait(p, f"{FIELD('general/name')} === 'Road Runner'", 30), str(p.ev(FIELD("general/name"))))
    check("the older form is gone", not p.ev("!!document.querySelector('.calculated-summary, .lamp-set-tabs, .info-grid-wide')"))
    check("the kind of file in two menus", p.ev(f"{N('general/symmetry')}.querySelector('select').value") == "3"
          and p.ev(f"{N('general/type')}.querySelector('select').value") in ("1", "2", "3"), str(p.ev(f"{N('general/symmetry')}.querySelector('select').value")))
    check("the angle grid is said", p.ev(TEXT("general/g_planes")).endswith("37") or p.ev(TEXT("general/g_planes")) != "", p.ev(TEXT("general/g_planes")))
    check("the summary under it, computed", p.ev(TEXT("summary/flux")).endswith("33200 lm") and p.ev(TEXT("summary/bug")).endswith("B0 U0 G5"),
          p.ev(TEXT("summary/flux")) + " / " + p.ev(TEXT("summary/bug")))
    shot(p, "general")

    # a name typed here is the editor's luminaire's name
    p.ev(f"window.__name = {N('general/name')}.querySelector('input')")
    type_in(p, "general/name", "Road Runner X")
    check("a typed name reaches the editor (its header line)", wait(p, "document.body.innerText.includes('Road Runner X')", 5))
    check("and its LDT", wait(p, f"{LDT}.includes('Road Runner X')", 5))
    check("the field is the same element and shows it", p.ev(f"window.__name === {N('general/name')}.querySelector('input')") and p.ev(FIELD("general/name")) == "Road Runner X")
    p.ev(f"(() => {{ const s = {N('general/type')}.querySelector('select'); s.value = '2'; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()")
    check("the type indicator is line 2 of the LDT", wait(p, f"{LDT}[1] === '2'", 5), str(p.ev(f"{LDT}[1]")))

    # sizes: typed with a decimal comma, in the page's unit
    check("the Dimensions tab", go(p, "Dimensions", "dimensions/length"))
    check("the change made before is still there (it is the app's luminaire)", wait(p, f"{LDT}.includes('Road Runner X')", 10))
    type_in(p, "dimensions/length", "640")
    check("a length in mm", wait(p, f"parseFloat({LDT}[12]) === 640", 5), str(p.ev(f"{LDT}.slice(11, 16).join('|')")))
    type_in(p, "dimensions/hc0", "12,5")
    check("a decimal comma is read", wait(p, f"parseFloat({LDT}[17]) === 12.5", 5), str(p.ev(f"{LDT}.slice(16, 22).join('|')")))
    p.ev("[...document.querySelectorAll('.header-actions button')].find(b => b.innerText.trim() === 'SI').click()")
    check("inches when the page says so", wait(p, f"Math.abs(parseFloat({FIELD('dimensions/length')}) - 25.2) < 0.06 && {TEXT('dimensions/length')}.includes('in')", 5),
          str(p.ev(FIELD("dimensions/length"))) + " " + p.ev(TEXT("dimensions/length")))
    type_in(p, "dimensions/width", "10")
    check("and taken as inches", wait(p, f"Math.abs(parseFloat({LDT}[13]) - 254) < 0.01", 5), str(p.ev(f"{LDT}[13]")))
    p.ev("[...document.querySelectorAll('.header-actions button')].find(b => b.innerText.trim() === 'IMP').click()")
    shot(p, "dimensions")

    # lamp sets
    check("the Lamp sets tab", go(p, "Lamp Sets", "lamps/flux"))
    sets = lambda: p.ev(f"{N('lamps/set')}.querySelectorAll('[data-part=option]').length")
    check("one set, and none to remove", sets() == 1 and not p.ev(f"!!{N('lamps/remove')}"), str(sets()))
    click(p, "lamps/add")
    check("a set added and shown", wait(p, f"{N('lamps/set')}.querySelectorAll('[data-part=option]').length === 2 && {FIELD('lamps/flux')} === '1000'", 5), str(p.ev(FIELD("lamps/flux"))))
    type_in(p, "lamps/flux", "2500")
    type_in(p, "lamps/lamp_type", "LED module")
    check("its values are the LDT's second lamp set", wait(p, f"{LDT}.includes('LED module') && {LDT}.some(l => parseFloat(l) === 2500)", 5))
    check("the LDT says two lamp sets", p.ev(f"{LDT}[25]") == "2", str(p.ev(f"{LDT}[25]")))
    click(p, "lamps/remove")
    p.pump(0.3)
    check("removing asks first", sets() == 2 and "?" in p.ev(TEXT("lamps/remove")), p.ev(TEXT("lamps/remove")))
    click(p, "lamps/remove")
    check("and removes", wait(p, f"{N('lamps/set')}.querySelectorAll('[data-part=option]').length === 1 && {LDT}[25] === '1'", 5), str(sets()))

    # direct ratios
    check("the Direct ratios tab", go(p, "Direct Ratios", "direct-ratios/k0"))
    type_in(p, "direct-ratios/k2", "0,5")
    check("a ratio typed", wait(p, f"{FIELD('direct-ratios/k2')} === '0.500'", 5), str(p.ev(FIELD("direct-ratios/k2"))))
    click(p, "direct-ratios/calculate")
    check("computed from the light distribution", wait(p, f"{FIELD('direct-ratios/k2')} !== '0.500'", 5), str(p.ev(FIELD("direct-ratios/k2"))))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def spectrum_kept():
    print("== what an LDT cannot hold stays")
    SPDX = "[...document.querySelectorAll('[data-screen=\"app-bar\"] [data-node=\"file\"] [data-part=menu-item]')].some(e => e.dataset.key === 'spdx' && !e.disabled)"
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=info&sample=demo-led-3000k", settle=8)
    check("a luminaire with a spectrum", wait(p, f"!!{N('general/name')} && {SPDX}", 30))
    type_in(p, "general/name", "Demo LED renamed")
    check("renamed", wait(p, "document.body.innerText.includes('Demo LED renamed')", 5))
    p.pump(1.0)
    check("its spectrum is still the document's (the File menu saves it)", p.ev(SPDX))
    check("and a changed size keeps it too", go(p, "Dimensions", "dimensions/height"))
    type_in(p, "dimensions/height", "55")
    p.pump(1.5)
    check("after the size", p.ev(SPDX) and p.ev("document.body.innerText.includes('Demo LED renamed')"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def bim():
    print("== the BIM tab")
    B = ".bim-page [data-screen=\"bim\"]"
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=bim&sample=tm-32-24-office-downlight-bim", settle=8)
    check("the BIM tab is the shared screen", wait(p, f"!!{N('save_csv', B)}", 30))
    groups = p.ev(f"document.querySelectorAll('{B} [data-kind=section]').length")
    rows = p.ev(f"document.querySelectorAll('{B} [data-kind=table] tbody tr').length")
    count = int(p.ev(f"{N('save', B)}.dataset.parameters") or 0)
    check("its parameters by group", groups >= 3 and rows == count and count >= 10, f"{groups} groups, {rows} rows, {count} parameters")
    check("the older panel is gone", not p.ev("!!document.querySelector('.bim-panel, .bim-table')"))
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.text()).then(text => window.__saved.push({name, text}));
        }; })()""")
    click(p, "save_csv", "[data-part]", B)
    check("saved as a table", wait(p, "window.__saved.length === 1", 5))
    saved = p.ev("window.__saved[0]") or {"name": "", "text": ""}
    check("a CSV with a line per parameter", saved["name"] == "bim_parameters.csv" and saved["text"].startswith("Group,Parameter,Value,Unit")
          and len(saved["text"].strip().splitlines()) == count + 1, saved["name"])
    click(p, "save_report", "[data-part]", B)
    check("and as a report", wait(p, "window.__saved.length === 2 && window.__saved[1].name === 'bim_parameters.txt'", 5))
    shot(p, "bim")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()
    # a plain LDT has BIM parameters too: what its header and its light say
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/#tab=bim&sample=road-luminaire", settle=8)
    check("an LDT's parameters are listed as well", wait(p, f"!!{N('save_csv', B)} && {TEXT('general', B)}.includes('ACME Inc.')", 30), p.ev(TEXT("general", B))[:80])
    check("and the tab bar offers the BIM tab", p.ev("[...document.querySelectorAll('nav.main-tabs button')].some(b => b.innerText.trim() === 'BIM')"))
    p.close()


def alone():
    print("== by themselves")
    for route in ("luminaire-data", "bim"):
        S = f"[data-screen=\"{route}\"]"
        for q in ["", "&wire=1"]:
            p = browser.Page("wide", "de", viewport=(1400, 1000))
            p.open(f"/app/?screen={route}{q}", settle=4)
            check(f"{route}: without a luminaire it says so" + (" (through JSON)" if q else ""), wait(p, f"!!{N('empty', S)}", 30))
            p.close()
    # a sample with BIM data, taken in the hub, is the BIM tool's on the next page? No:
    # each page is its own app. The hub offers it:
    p = browser.Page("wide", "en", viewport=(1400, 1000))
    p.open("/app/?screen=luminaire#sample=tm-32-24-office-downlight-bim", settle=4)
    check("the hub has a sample with BIM data", wait(p, "!!document.querySelector('[data-screen=\"luminaire\"] [data-node=\"numbers/flux\"]')", 30))
    p.close()


editor()
spectrum_kept()
bim()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
