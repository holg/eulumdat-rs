"""Spectral weighting of one source is the shared screen `weighting` (eulumdat_app), shown in the
Spectral tab below the chooser: built-in curves, a curve typed in (with remarks on bad lines),
curves saved in this browser (long ones too), a curve file, the PDF report, the photometric
observer of the page's header; the older "Compare sources" view behind the screen's switch;
the preset in the address bar.

    python3 crates/eulumdat-wasm/checks/weighting.py [--shots]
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


PAGE = ".weighting-page [data-screen=\"weighting\"]"
ALONE = "[data-screen=\"weighting\"]"
MINE = "# name: mine\n380 0\n400 0.5\n450 1\n500 0.5\n600 0.2\n700 0\n"


def tools(root):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, textarea, input') || {{value: null}}).value"
    RATIO = f"parseFloat(({N('dose')} || {{dataset: {{}}}}).dataset.ratio || 'NaN')"
    return N, TEXT, VALUE, RATIO


def actions(p, N):
    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    def type_in(node, text, sel="input"):
        return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('{sel}'); if (!e) return false; e.focus();
            e.value = {json.dumps(text)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
            e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); return true; }})()""")

    return click, choose, type_in


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"weighting_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => window.__saved.push({name, size: b.size}));
        }; })()""")


def the_screen(p, root, label):
    """What the screen does wherever it is shown, on a luminaire with the demo LED's spectrum."""
    N, TEXT, VALUE, RATIO = tools(root)
    click, choose, type_in = actions(p, N)
    check(f"{label}: protoporphyrin IX first", p.ev(VALUE("curve")) == "builtin:ppix", str(p.ev(VALUE("curve"))))
    ratio = p.ev(RATIO)
    check(f"{label}: the demo LED against incandescent light", abs(ratio - 0.68) < 0.02 and "0.68" in p.ev(TEXT("dose")), str(ratio))
    check(f"{label}: where the curve comes from", "Sernicola" in p.ev(TEXT("meta")) and "absorption" in p.ev(TEXT("info")), p.ev(TEXT("info")))
    shares = [float(p.ev(f"{N('bands')}.dataset.{k}")) for k in ("short", "mid", "long")]
    check(f"{label}: where the dose comes from", abs(sum(shares) - 1) < 1e-3 and "450" in p.ev(TEXT("bands")), str(shares))
    chart = p.ev(f"({N('chart')}.querySelector('.ui-graphic-base svg') || {{outerHTML: ''}}).outerHTML")
    check(f"{label}: spectrum, curve and their product", chart.startswith("<svg") and "Weighting curve" in chart)
    check(f"{label}: the editor holds the curve", "# id: ppix" in (p.ev(VALUE("edit/editor")) or ""))

    # another built-in curve: against D65, an α-opic DER
    choose("curve", "builtin:melanopic")
    check(f"{label}: the melanopic curve: its DER", wait(p, f"parseFloat({N('dose')}.dataset.referenceRatio) > 0.3 && parseFloat({N('dose')}.dataset.referenceRatio) < 0.6", 6)
          and "D65" in p.ev(TEXT("info")), p.ev(TEXT("dose")))

    # a curve typed in
    type_in("edit/editor", MINE, "textarea")
    check(f"{label}: a curve typed in is the one in work", wait(p, f"{VALUE('curve')} === 'editor' && !!{N('edit/points')}", 6), str(p.ev(VALUE("curve"))))
    good = p.ev(RATIO)
    type_in("edit/editor", "380 0\n400 abc\n450 1\n500 0.5\n600 0.2\n700 0\n", "textarea")
    check(f"{label}: a bad line is named at the editor", wait(p, f"!!{N('edit/editor')}.querySelector('.ui-remark[data-line=\"2\"]') && !!{N('edit/errors')}", 6),
          p.ev(TEXT("edit/editor")))
    check(f"{label}: the last good result stays", p.ev(RATIO) == good and p.ev(f"{N('edit/save')}.querySelector('[data-part]').disabled") is True, str(p.ev(RATIO)))
    type_in("edit/editor", MINE, "textarea")
    wait(p, f"!{N('edit/errors')}", 6)

    # saved in this browser, and deleted
    type_in("edit/name", "mine")
    click("edit/save")
    check(f"{label}: saved under its name", wait(p, f"{VALUE('curve')} === 'saved:mine' && !!{N('edit/delete')}", 6) and "Saved" in p.ev(TEXT("edit/status")),
          str(p.ev(VALUE("curve"))))
    check(f"{label}: kept in this browser", "mine" in (p.ev("localStorage.getItem('eulumdat_weighting_curves')") or ""))
    # the copy button gives the curve as text
    p.ev("navigator.clipboard.writeText = t => { window.__copied = t; return Promise.resolve(); }")
    click("edit/copy")
    check(f"{label}: the curve is copied as text", wait(p, "(window.__copied || '').includes('450')", 4))
    return good


def editor():
    print("== the Spectral tab's weighting view")
    p = browser.Page("wide", "en", viewport=(1400, 1300))
    p.open("/app/#tab=spectral&sample=demo-led-3000k&spectralview=weighting", settle=8)
    N, TEXT, VALUE, RATIO = tools(PAGE)
    click, choose, type_in = actions(p, N)
    check("one source is the shared screen", wait(p, f"!!{N('dose')} && !!{N('chart')}", 30))
    check("the older view is gone", not p.ev("!!document.querySelector('.weighting-root, .weighting-view, textarea.weighting-editor')"))
    check("the address bar names the preset", wait(p, "location.hash.includes('weighting=ppix') && location.hash.includes('spectralview=weighting')", 6), p.ev("location.hash"))
    shot(p, "ppix")
    good = the_screen(p, PAGE, "editor")

    # the report
    choose("curve", "builtin:ppix")
    wait(p, f"Math.abs({RATIO} - 0.68) < 0.02", 6)
    catch_downloads(p)
    p.ev(f"""(() => {{ window.__busy = []; const n = {N('report')};
        new MutationObserver(() => {{ const b = n.querySelector('button'); if (b && b.disabled) window.__busy.push(b.innerText.trim()); }})
            .observe(n, {{subtree: true, attributes: true, childList: true, characterData: true}}); }})()""")
    click("report")
    check("the report is a PDF named after the curve", wait(p, "window.__saved.length === 1 && window.__saved[0].name === 'spectral_weighting_ppix.pdf' && window.__saved[0].size > 20000", 120),
          p.ev("JSON.stringify(window.__saved)"))
    check("while it was made the button waited", len(p.ev("window.__busy") or []) > 0, str(p.ev("window.__busy")))

    # the photometric observer of the page's header
    v2 = p.ev(RATIO)
    p.ev("""(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => /10°/.test(o.text)));
        s.value = [...s.options].find(o => /10°/.test(o.text)).value; s.dispatchEvent(new Event('change', {bubbles: true})); })()""")
    check("the 10° observer: another dose per lux", wait(p, f"Math.abs({RATIO} - {v2}) > 1e-4", 6), f"{v2} → {p.ev(RATIO)}")
    p.ev("""(() => { const s = [...document.querySelectorAll('select')].find(s => [...s.options].some(o => /10°/.test(o.text)));
        s.value = [...s.options].find(o => /2°/.test(o.text)).value; s.dispatchEvent(new Event('change', {bubbles: true})); })()""")
    wait(p, f"Math.abs({RATIO} - {v2}) < 1e-6", 6)

    # a long curve (a built-in one's text) is saved too and comes back after a reload
    type_in("edit/name", "long one")
    click("edit/save")
    check("a long curve is saved", wait(p, f"{VALUE('curve')} === 'saved:long one'", 6) and len(p.ev("localStorage.getItem('eulumdat_weighting_curves')") or "") > 4096,
          str(len(p.ev("localStorage.getItem('eulumdat_weighting_curves')") or "")))
    p.send("Page.reload", {})
    p.pump(6)
    check("after a reload the saved curves are offered", wait(p, f"!!{N('curve')} && [...{N('curve')}.querySelectorAll('option')].filter(o => o.value.startsWith('saved:')).length === 2", 30),
          str(p.ev(f"[...{N('curve')}.querySelectorAll('option')].map(o => o.value).filter(v => v.startsWith('saved:'))")))
    check("and the editor's text is back", "# id: ppix" in (p.ev(VALUE("edit/editor")) or ""))
    choose("curve", "saved:mine")
    check("a saved curve fills the editor again", wait(p, f"({VALUE('edit/editor')} || '').startsWith('# name: mine')", 6))
    click("edit/delete")
    check("deleted: gone from the list", wait(p, f"![...{N('curve')}.querySelectorAll('option')].some(o => o.value === 'saved:mine')", 6))

    # a curve file fills the editor
    path = browser.out("filter.csv")
    open(path, "w").write("380;0\n400;0,2\n450;1\n500;0,6\n550;0,3\n600;0,1\n700;0\n")
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{PAGE} [data-node=\"edit/load\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(path)], "nodeId": found["nodeId"]})
    check("a curve file fills the editor", wait(p, f"({VALUE('edit/editor')} || '').startsWith('380;0') && {VALUE('curve')} === 'editor' && !!{N('edit/points')}", 8),
          str(p.ev(VALUE("edit/editor")))[:60])

    # the comparison of several sources: the older view behind the screen's switch
    click("mode", "[data-part=option][data-key=compare]")
    check("compare sources: the older view takes the place", wait(p, f"!{N('curve')} && getComputedStyle(document.querySelector('.spectral-tab .spectral-fullwidth')).display !== 'none' && !!document.querySelector('.weighting-compare .wcmp-row')", 10))
    check("the address bar says so", wait(p, "location.hash.includes('wcmp=1') && !location.hash.includes('weighting=')", 6), p.ev("location.hash"))
    shot(p, "compare")
    click("mode", "[data-part=option][data-key=one]")
    check("one source again", wait(p, f"!!{N('curve')} && getComputedStyle(document.querySelector('.spectral-tab .spectral-fullwidth')).display === 'none'", 6))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # links: a preset; the comparison
    p = browser.Page("wide", "de", viewport=(1400, 1300))
    p.open("/app/#tab=spectral&sample=demo-led-3000k&spectralview=weighting&weighting=melanopic", settle=8)
    check("a link's preset", wait(p, f"{VALUE('curve')} === 'builtin:melanopic'", 30), str(p.ev(VALUE("curve"))))
    check("in German", "melanop" in p.ev(TEXT("dose")).lower() or "DER" in p.ev(TEXT("dose")), p.ev(TEXT("dose")))
    p.close()
    p = browser.Page("wide", "en", viewport=(1400, 1300))
    p.open("/app/#tab=spectral&sample=demo-led-3000k&spectralview=weighting&wcmp=1&wcurve=ppix&wsrc=a,lum&wbase=0", settle=8)
    check("a link's comparison", wait(p, "document.querySelectorAll('.weighting-compare .wcmp-row').length === 2", 30),
          str(p.ev("document.querySelectorAll('.weighting-compare .wcmp-row').length")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    for q in ["", "&wire=1"]:
        tag = "alone" + (" (through JSON)" if q else "")
        p = browser.Page("wide", "en", viewport=(1400, 1300))
        p.open(f"/app/?screen=weighting{q}", settle=4)
        N, TEXT, VALUE, RATIO = tools(ALONE)
        check(f"{tag}: without a luminaire there is no result", wait(p, f"!!{N('none')} && !!{N('curve')} && !{N('dose')}", 30))
        check(f"{tag}: no switch to a comparison of the host's", not p.ev(f"!!{N('mode')}"))
        check(f"{tag}: the editor is there all the same", "# id: ppix" in (p.ev(VALUE("edit/editor")) or ""))
        errors = p.page_errors()
        check(f"{tag}: no errors", not errors, str(errors[:3]))
        p.close()


editor()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
