"""The welcome page (the native apps' Help) is the shared screen `welcome` of eulumdat_app: the
landing page's texts in the user's language, the switch "show at start" kept under the web's own
key, and its links: an example opens its screen (after its luminaire), what is not here yet opens
the website. The web has the landing page itself, so its build carries no pictures for this page.

    python3 crates/eulumdat-wasm/checks/welcome.py
"""
import json, os, sys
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


ROOT = "[data-screen=\"welcome\"]"
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"


def press(p, node):
    return p.ev(f"(() => {{ const b = {N(node)} && {N(node)}.querySelector('[data-part=button]'); if (!b) return false; b.click(); return true; }})()")


def run(wire):
    how = "through JSON" if wire else "in process"
    print(f"== the welcome page, {how}")
    q = "&wire=1" if wire else ""
    p = browser.Page("wide", "en", viewport=(1300, 1000))
    p.open(f"/app/?screen=welcome{q}", settle=5)
    check("it is the shared screen", wait(p, f"!!{N('hero/title')} && !!{N('views/cards')} && !!{N('sensors/planning/open')}", 30))
    check("the title without 'in your browser'", p.ev(TEXT("hero/title")) == "See any luminaire at work.", p.ev(TEXT("hero/title")))
    check("no markup left in the texts", "<a" not in p.ev(TEXT("views/samples")) and "&amp;" not in p.ev(TEXT("views/samples")))
    check("no pictures on the web (it has the landing page)", p.ev(f"!{N('hero/picture')}"))
    # the switch, kept under the web's key
    p.ev(f"{N('at_start')}.querySelector('input').click()")
    check("show at start: off, kept", wait(p, "localStorage.getItem('eulumdat_welcome_at_start') === '0'", 4))
    p.ev(f"{N('at_start')}.querySelector('input').click()")
    check("on again: the key is gone", wait(p, "localStorage.getItem('eulumdat_welcome_at_start') === null", 4))
    # what this shell does not have is mentioned, never linked to the website
    p.ev("window.__opened = []; window.open = (url) => { window.__opened.push(url); return null; }")
    check("a Light scene example is not offered here", p.ev(f"!{N('views/v0/open')}"))
    check("no button leads to candelabra.eu",
          p.ev("[...document.querySelectorAll('[data-screen] button')].every(b => !(b.textContent || '').includes('candelabra.eu'))"))
    press(p, "family/eco_gldf/site")
    check("a sister site", wait(p, "window.__opened.includes('https://gldf.icu')", 4), p.ev("JSON.stringify(window.__opened)"))
    check("… and only that", p.ev("window.__opened.every(u => !u.startsWith('https://candelabra.eu'))"),
          p.ev("JSON.stringify(window.__opened)"))
    # an example of the app: its screen, after its luminaire
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    press(p, "colour/open")
    check("the colour-quality example opens the spectral screen", wait(p, "location.search.includes('screen=spectral') && decodeURIComponent(location.hash).includes('spectralview=colour-quality')", 10),
          p.ev("location.href"))
    p.close()
    # German
    p = browser.Page("wide", "de", viewport=(1300, 1000))
    p.open(f"/app/?screen=welcome{q}", settle=5)
    check("in German", wait(p, f"{TEXT('hero/title')}.length > 0", 30) and p.ev(TEXT("hero/title")) != "See any luminaire at work.", p.ev(TEXT("hero/title")))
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
    print("ok: the welcome page as a shared screen")
