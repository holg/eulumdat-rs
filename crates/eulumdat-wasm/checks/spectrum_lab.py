"""The Spectrum Lab tab is the shared screen `spectrum-lab` (eulumdat_app): the luminaire's own
spectrum or a preset, both photometric observers for it, the spectral trace with its dark-sky
report; a spectrum file attached through the editor (it stays with the luminaire), a chart
handed to the digitizer; the preset in the address bar.

    python3 crates/eulumdat-wasm/checks/spectrum_lab.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
HERE = os.path.dirname(os.path.abspath(__file__))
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


PAGE = ".spectrum-lab-page [data-screen=\"spectrum-lab\"]"
ALONE = "[data-screen=\"spectrum-lab\"]"


def tools(root):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    VALUE = lambda node: f"(({N(node)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"
    return N, TEXT, VALUE


def actions(p, N):
    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def choose(node, key):
        return p.ev(f"""(() => {{ const s = {N(node)}.querySelector('select'); if (!s) return false; s.value = {json.dumps(key)};
            s.dispatchEvent(new Event('change', {{bubbles: true}})); return s.value === {json.dumps(key)}; }})()""")

    return click, choose


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"spectrum_lab_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def pick_file(p, root, node, path):
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    found = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f"{root} [data-node=\"{node}\"] input[type=file]"})
    p.send("DOM.setFileInputFiles", {"files": [os.path.abspath(path)], "nodeId": found["nodeId"]})


def trace(p, N, TEXT, click, label, secs=120):
    p.ev(f"""(() => {{ window.__busy = []; const n = {N('trace')};
        new MutationObserver(() => {{ const b = n.querySelector('button'); if (b && b.disabled) window.__busy.push(b.innerText.trim()); }})
            .observe(n, {{subtree: true, attributes: true, childList: true, characterData: true}}); }})()""")
    click("photons", "[data-part=option][data-key=\"50000\"]")
    click("trace")
    ok = wait(p, f"!!{N('cct')} && !{N('empty')}", secs)
    check(f"{label}: the trace gives its numbers", ok and all(p.ev(f"!!{N(n)}") for n in ["sp", "melanopic", "mesopic", "dark_sky/ulor", "dark_sky/upward_cct", "dark_sky/blue"])
          and "photons" in p.ev(TEXT("stats")), p.ev(TEXT("stats")))
    check(f"{label}: while it traced the button said so and waited", "Tracing…" in (p.ev("window.__busy") or []), str(p.ev("window.__busy")))
    return float(p.ev(f"{N('result')} ? {N('result')}.dataset.cct : '0'") or 0)


def editor():
    print("== the editor's Spectrum Lab tab")
    p = browser.Page("wide", "en", viewport=(1400, 1200))
    p.open("/app/#tab=spectrum-lab&sample=demo-led-3000k", settle=8)
    N, TEXT, VALUE = tools(PAGE)
    click, choose = actions(p, N)
    check("the tab is the shared screen", wait(p, f"!!{N('source')} && !!{N('observer')}", 30))
    presets = p.ev(f"[...{N('source')}.querySelectorAll('option')].map(o => o.value)")
    check("the luminaire's own spectrum comes first and is shown", presets[0] == "own" and p.ev(VALUE("source")) == "own" and len(presets) >= 2, str(presets))
    check("it is named after the luminaire", "Demo LED" in p.ev(f"{N('source')}.querySelector('option').innerText"))
    card = p.ev("(() => { const c = document.querySelector('.observer-card'); return c && {d: c.dataset.delta, ler: c.dataset.ler, ler10: c.dataset.ler10}; })()")
    check("both observers for it", bool(card) and 300 < float(card["ler"]) < 360 and float(card["ler10"]) > float(card["ler"]) and 3 < float(card["d"]) < 6, str(card))
    check("the numbers on the card", p.ev(TEXT("observer/ler")).endswith("lm/W") and p.ev(TEXT("observer/delta")).endswith("%") and "lower under the 2°" in p.ev(TEXT("observer/explain")))
    p.ev("window.__opened = []; window.open = (url) => { window.__opened.push(url); return null; }")
    click("observer/method")
    check("the method's paper opens by its DOI", wait(p, "window.__opened.length === 1 && window.__opened[0].includes('doi.org/10.1038/s41598-026-79196-5')", 4), str(p.ev("window.__opened")))
    check("no preset in the address bar while the own spectrum is shown", wait(p, "location.hash.startsWith('#tab=spectrum-lab') && !location.hash.includes('spd=')", 6), p.ev("location.hash"))
    shot(p, "own")
    cct = trace(p, N, TEXT, click, "own spectrum")
    check("its colour temperature", 2900 < cct < 3150, str(cct))
    check("a downlight sends next to nothing up", float(p.ev(TEXT("dark_sky/ulor")).split("\n")[-1].rstrip("%")) < 5 and p.ev(f"{N('dark_sky')}.dataset.meets") == "true",
          p.ev(TEXT("dark_sky/ulor")))
    shot(p, "traced")

    # a preset instead
    preset = presets[-1]
    choose("source", preset)
    check("a preset: other observers' numbers", wait(p, f"document.querySelector('.observer-card').dataset.ler !== {json.dumps(card['ler'])}", 6) or len(presets) == 2)
    check("the address bar names it", wait(p, f"location.hash.includes('spd={preset}')", 6), p.ev("location.hash"))
    choose("source", "own")
    check("back to the own spectrum: the key leaves the address bar", wait(p, "!location.hash.includes('spd=')", 6), p.ev("location.hash"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # a luminaire without a spectrum: a file is attached through the editor
    p = browser.Page("wide", "en", viewport=(1400, 1200))
    click, choose = actions(p, N)
    p.open("/app/#tab=spectrum-lab&sample=fluorescent-luminaire", settle=8)
    check("a luminaire without a spectrum: presets only", wait(p, f"!!{N('source')}", 30) and p.ev(f"[...{N('source')}.querySelectorAll('option')].every(o => o.value !== 'own')"))
    pick_file(p, PAGE, "attach", os.path.join(HERE, "..", "..", "eulumdat-app", "demo", "demo_led_3000k.spd"))
    check("an attached spectrum file is the luminaire's own", wait(p, f"{VALUE('source')} === 'own'", 15), str(p.ev(VALUE("source"))))
    check("the editor says where it went", wait(p, "!!document.querySelector('.spectrum-notice') && document.querySelector('.spectrum-notice').innerText.includes('demo_led_3000k.spd')", 6),
          p.ev("(document.querySelector('.spectrum-notice') || {innerText: ''}).innerText"))
    cct = trace(p, N, TEXT, click, "attached spectrum")
    check("traced with the attached spectrum", 2900 < cct < 3150, str(cct))
    # a chart goes to the digitizer
    check("a button for a chart", p.ev(f"!!{N('chart')}"))
    pick_file(p, PAGE, "chart", os.path.join(HERE, "fixtures", "chart.png"))
    check("a chart picture opens the digitizer", wait(p, "!!document.querySelector('.chart-import-dialog, .chart-import-modal, .modal-overlay')", 15))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    # a link's preset wins over the own spectrum; German
    p = browser.Page("wide", "de", viewport=(1400, 1200))
    p.open(f"/app/#tab=spectrum-lab&sample=demo-led-3000k&spd={preset}", settle=8)
    check("a link's preset is shown although the luminaire has a spectrum", wait(p, f"{VALUE('source')} === {json.dumps(preset)}", 30), str(p.ev(VALUE("source"))))
    check("in German", "Spektrum" in p.ev(TEXT("heading")), p.ev(TEXT("heading")))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def alone():
    print("== by itself")
    for q in ["", "&wire=1"]:
        tag = "alone" + (" (through JSON)" if q else "")
        p = browser.Page("wide", "en", viewport=(1400, 1200))
        p.open(f"/app/?screen=spectrum-lab{q}", settle=4)
        N, TEXT, VALUE = tools(ALONE)
        click, choose = actions(p, N)
        check(f"{tag}: presets only, nothing to attach to", wait(p, f"!!{N('source')}", 30) and p.ev(f"[...{N('source')}.querySelectorAll('option')].every(o => o.value !== 'own')")
              and p.ev(f"{N('attach')}.querySelector('[data-part]').disabled") is True)
        check(f"{tag}: no digitizer in this shell", not p.ev(f"!!{N('chart')}"))
        check(f"{tag}: both observers", p.ev("!!document.querySelector('.observer-card[data-ler][data-ler10][data-delta]')"))
        trace(p, N, TEXT, click, tag)
        check(f"{tag}: a bare emitter sends half of its light up", 40 < float(p.ev(TEXT("dark_sky/ulor")).split("\n")[-1].rstrip("%")) < 60, p.ev(TEXT("dark_sky/ulor")))
        errors = p.page_errors()
        check(f"{tag}: no errors", not errors, str(errors[:3]))
        p.close()


editor()
alone()
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
