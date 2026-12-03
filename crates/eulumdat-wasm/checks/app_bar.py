"""The app's top panel is the shared part `app-bar` of eulumdat_app (the native apps show it
above their tools; the web's header moves onto it with the rest of the shell). Here it alone,
in process and through JSON: the File menu saves the luminaire in every format, the Project
menu takes a sample and the demo sensors, SI / imperial and the observer are the app's and
kept under the web's own keys, appearance and language go to the shell, the about box.

    python3 crates/eulumdat-wasm/checks/app_bar.py [--shots]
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


ROOT = "[data-screen=\"app-bar\"]"
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
ASKED = "(document.querySelector('.shell-asked') || {innerText: ''}).innerText"


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => b.text().then(text => window.__saved.push({name, text, size: b.size})));
        }; })()""")


def saved(p, name):
    return json.loads(p.ev(f"JSON.stringify((window.__saved || []).find(s => s.name === {json.dumps(name)}) || null)"))


def item(p, menu, key):
    """Open a menu button's list and press one of its items."""
    p.ev(f"(() => {{ const d = {N(menu)}.querySelector('details'); if (d) d.open = true; }})()")
    p.pump(0.1)
    return p.ev(f"(() => {{ const b = {N(menu)}.querySelector('[data-part=menu-item][data-key=\"{key}\"]'); if (!b || b.disabled) return false; b.click(); return true; }})()")


def items(p, menu):
    return json.loads(p.ev(f"JSON.stringify([...{N(menu)}.querySelectorAll('[data-part=menu-item]')].map(b => [b.dataset.key, b.textContent.trim(), !b.disabled]))"))


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"app_bar_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def run(wire):
    how = "through JSON" if wire else "in process"
    print(f"== the panel by itself, {how}")
    p = browser.Page("wide", "en", viewport=(1300, 900))
    p.open(f"/app/?screen=app-bar{'&wire=1' if wire else ''}", settle=5)
    check("it is the shared part", wait(p, f"!!{N('file')} && !!{N('project')} && !!{N('units')} && !!{N('observer')} && !!{N('language')}", 30))
    catch_downloads(p)
    # nothing to save yet: the luminaire's items cannot be pressed
    lum = [i for i in items(p, "file") if i[0] in ("ldt", "ies", "tm33_xml", "report")]
    check("without a luminaire its formats cannot be saved", len(lum) == 4 and not any(i[2] for i in lum), str(lum))
    # the Project menu: a sample is the app's luminaire
    check("the Project menu takes a sample", item(p, "project", "sample:road-luminaire"))
    check("then every format can be saved", wait(p, f"[...{N('file')}.querySelectorAll('[data-part=menu-item][data-key=ldt]')].some(b => !b.disabled)", 6))
    for key, name, mark in [("ldt", "road_luminaire.ldt", "33200"), ("ies", "road_luminaire.ies", "LM-63"),
                            ("tm33_xml", "road_luminaire.xml", "IESTM33"), ("atla_json", "road_luminaire.atla.json", "{")]:
        item(p, "file", key)
        check(f"File › {key} saves {name}", wait(p, f"(window.__saved || []).some(s => s.name === {json.dumps(name)})", 8),
              p.ev("JSON.stringify((window.__saved || []).map(s => s.name))"))
        got = saved(p, name) or {}
        check(f"… and it is that format", mark in got.get("text", ""), got.get("text", "")[:80])
    ticked = [i for i in items(p, "project") if i[0] == "sample:road-luminaire"]
    check("the sample in use is ticked", ticked and ticked[0][1].startswith("✓"), str(ticked))
    # the demo sensors join the app's
    item(p, "project", "demo_sensors")
    check("the demo sensors join", wait(p, f"[...{N('project')}.querySelectorAll('[data-part=menu-item]')].filter(b => b.dataset.key.startsWith('sensor:')).length === 6", 6))
    # SI ⇄ imperial, kept under the web's key
    p.ev(f"{N('units')}.querySelector('[data-part=button]').click()")
    check("SI becomes imperial", wait(p, f"{TEXT('units')} === 'IMP'", 4), p.ev(TEXT("units")))
    check("kept as the web keeps it", wait(p, "localStorage.getItem('eulumdat_unit_system') === 'imperial'", 4))
    p.ev(f"{N('units')}.querySelector('[data-part=button]').click()")
    wait(p, f"{TEXT('units')} === 'SI'", 4)
    # the observer
    p.ev(f"""(() => {{ const s = {N('observer')}.querySelector('select'); s.value = 'v10'; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("the 10° observer, kept", wait(p, "localStorage.getItem('eulumdat_observer') === 'v10'", 4))
    p.ev(f"""(() => {{ const s = {N('observer')}.querySelector('select'); s.value = 'v2'; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    # appearance and language are the shell's
    p.ev(f"{N('theme')}.querySelector('[data-part=button]').click()")
    check("the appearance goes to the shell", wait(p, f"{ASKED}.includes('set_theme')", 4), p.ev(ASKED))
    p.ev(f"""(() => {{ const s = {N('language')}.querySelector('select'); s.value = 'de'; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("the language goes to the shell, kept", wait(p, f"{ASKED}.includes('set_language') && localStorage.getItem('eulumdat_language') === 'de'", 4), p.ev(ASKED))
    p.ev("localStorage.setItem('eulumdat_language', 'en')")
    # about
    item(p, "file", "about")
    check("the about box", wait(p, f"!!{N('about')} && {TEXT('about')}.includes('Version')", 4))
    shot(p, "about" if not wire else "about_wire")
    p.ev(f"(() => {{ const b = {N('about')}.querySelector('[data-part=action][data-key=close]') || [...document.querySelectorAll('{ROOT} [data-part=action]')].find(b => b.dataset.key === 'close'); if (b) b.click(); }})()")
    check("closed again", wait(p, f"!{N('about')}", 4))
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
    print("ok: the top panel as a shared part")
