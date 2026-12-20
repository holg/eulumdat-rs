"""The theme editor (File › Theme editor, `#tab=theme`): a ready-made look is
worn by the whole app at once, kept over a reload, written as theme.css, and
taken back; any name of the theme set by itself, for either appearance
(a diagram's ground, a data colour in a picture); an existing theme file
opened, worn and written again.

    python3 crates/eulumdat-wasm/checks/theme_editor.py [--shots]
"""
import os, sys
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


ROOT = '[data-screen="theme-editor"]'
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
THEMED = "document.querySelector('.theme-light, .theme-dark')"
TOKEN = lambda name, el=THEMED: f"getComputedStyle({el}).getPropertyValue('{name}').trim()"
OPTION = lambda node, key: f"{N(node)}.querySelector('[data-part=\"option\"][data-key=\"{key}\"]')"
BUTTON = "document.querySelector('.sub-tabs [data-tab=\"theme\"]')"

p = browser.Page("wide", "en", viewport=(1300, 950))

# ---- no button of its own; the File menu opens it
p.open("/app/#tab=intensity&sample=road-luminaire", settle=8)
wait(p, f"!!{BUTTON}", 30)
check("its tab has no button while another is shown", p.ev(f"getComputedStyle({BUTTON}).display") == "none")
ITEM = "document.querySelector('[data-screen=\"app-bar\"] [data-node=\"bar/file\"] [data-key=\"theme\"], [data-screen=\"app-bar\"] [data-key=\"theme\"]')"
check("File › Theme editor", bool(p.ev(f"!!{ITEM}")))
p.ev(f"{ITEM} && {ITEM}.click()")
check("…opens the editor", wait(p, f"!!document.querySelector('.theme-tab {ROOT}')", 15))
check("the tab's button is there while it is shown", p.ev(f"getComputedStyle({BUTTON}).display") != "none")
usual = p.ev(TOKEN("--primary-color"))
# (the colours are those of the appearance worn)
DARK = bool(p.ev("!!document.querySelector('.theme-dark')"))
FOREST, GROUND, INK = ("#4fd39a", "#0c1512", "#e5e7eb") if DARK else ("#0a7d4b", "#f1f6f3", "#111827")
check("nothing set: no file yet", p.ev(f"{N('file')}.dataset.set") == "false", str(usual))

# ---- a ready-made look is worn at once
p.ev(f"{OPTION('preset', 'forest')}.click()")
check("Forest: the app's accent is green", wait(p, f"{TOKEN('--primary-color')} === '{FOREST}'", 8), p.ev(TOKEN("--primary-color")))
check("…and its ground", p.ev(TOKEN("--background")) == GROUND, p.ev(TOKEN("--background")))
css = p.ev(f"({N('file/css')} || {{}}).innerText || ''") or ""
check("the file is shown", ".theme-light {" in css and "--primary-color: #0a7d4b;" in css and ".theme-dark {" in css, css[:200])
ratio = float(p.ev(f"{N('colours/contrast_accent')}.dataset.ratio") or 0)
check("the text on the accent reads (>= 4.5 : 1)", ratio >= 4.5, str(ratio))
if SHOTS:
    p.shot("theme_editor_forest.png")

# ---- font and corners
p.ev(f"{OPTION('shape/font', 'serif')}.click()")
check("a serif font", wait(p, f"{TOKEN('--font-family', 'document.documentElement')}.startsWith('Georgia')", 8))
p.ev(f"{OPTION('preset', 'ink')}.click()")
check("Ink: square corners", wait(p, f"{TOKEN('--radius-large', 'document.documentElement')} === '0px'", 8))
if SHOTS:
    p.shot("theme_editor_ink.png")

# ---- kept on this device: worn again after a reload, on any tab
p.open("/app/#tab=general&sample=road-luminaire", settle=8)
p.send("Page.reload")
wait(p, f"!!{THEMED}", 30)
check("kept over a reload", wait(p, f"{TOKEN('--primary-color')} === '{INK}'", 15), p.ev(TOKEN("--primary-color")))

# ---- and taken back
p.open("/app/#tab=theme&sample=road-luminaire", settle=8)
p.send("Page.reload")
check("the link opens it", wait(p, f"!!{N('file/reset')}", 30))
check("…with the look kept", p.ev(f"({OPTION('preset', 'ink')} || {{}}).className || ''").find("on") >= 0 or
      p.ev(f"{N('file')}.dataset.set") == "true")
p.ev(f"{N('file/reset')}.querySelector('[data-part]').click()")
check("back to the usual look", wait(p, f"{TOKEN('--primary-color')} === '{usual}'", 8), p.ev(TOKEN("--primary-color")))
check("nothing kept", p.ev("localStorage.getItem('eulumdat_theme_draft_css')") is None and
      p.ev("localStorage.getItem('eulumdat_theme_draft')") is None)

# ---- every name by itself
SECTION = N("names")
p.ev(f"{SECTION}.querySelector('[data-part=\"fold\"]').click()")
check("the names' section opens", wait(p, f"!!{N('names/group')}", 8))
FIELD = lambda name: f"{N('names/' + name)}.querySelector('input')"
TYPE = lambda name, value: f"""(() => {{ const i = {FIELD(name)}; i.focus(); i.value = {value!r}; i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); i.blur(); }})()"""
check("a field per name, its usual value in grey", (p.ev(f"{FIELD('primary-color')}.placeholder") or "").startswith("#"), str(p.ev(f"{FIELD('primary-color')}.placeholder")))
p.ev(TYPE("primary-color", "#aa3377"))
check("a name typed is worn at once", wait(p, f"{TOKEN('--primary-color')} === '#aa3377'", 8), p.ev(TOKEN("--primary-color")))
# the other appearance: set, not worn until the page is switched
other = "light" if DARK else "dark"
p.ev(f"{OPTION('names/side', other)}.click()")
check("the other appearance's names", wait(p, f"{SECTION}.dataset.side === '{other}' && !!{N('names/side_hint')}", 8))
p.ev(TYPE("primary-color", "#33aa77"))
p.pump(0.6)
check("…are written, the page keeps its own", p.ev(TOKEN("--primary-color")) == "#aa3377" and "#33aa77" in (p.ev(f"({N('file/css')} || {{}}).innerText || ''") or ""))
p.ev(f"{OPTION('names/side', 'dark' if DARK else 'light')}.click()")
# diagrams and data colours: a picture of the page follows
p.ev(f"{OPTION('names/group', 'diagram')}.click()")
wait(p, f"!!{N('names/diagram-bg')}", 8)
p.ev(TYPE("diagram-bg", "#fff1e6"))
p.ev(f"{OPTION('names/group', 'data')}.click()")
wait(p, f"!!{N('names/data-blue')}", 8)
p.ev(TYPE("data-blue", "#7b2cbf"))
p.ev(TYPE("data-red", "12px"))
check("what is no colour is not taken", wait(p, f"!!{N('names/bad')}", 6))
check("four names set", wait(p, f"{SECTION}.dataset.set === '4'", 6), str(p.ev(f"{SECTION}.dataset.set")))
p.open("/app/#tab=diagrams&sample=road-luminaire", settle=8)
p.send("Page.reload")
PICTURE = "document.querySelector('[data-screen=\"diagrams\"] .ui-graphic-base svg')"
wait(p, f"!!{PICTURE}", 40)
GROUNDS = f"[...{PICTURE}.querySelectorAll('rect')].map(r => getComputedStyle(r).fill)"
check("the diagram's ground is the theme's", wait(p, f"{GROUNDS}.includes('rgb(255, 241, 230)')", 10) or DARK, str(p.ev(f"JSON.stringify({GROUNDS}.slice(0, 4))")))
p.open("/app/#tab=sensor&sensor=demo", settle=8)
p.send("Page.reload")
PICTURE = "document.querySelector('[data-screen=\"sensors\"] .ui-graphic-base svg')"
wait(p, f"!!{PICTURE}", 40)
MARKS = f"[...{PICTURE}.querySelectorAll('path, line, circle, polygon, rect')].map(e => getComputedStyle(e).stroke + ' ' + getComputedStyle(e).fill).join(' ')"
check("a blue area of a picture takes the data colour", "rgb(123, 44, 191)" in (p.ev(MARKS) or ""), (p.ev(MARKS) or "")[:300])
if SHOTS:
    p.shot("theme_editor_names.png")

# ---- an existing theme file, opened
OURS = browser.out("ours_theme.css")
with open(OURS, "w", encoding="utf-8") as f:
    f.write("""/* ours */
:root { --font-family: Georgia, serif; --radius-medium: 2px; --brand-gap: 4px; }
.theme-light { --primary-color: #0a7d4b; --background: #f1f6f3; }
.theme-dark { --primary-color: #4fd39a; --background: #0c1512; }
.header h1 { letter-spacing: 0.3em; }
""")
p.open("/app/#tab=theme&sample=road-luminaire", settle=8)
p.send("Page.reload")
wait(p, f"!!{N('open')}", 30)
doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{ROOT} [data-node=\"open\"] input[type=file]"})
p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(OURS)], "nodeId": node["nodeId"]})
check("the file's values are taken", wait(p, f"({N('opened')} || {{dataset: {{}}}}).dataset.taken === '6'", 10), str(p.ev(f"JSON.stringify(({N('opened')} || {{dataset: {{}}}}).dataset)")))
check("a name the theme does not have is said", "--brand-gap" in (p.ev(f"({N('opened_unknown')} || {{}}).innerText || ''") or ""))
check("it is worn at once", wait(p, f"{TOKEN('--primary-color')} === '{FOREST}'", 8), p.ev(TOKEN("--primary-color")))
check("its other rule is kept and worn", wait(p, "getComputedStyle(document.querySelector('.header h1')).letterSpacing !== 'normal'", 6))
css = p.ev(f"({N('file/css')} || {{}}).innerText || ''") or ""
check("…and written again", ".header h1 {" in css and "--radius-medium: 2px;" in css and "--brand-gap" not in css, css[:300])
p.ev(f"{N('file/reset')}.querySelector('[data-part]').click()")
check("back to the usual look", wait(p, f"{TOKEN('--primary-color')} === '{usual}'", 8), p.ev(TOKEN("--primary-color")))

# ---- the greatest detail: every name, what it is for, how texts read
p.ev(f"{OPTION('names/group', 'all')}.click()")
ALL = f"{N('names/values')}.querySelectorAll('input').length"
check("all names in one list", wait(p, f"{ALL} >= 80", 8), str(p.ev(ALL)))
check("each says what it is used for", "Corners of dialogs" in (p.ev(f"{N('names/radius-dialog')}.outerHTML") or ""), (p.ev(f"{N('names/radius-dialog')}.outerHTML") or "")[:300])
PALETTE = f"{N('names/palette')}"
check("the palette shows their values", wait(p, f"!!{PALETTE} && {PALETTE}.querySelectorAll('svg rect').length > 60", 8), str(p.ev(f"!!{PALETTE} && {PALETTE}.querySelectorAll('svg rect').length")))
SWATCH = f"getComputedStyle([...{PALETTE}.querySelectorAll('svg rect')][0]).fill"
check("…as the colours themselves", (p.ev(SWATCH) or "").startswith("rgb("), str(p.ev(SWATCH)))
p.ev(f"""(() => {{ const e = {N('names/find')}.querySelector('input'); e.focus(); e.value = 'dialog';
    e.dispatchEvent(new InputEvent('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); }})()""")
check("a search narrows the list", wait(p, f"{ALL} >= 2 && {ALL} <= 5", 8), str(p.ev(ALL)))
p.ev(f"""(() => {{ const e = {N('names/find')}.querySelector('input'); e.focus(); e.value = '';
    e.dispatchEvent(new InputEvent('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); }})()""")
p.ev(f"{N('contrasts')}.querySelector('[data-part=\"fold\"]').click()")
PAIRS = f"{N('contrasts/pairs')}"
check("how every text reads on its ground", wait(p, f"!!{PAIRS} && {PAIRS}.querySelectorAll('tbody tr').length === 16", 8), str(p.ev(f"!!{PAIRS} && {PAIRS}.querySelectorAll('tbody tr').length")))
low = p.ev(f"{PAIRS}.dataset.low")
p.ev(f"{OPTION('names/group', 'text')}.click()")
wait(p, f"!!{N('names/text-primary')}", 8)
ground = p.ev(TOKEN("--surface"))
p.ev(TYPE("text-primary", "#808080"))
check("a text made faint is found", wait(p, f"Number({PAIRS}.dataset.low) > Number('{low}')", 8), f"{low} -> " + str(p.ev(f"{PAIRS}.dataset.low")))
p.ev(TYPE("text-primary", ""))
if SHOTS:
    p.shot("theme_editor_detail.png")
check("the sample has a diagram that wears the theme", bool(p.ev(f"!!{N('sample/diagram')} && {N('sample/diagram')}.querySelectorAll('svg *').length > 20")))

# ---- the reports' look
p.ev(f"{N('report')}.querySelector('[data-part=\"fold\"]').click()")
wait(p, f"!!{N('report/style-accent')}", 8)
p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
    const click = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function () {
        if (!this.download) return click.call(this);
        const name = this.download;
        fetch(this.href).then(r => r.arrayBuffer()).then(b => {
            const u = new Uint8Array(b);
            window.__saved.push({name, head: String.fromCharCode(...u.slice(0, 4)), size: u.length, text: name.endsWith('.typ') ? new TextDecoder().decode(u) : ''});
        });
    }; })()""")
p.ev(f"""(() => {{ const e = {N('report/style-accent')}.querySelector('input'); e.focus(); e.value = '#0a7d4b';
    e.dispatchEvent(new InputEvent('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); }})()""")
check("a report colour is set", wait(p, f"{N('report')}.dataset.set === 'true'", 8))
p.ev(f"{N('report/save')}.querySelector('[data-part]').click()")
SAVED = lambda name: f"(window.__saved.find(f => f.name === '{name}') || null)"
check("report-style.typ is saved", wait(p, f"!!{SAVED('report-style.typ')}", 8))
text = p.ev(f"({SAVED('report-style.typ')} || {{}}).text") or ""
check("…with the colour, the rest as built in", '#let style-accent = rgb("#0a7d4b")' in text and "#let style-rule = luma(204)" in text and "#let report(" in text, text[:200])
p.ev(f"{N('report/try')}.querySelector('[data-part]').click()")
check("the sample report is a PDF", wait(p, f"!!{SAVED('sample_report.pdf')} && {SAVED('sample_report.pdf')}.head === '%PDF'", 60), str(p.ev("JSON.stringify(window.__saved.map(f => [f.name, f.head, f.size]))")))
p.ev(f"{N('report/reset')}.querySelector('[data-part]').click()")
check("the reports' look taken back", wait(p, f"{N('report')}.dataset.set === 'false'", 8))

errors = p.page_errors()
check("no errors on the page", not errors, "; ".join(errors)[:300])
p.close()
print(f"\n{'FAILED: ' + ', '.join(fails) if fails else 'all passed'}")
sys.exit(1 if fails else 0)
