"""The GLDF editor in the web editor (BIM → GLDF editor): gldf.icu's editor
(gldf-rs-editor) as a shared screen. A product made from the luminaire in
work, edited on its pages, saved as a .gldf; "Open in Candelabra" shows a
photometry of the product in the editor; the document stays when the tab
is left and shown again.

    python3 crates/eulumdat-wasm/checks/gldf_editor.py [--shots]
"""
import json, os, sys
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


ROOT = '[data-screen="gldf"]'
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
FACT = lambda node, key: f"(({N(node)} || {{dataset: {{}}}}).dataset['{key}'] || '')"


def press(p, node):
    return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('[data-part]'); if (!e) return false; e.click(); return true; }})()")


def type_in(p, node, text):
    return p.ev(f"""(() => {{ const n = {N(node)}; const e = n && n.querySelector('input, textarea'); if (!e) return false; e.focus();
        e.value = {json.dumps(text)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
        e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); return true; }})()""")


def page(p, key):
    """A page of the editor by its tab."""
    return p.ev(f"""(() => {{ const t = {N('page')}; const b = t && t.querySelector('[data-part=option][data-key="{key}"], [data-key="{key}"]');
        if (!b) return false; b.click(); return true; }})()""")


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.arrayBuffer()).then(b => {
                const u = new Uint8Array(b);
                window.__saved.push({name, head: String.fromCharCode(u[0], u[1]), size: u.length});
            });
        }; })()""")


p = browser.Page("wide", "en", viewport=(1300, 900))
p.open("/app/#tab=gldf&sample=road-luminaire", settle=8)
check("the GLDF editor is the BIM group's second tab", wait(p, f"!!document.querySelector('.gldf-tab {ROOT}')", 30))
check("nothing open yet", wait(p, f"!!{N('nothing')}", 10))
catch_downloads(p)

press(p, "new_from")
check("a product from the luminaire in work", wait(p, f"!!{N('page')}", 10))
check("its photometry", p.ev(FACT("page/photometries", "n")) == "1", p.ev(FACT("page/photometries", "n")))
check("one variant", p.ev(FACT("page/variants", "n")) == "1")

# the header: the author
page(p, "header")
check("the header page", wait(p, f"!!{N('page/author')}", 10))
type_in(p, "page/author", "Ada")
p.pump(0.5)
check("the author kept", p.ev(f"{N('page/author')}.querySelector('input').value") == "Ada")

# a variant more
page(p, "variants")
check("the variants page", wait(p, f"!!{N('page/new_name')}", 10))
type_in(p, "page/new_name", "Second")
p.pump(0.4)
press(p, "page/add")
check("a second variant", wait(p, f"({FACT('page/list', 'variants')}) === '2'", 10), p.ev(FACT("page/list", "variants")))

# saved as a .gldf (a zip)
press(p, "save")
check("Save gives a .gldf", wait(p, "window.__saved.length > 0", 15))
saved = json.loads(p.ev("JSON.stringify(window.__saved)") or "[]")
first = saved[0] if saved else {}
check("a zip of some size", first.get("name", "").endswith(".gldf") and first.get("head") == "PK" and first.get("size", 0) > 1000, first)

if SHOTS:
    p.shot("gldf_editor.png")

# the photometry shown in the editor
page(p, "photometry")
check("the photometry page", wait(p, f"!!{N('page/list')}", 10))
p.ev(f"""(() => {{ const b = [...document.querySelectorAll('{ROOT} [data-node$="/open_in_app"] [data-part]')][0]; if (b) b.click(); }})()""")
check("Open in Candelabra shows the diagrams",
      wait(p, "[...document.querySelectorAll('button.tab.active')].some(b => /Diagram|2D/i.test(b.innerText))", 10))

# back to the GLDF editor: the document as it was
p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'BIM')?.click()")
p.pump(0.5)
p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.includes('GLDF'))?.click()")
check("the editor is back", wait(p, f"!!{N('page')}", 10))
page(p, "overview")
check("with both variants", wait(p, f"({FACT('page/variants', 'n')}) === '2'", 10), p.ev(FACT("page/variants", "n")))

# the pages gldf.icu has besides
page(p, "viewer")
# (a light distribution: one of ten diagrams, the polar first)
check("the File Viewer shows a file", wait(p, f"!!{N('page/file')} && !!document.querySelector('{ROOT} [data-node=\"page/diagram/svg\"] svg')", 10))
page(p, "linkage")
check("the Linkage page lists what refers to what", wait(p, f"!!{N('page/links')} && {N('page/links')}.querySelectorAll('tbody tr').length > 3", 10))
page(p, "statistics")
check("the Statistics page", wait(p, f"({FACT('page/variants', 'n')}) === '2'", 10), p.ev(FACT("page/variants", "n")))
page(p, "controlgear")
press(p, "page/add")
check("a control gear added", wait(p, f"({FACT('page/list', 'gears')}) === '1'", 10), p.ev(FACT("page/list", "gears")))
page(p, "raw")
check("the raw model", wait(p, f"!!{N('page/text')} && {N('page/text')}.innerText.length > 200", 10))
page(p, "export")
check("the Export page with the DIALux check", wait(p, f"!!{N('page/dialux_check')}", 10))
# the builder, and back
press(p, "builder")
check("the builder", wait(p, f"!!{N('b_header')} && !!{N('b_photometry/photometry_file')}", 10))
press(p, "cancel")
check("back from the builder", wait(p, f"!!{N('page')}", 10))

# a variant in 3D: gldf-rs-app's panel in its own tab, the same document
# (no page load), the variant it was sent with
page(p, "variants")
check("the variants page again", wait(p, f"!!{N('page/new_name')}", 10))
p.ev(f"""(() => {{ const b = [...document.querySelectorAll('{ROOT} [data-node$="/in_3d"] [data-part]')][1]; if (b) b.click(); }})()""")
P3 = '[data-screen="gldf-3d-panel"]'
check("the 3D variant tab", wait(p, f"!!document.querySelector('{P3} [data-node=\"file\"]')", 10),
      p.ev("[...document.querySelectorAll('button.tab.active')].map(b => b.innerText).join(' | ')"))
check("on the second variant", wait(p, f"document.querySelector('{P3} .gldf-3d-variant select')?.value === '1'", 10),
      p.ev(f"document.querySelector('{P3} .gldf-3d-variant select')?.value"))
p.ev(f"""(() => {{ const b = document.querySelector('{P3} [data-node="editor"] [data-part]') || document.querySelector('{P3} [data-node="editor"]'); if (b) b.click(); }})()""")
check("back in the GLDF editor, both variants", wait(p, f"({FACT('page/list', 'variants')}) === '2' || ({FACT('page/variants', 'n')}) === '2'", 10))
# l3d-rs's L3D editor in its own tab
p.ev("[...document.querySelectorAll('button.tab')].find(b => /L3D/.test(b.innerText))?.click()")
check("the L3D editor tab", wait(p, "!!document.querySelector('[data-screen=\"l3d\"] [data-node=\"open\"]')", 10))

print("\n" + ("all good" if not fails else f"{len(fails)} FAILED: {fails}"))
sys.exit(1 if fails else 0)
