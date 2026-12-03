"""Spectral weighting → "Compare sources" is the second view of the shared screen `weighting`
(eulumdat_app): up to six sources with one curve. The references, the luminaire, templates of
the demo project, files and typed spectra (kept in the project), filters in front of a source,
the baseline, the table's order, what is taken away (CSV, the charts as SVG and PNG, the PDF
report, the link), and the link that brings a comparison back.

    python3 crates/eulumdat-wasm/checks/weighting_compare.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
HERE = os.path.dirname(os.path.abspath(__file__))
LED = os.path.abspath(os.path.join(HERE, "..", "..", "eulumdat-app", "demo", "demo_led_3000k.spd"))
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


PAGE = ".weighting-page [data-screen=\"weighting\"]"
ALONE = "[data-screen=\"weighting\"]"
START = "/app/#tab=spectral&sample=demo-led-3000k&spectralview=weighting&wcmp=1"


class View:
    """The comparison on a page: its nodes by id, and what a user does with them."""

    def __init__(self, p, root=PAGE):
        self.p, self.root = p, root

    def n(self, node):
        return f"document.querySelector('{self.root} [data-node=\"{node}\"]')"

    def has(self, node):
        return self.p.ev(f"!!{self.n(node)}")

    def text(self, node):
        return self.p.ev(f"(({self.n(node)} || {{innerText: ''}}).innerText || '').trim()")

    def rows(self):
        """The sources: key, name, ratio (to the curve's reference), ratio to the baseline."""
        return self.p.ev(f"""[...document.querySelectorAll('{self.root} .wcmp-row')].map(r => ({{
            key: r.dataset.node.split('/').pop(), ratio: parseFloat(r.dataset.ratio), base: parseFloat(r.dataset.baselineRatio),
            shown: r.dataset.shown, name: (r.querySelector('[data-node$="/name"]') || {{innerText: ''}}).innerText.trim(),
            origin: (r.querySelector('[data-node$="/origin"]') || {{innerText: ''}}).innerText.trim(),
            missing: (r.querySelector('[data-node$="/missing"]') || {{innerText: ''}}).innerText.trim()}}))""")

    def row(self, key):
        return next((r for r in self.rows() if r["key"] == key), None)

    def table(self):
        return self.p.ev(f"[...{self.n('cmp/numbers')}.querySelectorAll('tbody tr')].map(r => [...r.querySelectorAll('td')].map(c => c.innerText.trim()))")

    def press(self, node, sel="[data-part=button]"):
        return self.p.ev(f"(() => {{ const n = {self.n(node)}; const e = n && n.querySelector('{sel}'); if (!e || e.disabled) return false; e.click(); return true; }})()")

    def choose(self, node, key):
        return self.p.ev(f"""(() => {{ const s = {self.n(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def type_in(self, node, text, sel="input"):
        return self.p.ev(f"""(() => {{ const e = {self.n(node)}.querySelector('{sel}'); if (!e) return false; e.focus();
            e.value = {json.dumps(text)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
            e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); return true; }})()""")

    def menu(self, node):
        """Open a menu button; its entries' keys."""
        self.press(node, "summary")
        self.p.pump(0.3)
        return self.p.ev(f"[...{self.n(node)}.querySelectorAll('[data-part=menu-item]')].map(e => e.dataset.key)")

    def add(self, entry):
        """An entry of the "Add a source" menu."""
        self.menu("cmp/add")
        return self.press("cmp/add", f"[data-part=menu-item][data-key=\"{entry}\"]")

    def file(self, node, path):
        doc = self.p.send("DOM.getDocument", {"depth": -1, "pierce": True})
        found = self.p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{self.root} [data-node=\"{node}\"] input[type=file]"})
        self.p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(path)], "nodeId": found["nodeId"]})

    def hash(self):
        return self.p.ev("decodeURIComponent(location.hash)")

    def link(self, key):
        """A key of the address bar (as the comparison wrote it)."""
        for pair in self.p.ev("location.hash").lstrip("#").split("&"):
            k, _, v = pair.partition("=")
            if k == key:
                return self.p.ev(f"decodeURIComponent({json.dumps(v)})")
        return None


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"weighting_compare_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.arrayBuffer()).then(b => {
                const bytes = new Uint8Array(b);
                window.__saved.push({name, size: bytes.length, head: String.fromCharCode(...bytes.slice(0, 8)),
                    text: bytes.length < 200000 ? new TextDecoder().decode(bytes) : ''});
            });
        }; })()""")


def saved(p, name, secs=15):
    wait(p, f"window.__saved.some(s => s.name === {json.dumps(name)})", secs)
    return p.ev(f"window.__saved.find(s => s.name === {json.dumps(name)}) || null")


def the_start():
    print("== it starts with illuminant A and the luminaire")
    p = browser.Page("wide", "en", viewport=(1400, 1500))
    p.open(START, settle=8)
    v = View(p)
    check("the comparison is the shared screen", wait(p, f"!!{v.n('cmp/numbers')} && document.querySelectorAll('{PAGE} .wcmp-row').length === 2", 30))
    check("the older view is gone", not p.ev("!!document.querySelector('.weighting-compare, .wcmp-table, .wcmp-add, .spectral-fullwidth')"))
    rows = v.rows()
    check("illuminant A is 1, the demo LED 0.68", abs(rows[0]["ratio"] - 1) < 1e-3 and abs(rows[1]["ratio"] - 0.68) < 0.01, str(rows))
    check("the luminaire by its name", rows[1]["name"].startswith("Luminaire: Demo LED") and rows[1]["origin"] == "loaded luminaire", rows[1]["name"])
    table = v.table()
    check("the table: a row each, ten columns", len(table) == 2 and len(table[0]) == 10 and table[0][1] == "1.00", str(table))
    check("the baseline's row is marked", p.ev(f"{v.n('cmp/numbers')}.querySelectorAll('tbody tr.ui-tone-accent').length") == 1)
    check("two charts", wait(p, f"!!{v.n('cmp/spectra/chart')}.querySelector('.ui-graphic-base svg') && !!{v.n('cmp/weighted/chart')}.querySelector('.ui-graphic-base svg')", 8))
    check("the address bar carries the comparison", wait(p, "location.hash.includes('wcmp=1') && location.hash.includes('wsrc=')", 6)
          and v.link("wsrc") == "a,lum" and v.link("wcurve") == "ppix" and v.link("wbb") == "2700", v.hash())
    shot(p, "start")

    # ---- sources come and go
    keys = v.menu("cmp/add")
    check("the menu of sources: references, the luminaire, the demo project's templates", keys[:3] == ["a", "bb", "lum"] and "tpl:demo-led-3000k" in keys
          and p.ev(f"{v.n('cmp/add')}.querySelector('details').open") is True, str(keys))
    check("under their groups' names", p.ev(f"[...{v.n('cmp/add')}.querySelectorAll('.ui-menu-group')].map(e => e.innerText.trim())")
          == ["Built-in references", "Loaded luminaire", "Templates with a spectrum"], str(p.ev(f"[...{v.n('cmp/add')}.querySelectorAll('.ui-menu-group')].map(e => e.innerText.trim())")))
    v.press("cmp/add", "summary")
    v.add("bb")
    check("a blackbody: its temperature can be set", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 3 && !!{v.n('cmp/kelvin')}", 6))
    before = v.row("s2")["ratio"]
    p.ev(f"""(() => {{ const s = {v.n('cmp/kelvin')}.querySelector('input[type=range]'); s.value = 2400;
        s.dispatchEvent(new InputEvent('input', {{bubbles: true}})); s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("a cooler blackbody: less of the dose", wait(p, f"{json.dumps(before)} > 0 && (document.querySelector('{PAGE} [data-node=\"cmp/sources/s2\"]') || {{dataset: {{}}}}).dataset.ratio < {before - 0.02}", 6)
          and "2400 K" in v.row("s2")["name"] and v.link("wbb") == "2400", str(v.row("s2")))
    v.add("tpl:demo-led-3000k")
    check("a template is a source", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 4", 6) and v.row("s3")["origin"] == "template"
          and abs(v.row("s3")["ratio"] - 0.68) < 0.01, str(v.rows()))
    check("the link names them all", v.link("wsrc") == "a,lum,bb,tpl:demo-led-3000k", str(v.link("wsrc")))
    v.press("cmp/sources/s3/remove")
    check("removed", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 3", 6))

    # ---- shown or not, the baseline
    v.press("cmp/sources/s2/show", "[data-part=option]")
    check("hidden: out of the charts, still in the table", wait(p, f"{v.n('cmp/sources/s2')}.dataset.shown === 'false'", 4) and len(v.table()) == 3)
    v.press("cmp/sources/s2/show", "[data-part=option]")
    v.choose("cmp/baseline", "s1")
    check("another baseline: every row against it", wait(p, f"Math.abs(parseFloat({v.n('cmp/sources/s1')}.dataset.baselineRatio) - 1) < 1e-3", 6)
          and abs(v.row("s0")["base"] - 1 / 0.68) < 0.03 and v.link("wbase") == "1", str(v.rows()))
    v.choose("cmp/baseline", "s0")

    # ---- the table's order
    order = lambda: [r[0] for r in v.table()]
    names = order()
    p.ev(f"{v.n('cmp/numbers')}.querySelector('[data-part=sort][data-key=ratio]').click()")
    check("sorted by a number: largest first", wait(p, f"JSON.stringify([...{v.n('cmp/numbers')}.querySelectorAll('tbody tr td:nth-child(2)')].map(c => c.innerText.trim())) === JSON.stringify(['1.00', '0.83', '0.68'])", 6)
          or [float(r[1]) for r in v.table()] == sorted([float(r[1]) for r in v.table()], reverse=True), str(v.table()))
    p.ev(f"{v.n('cmp/numbers')}.querySelector('[data-part=sort][data-key=ratio]').click()")
    check("again: the other way", wait(p, f"(() => {{ const c = [...{v.n('cmp/numbers')}.querySelectorAll('tbody tr td:nth-child(2)')].map(c => parseFloat(c.innerText)); return c[0] < c[1] && c[1] < c[2]; }})()", 6), str(v.table()))
    p.ev(f"{v.n('cmp/numbers')}.querySelector('[data-part=sort][data-key=source]').click()")
    check("by name: A to Z", wait(p, f"(() => {{ const c = [...{v.n('cmp/numbers')}.querySelectorAll('tbody tr td:first-child')].map(c => c.innerText.trim().toLowerCase()); return c.join('|') === [...c].sort().join('|'); }})()", 6), str(order()))
    check("the sources themselves stay in their order", [r["name"] for r in v.rows()] == names, str([r["name"] for r in v.rows()]))

    # ---- what is taken away
    catch_downloads(p)
    v.press("cmp/csv")
    csv = saved(p, "weighting_comparison_ppix.csv")
    check("the table as CSV, in the order shown", bool(csv) and len(csv["text"].strip().split("\n")) == 4 and csv["text"].startswith("source,origin,value,quantity,")
          and "ratio_to_illuminant_a" in csv["text"], str(csv)[:200])
    v.press("cmp/spectra/svg")
    svg = saved(p, "weighting_spectra_ppix.svg")
    check("a chart as SVG: on white", bool(svg) and svg["text"].startswith("<svg") and 'fill="#ffffff"' in svg["text"], str(svg)[:160])
    v.press("cmp/weighted/png")
    png = saved(p, "weighting_weighted_ppix.png")
    check("a chart as PNG: the picture drawn", bool(png) and png["head"][1:4] == "PNG" and png["size"] > 8000, str(png)[:160] if png else "nothing saved")
    p.ev(f"""(() => {{ window.__busy = []; const n = {v.n('cmp/report')};
        new MutationObserver(() => {{ const b = n.querySelector('button'); if (b && b.disabled) window.__busy.push(b.innerText.trim()); }})
            .observe(n, {{subtree: true, attributes: true, childList: true, characterData: true}}); }})()""")
    v.press("cmp/report")
    pdf = saved(p, "weighting_comparison_ppix.pdf", 120)
    check("the report is a PDF", bool(pdf) and pdf["head"].startswith("%PDF") and pdf["size"] > 30000, str(pdf)[:120] if pdf else "nothing saved")
    check("while it was made the button waited", len(p.ev("window.__busy") or []) > 0)
    p.ev("navigator.clipboard.writeText = t => { window.__copied = t; return Promise.resolve(); }")
    v.press("cmp/share")
    check("the link is the page's address", wait(p, "(window.__copied || '').includes('wcmp=1') && window.__copied.startsWith(location.origin)", 4) and v.has("cmp/status"),
          str(p.ev("window.__copied")))

    # ---- the curve, the observer
    v.choose("cmp/curve", "builtin:melanopic")
    check("another curve: against D65", wait(p, f"{v.n('cmp/numbers')}.querySelector('thead th:nth-child(2)').innerText.includes('D65')", 6) and v.link("wcurve") == "melanopic",
          v.text("cmp/numbers")[:80])
    v.choose("cmp/curve", "builtin:ppix")
    wait(p, f"Math.abs(parseFloat({v.n('cmp/sources/s1')}.dataset.ratio) - 0.68) < 0.01", 6)
    before = v.row("s1")["ratio"]
    p.ev("""(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => /10°/.test(o.text)));
        s.value = [...s.options].find(o => /10°/.test(o.text)).value; s.dispatchEvent(new Event('change', {bubbles: true})); })()""")
    check("the 10° observer: another dose per lux", wait(p, f"Math.abs(parseFloat({v.n('cmp/sources/s1')}.dataset.ratio) - {before}) > 1e-4", 6), f"{before} → {v.row('s1')['ratio']}")
    p.ev("""(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => /10°/.test(o.text)));
        s.value = [...s.options].find(o => /2°/.test(o.text)).value; s.dispatchEvent(new Event('change', {bubbles: true})); })()""")

    # ---- one source and back: the comparison is as it was
    v.press("mode", "[data-part=option][data-key=one]")
    check("one source: its own view and link", wait(p, f"!!{v.n('dose')} && !{v.n('cmp/numbers')} && location.hash.includes('weighting=ppix') && !location.hash.includes('wsrc=')", 6), v.hash())
    v.press("mode", "[data-part=option][data-key=compare]")
    check("back: the same sources", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 3", 6) and v.link("wsrc") == "a,lum,bb", str(v.link("wsrc")))
    # ---- another view of the tab and back: the comparison was kept
    spectral = lambda key: p.ev(f"(() => {{ const e = document.querySelector('.spectral-page [data-node=\"view\"] [data-part=option][data-key=\"{key}\"]'); if (!e) return false; e.click(); return true; }})()")
    spectral("spd")
    check("the spectrum's view: no weighting, none of its keys in the address", wait(p, "!document.querySelector('.weighting-page') && !location.hash.includes('wsrc=') && !location.hash.includes('wcmp=')", 6), v.hash())
    spectral("weighting")
    check("back at the weighting: the comparison as it was left", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 3", 8)
          and wait(p, "location.hash.includes('wsrc=')", 4) and v.link("wsrc") == "a,lum,bb" and v.link("wbb") == "2400", v.hash())
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def filters():
    print("== a filter in front of a source")
    p = browser.Page("wide", "en", viewport=(1400, 1500))
    p.open(START, settle=8)
    v = View(p)
    wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 2", 30)
    v.press("cmp/sources/s0/filter")
    check("the filter dialog", wait(p, f"!!{v.n('cmp/filter/kind')}", 4) and "illuminant A" in v.text("cmp/filter"), v.text("cmp/filter")[:80])
    shot(p, "filter")
    v.choose("cmp/filter/kind", "orange")
    v.press("cmp/filter", "[data-part=action][data-key=apply]")
    check("an ideal orange filter", wait(p, f"!{v.n('cmp/filter')} && {v.n('cmp/sources/s0')}.dataset.ratio < 0.4", 6) and "Orange filter" in v.row("s0")["name"]
          and v.link("wsrc") == "a~ideal:lp550,lum", str(v.row("s0")))
    v.press("cmp/sources/s0/unfilter")
    check("taken off again", wait(p, f"Math.abs({v.n('cmp/sources/s0')}.dataset.ratio - 1) < 1e-3", 6) and v.link("wsrc") == "a,lum")
    # own edges
    v.press("cmp/sources/s0/filter")
    wait(p, f"!!{v.n('cmp/filter/kind')}", 4)
    v.choose("cmp/filter/kind", "lp")
    wait(p, f"!!{v.n('cmp/filter/cut')}", 4)
    v.type_in("cmp/filter/cut", "530")
    v.press("cmp/filter", "[data-part=action][data-key=apply]")
    check("a long-pass with its own cut-off", wait(p, f"!{v.n('cmp/filter')}", 6) and v.link("wsrc") == "a~ideal:lp530,lum", str(v.link("wsrc")))
    # a measured filter: typed, with a bad line first
    v.press("cmp/sources/s1/filter")
    wait(p, f"!!{v.n('cmp/filter/kind')}", 4)
    v.choose("cmp/filter/kind", "measured")
    wait(p, f"!!{v.n('cmp/filter/text')}", 4)
    v.type_in("cmp/filter/text", "400 0\n500 abc\n600 0.9\n", "textarea")
    check("a bad line is named, apply waits", wait(p, f"!!{v.n('cmp/filter/text')}.querySelector('.ui-remark[data-line=\"2\"]')", 6)
          and p.ev(f"{v.n('cmp/filter')}.querySelector('[data-part=action][data-key=apply]').disabled") is True)
    v.type_in("cmp/filter/name", "my gel")
    v.type_in("cmp/filter/text", "380 0\n500 10\n600 90\n780 90\n", "textarea")
    check("read as percent", wait(p, f"!!{v.n('cmp/filter/read')} && !{v.n('cmp/filter')}.querySelector('[data-part=action][data-key=apply]').disabled", 6)
          and "percent" in v.text("cmp/filter/read"), v.text("cmp/filter/read"))
    before = v.row("s1")["ratio"]
    v.press("cmp/filter", "[data-part=action][data-key=apply]")
    check("the luminaire behind the measured filter", wait(p, f"!{v.n('cmp/filter')} && {v.n('cmp/sources/s1')}.dataset.ratio < {before - 0.05}", 6)
          and "behind my gel" in v.row("s1")["name"] and v.link("wsrc") == "a~ideal:lp530,lum~my%20gel", str(v.link("wsrc")))
    # a filter from a file, in place of it
    v.press("cmp/sources/s1/unfilter")
    v.press("cmp/sources/s1/filter")
    wait(p, f"!!{v.n('cmp/filter/file')}", 4)
    path = browser.out("gel 105.txt")
    open(path, "w").write("380;0\n480;2\n520;50\n560;88\n780;90\n")
    v.file("cmp/filter/file", path)
    check("a filter file fills the dialog", wait(p, f"!!{v.n('cmp/filter/read')} && ({v.n('cmp/filter/name')}.querySelector('input') || {{}}).value === 'gel 105.txt'", 8))
    v.press("cmp/filter", "[data-part=action][data-key=apply]")
    check("applied", wait(p, f"!{v.n('cmp/filter')}", 6) and v.link("wsrc") == "a~ideal:lp530,lum~gel%20105.txt", str(v.link("wsrc")))

    # ---- the link brings it back: the ideal filter at once, the measured one to load
    pairs = lambda: sorted(p.ev("location.hash").lstrip("#").split("&"))
    link = pairs()
    p.send("Page.reload", {})
    p.pump(6)
    v = View(p)
    check("after a reload the comparison is back", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 2", 30) and "long-pass 530" in v.row("s0")["name"], str(v.rows()))
    check("the measured filter waits for its file", v.row("s1")["missing"] == "Load filter gel 105.txt" and v.has("cmp/sources/s1/filter"), str(v.row("s1")))
    v.press("cmp/sources/s1/filter")
    check("its dialog opens on the file to load", wait(p, f"!!{v.n('cmp/filter/file')} && ({v.n('cmp/filter/name')}.querySelector('input') || {{}}).value === 'gel 105.txt'", 6))
    v.file("cmp/filter/file", path)
    wait(p, f"!!{v.n('cmp/filter/read')}", 8)
    v.press("cmp/filter", "[data-part=action][data-key=apply]")
    check("loaded: the row has its number again", wait(p, f"!{v.n('cmp/filter')} && {v.n('cmp/sources/s1')}.dataset.ratio > 0", 6) and not v.row("s1")["missing"], str(v.row("s1")))
    check("the address says the same", pairs() == link, f"{link} → {pairs()}")
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def typed_and_files():
    print("== a spectrum typed in, files")
    p = browser.Page("wide", "en", viewport=(1400, 1500))
    p.open(START, settle=8)
    v = View(p)
    wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 2", 30)
    v.press("cmp/type")
    check("the dialog to type a spectrum", wait(p, f"!!{v.n('cmp/typed/text')}", 4)
          and p.ev(f"{v.n('cmp/typed')}.querySelector('[data-part=action][data-key=add]').disabled") is True)
    v.type_in("cmp/typed/text", "400 1\nx y\n", "textarea")
    check("a bad line is named", wait(p, f"!!{v.n('cmp/typed/text')}.querySelector('.ui-remark[data-line=\"2\"]')", 6))
    v.type_in("cmp/typed/name", "amber")
    v.type_in("cmp/typed/text", "560 0\n590 1\n620 0\n", "textarea")
    check("ready to add, and to keep in the project", wait(p, f"!{v.n('cmp/typed')}.querySelector('[data-part=action][data-key=add]').disabled", 6)
          and "keep in the project" in v.text("cmp/typed"), v.text("cmp/typed")[-80:])
    shot(p, "typed")
    v.press("cmp/typed", "[data-part=action][data-key=add]")
    check("it is a source", wait(p, f"!{v.n('cmp/typed')} && document.querySelectorAll('{PAGE} .wcmp-row').length === 3", 8) and 0 < v.row("s2")["ratio"] < 0.3, str(v.rows()))
    check("kept as a file of a project: custom", wait(p, f"({v.n('cmp/sources/s2/origin')} || {{innerText: ''}}).innerText.trim() === 'custom'", 8)
          and (v.link("wsrc") or "").startswith("a,lum,item:") and (v.link("wsrc") or "").endswith(":amber.spd"), str(v.link("wsrc")))
    typed = v.row("s2")["ratio"]
    # a file with a spectrum, and one without
    v.file("cmp/file", LED)
    check("a spectrum file is a source of this session", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 4", 8) and v.row("s3")["origin"] == "file demo_led_3000k.spd"
          and abs(v.row("s3")["ratio"] - 0.68) < 0.01, str(v.rows()))
    notes = browser.out("notes.txt")
    open(notes, "w").write("hello\n")
    v.file("cmp/file", notes)
    check("a file without a spectrum is said to hold none", wait(p, f"!!{v.n('cmp/not_spectrum')}", 6) and "notes.txt" in v.text("cmp/not_spectrum"))

    # ---- after a reload: the project's file is found, the session's file is to be loaded
    p.send("Page.reload", {})
    p.pump(6)
    v = View(p)
    check("after a reload", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 4", 30))
    check("the typed spectrum comes from the project", wait(p, f"Math.abs(parseFloat({v.n('cmp/sources/s2')}.dataset.ratio) - {typed}) < 1e-3", 10) and v.row("s2")["origin"] == "custom", str(v.row("s2")))
    check("the file waits to be loaded", v.row("s3")["missing"] == "Load file demo_led_3000k.spd" and v.has("cmp/sources/s3/load"), str(v.row("s3")))
    v.file("cmp/sources/s3/load", LED)
    check("loaded: its row is back", wait(p, f"parseFloat({v.n('cmp/sources/s3')}.dataset.ratio) > 0.6", 8) and not v.row("s3")["missing"], str(v.row("s3")))
    # (the project is no demo: its own files are offered, the templates are not, a template's row still reads)
    keys = v.menu("cmp/add")
    check("the project's spectra are offered, not the templates", any(k.startswith("item:") for k in keys) and not any(k.startswith("tpl:") for k in keys), str(keys))
    v.press("cmp/add", "summary")

    # ---- six at most
    for _ in range(3):
        v.add("a")
        p.pump(0.4)
    check("six sources at most", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 6 && !!{v.n('cmp/max')}", 6)
          and p.ev(f"{v.n('cmp/add')}.querySelector('details').classList.contains('is-off')") is True
          and p.ev(f"{v.n('cmp/type')}.querySelector('[data-part=button]').disabled") is True)
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def links():
    print("== links")
    p = browser.Page("wide", "de", viewport=(1400, 1500))
    p.open("/app/#tab=spectral&sample=demo-led-3000k&spectralview=weighting&wcmp=1&wcurve=melanopic&wsrc=a,a~ideal:lp500,tpl:demo-led-3000k,bb&wbase=1&wbb=2400", settle=8)
    v = View(p)
    check("a link's comparison", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 4", 30), str(v.rows()))
    rows = v.rows()
    check("its sources, its baseline, its curve", abs(rows[1]["base"] - 1) < 1e-3 and rows[2]["ratio"] > 0 and "2400 K" in rows[3]["name"]
          and p.ev(f"({v.n('cmp/curve')}.querySelector('select') || {{}}).value") == "builtin:melanopic", str(rows))
    check("in German", "Glühlampe" in rows[0]["name"] or "Normlichtart A" in rows[0]["name"], rows[0]["name"])
    check("the address stays as it came", v.link("wsrc") == "a,a~ideal:lp500,tpl:demo-led-3000k,bb" and v.link("wbase") == "1", v.hash())
    p.close()
    # an older link: the blackbody behind an ideal long-pass
    p = browser.Page("wide", "en", viewport=(1400, 1500))
    p.open("/app/#tab=spectral&sample=demo-led-3000k&spectralview=weighting&wcmp=1&wcurve=ppix&wsrc=a,bblp&wcut=530&wbb=2700", settle=8)
    v = View(p)
    check("an older link's filtered blackbody", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 2", 30) and "long-pass 530" in v.row("s1")["name"], str(v.rows()))
    check("written the new way", wait(p, "location.hash.includes('wsrc=') && !location.hash.includes('wcut=')", 6) and v.link("wsrc") == "a,bb~ideal:lp530", v.hash())
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()
    # without a measured spectrum: the incandescent lamp behind a yellow filter
    p = browser.Page("wide", "en", viewport=(1400, 1500))
    p.open("/app/#tab=spectral&sample=fluorescent-luminaire&spectralview=weighting&wcmp=1", settle=8)
    v = View(p)
    check("without a measured spectrum: A and the filtered blackbody", wait(p, f"document.querySelectorAll('{PAGE} .wcmp-row').length === 2", 30)
          and abs(v.row("s1")["ratio"] - 0.4114) < 2e-3 and v.link("wsrc") == "a,bb~ideal:lp500", str(v.rows()))
    p.close()


def alone():
    print("== by itself")
    for q in ["", "&wire=1"]:
        tag = "alone" + (" (through JSON)" if q else "")
        p = browser.Page("wide", "en", viewport=(1400, 1300))
        p.open(f"/app/?screen=weighting{q}#wcmp=1", settle=4)
        v = View(p, ALONE)
        check(f"{tag}: the comparison without a luminaire", wait(p, f"document.querySelectorAll('{ALONE} .wcmp-row').length === 2", 30) and abs(v.row("s1")["ratio"] - 0.4114) < 2e-3, str(v.rows()))
        v.add("tpl:demo-led-3000k")
        check(f"{tag}: the app's own sample is a source", wait(p, f"document.querySelectorAll('{ALONE} .wcmp-row').length === 3", 6) and abs(v.row("s2")["ratio"] - 0.68) < 0.01, str(v.rows()))
        v.press("cmp/type")
        check(f"{tag}: a typed spectrum is only added", wait(p, f"!!{v.n('cmp/typed')}", 4) and "keep in the project" not in v.text("cmp/typed"))
        v.press("cmp/typed", "[data-part=action][data-key=cancel]")
        check(f"{tag}: cancelled", wait(p, f"!{v.n('cmp/typed')}", 4))
        errors = p.page_errors()
        check(f"{tag}: no errors", not errors, str(errors[:3]))
        p.close()


the_start()
filters()
typed_and_files()
links()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
