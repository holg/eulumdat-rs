"""A look of one's own without the code (docs/theming.md): the three files beside the build. With
the shipped files the app is as always; with a theme, a config and a report style of our own it
takes their colours, font and corners, the name and logo, the first-visit values, leaves tools out
of the navigation, opens the first tool, and compiles a report in the other style. The files of
the served build are put back afterwards.

    python3 crates/eulumdat-wasm/checks/theming.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

APP = os.path.join(browser.ROOT, "crates/eulumdat-wasm/dist/app")
STATIC = os.path.join(browser.ROOT, "crates/eulumdat-wasm/src/static")
FILES = ["theme.css", "candelabra.config.json", "report-style.typ"]
fails = []


def check(what, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + what + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        fails.append(what)


def wait(p, js, secs=15):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


def put(name, text):
    with open(os.path.join(APP, name), "w", encoding="utf-8") as f:
        f.write(text)
    for ending in (".br", ".gz"):
        if os.path.exists(os.path.join(APP, name + ending)):
            os.remove(os.path.join(APP, name + ending))


def shipped(name):
    with open(os.path.join(STATIC, name), encoding="utf-8") as f:
        return f.read()


THEME = """
:root { --font-family: Georgia, serif; --radius-large: 2px; }
.theme-light { --primary-color: #0a7d4b; --primary-hover: #086a40; --tab-active: #0a7d4b; }
.theme-dark { --primary-color: #4fd39a; --tab-active: #4fd39a; }
"""
LOGO = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#0a7d4b"/></svg>'

STATE = """(() => {
  const app = document.querySelector('.app'); if (!app) return null;
  const css = getComputedStyle(app), brand = document.querySelector('.brand-link');
  const shown = t => { const e = document.querySelector('[data-tool="' + t + '"]'); return e ? getComputedStyle(e).display !== 'none' : null; };
  return JSON.stringify({
    primary: css.getPropertyValue('--primary-color').trim(), dark: app.classList.contains('theme-dark'),
    font: getComputedStyle(document.body).fontFamily, corner: getComputedStyle(document.querySelector('.header')).borderRadius,
    brand: brand ? brand.textContent.trim() : '', link: brand ? brand.getAttribute('href') : '', tag: brand ? brand.tagName : '',
    logo: !!document.querySelector('.brand-logo'), title: document.title,
    units: ((document.querySelector('[data-node="units"]') || {}).textContent || '').trim(),
    street: shown('street'), interior: shown('interior'), gonio: shown('goniometer'),
    cards: [...document.querySelectorAll('[data-node^="showcase/"]')].map(e => e.dataset.node.split('/').pop()),
  }); })()"""


def ours(s):
    """Our primary colour in the appearance shown (the check browser's system may be dark)."""
    return "#60a5fa" if s.get("dark") else "#2563eb"


def state(p):
    return json.loads(p.ev(STATE) or "{}")


def catch_downloads(p):
    p.ev("""(() => { window.__saved = [];
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => window.__saved.push({name, size: b.size}));
        }; })()""")


def report(p):
    """File › PDF report of the luminaire in work; the saved file's size, or 0."""
    catch_downloads(p)
    ok = p.ev("""(() => { const item = document.querySelector('[data-node="file"] [data-part="menu-item"][data-key="report"]');
        if (!item) return false; item.click(); return true; })()""")
    if not ok:
        return 0
    wait(p, "(window.__saved || []).some(s => s.name.endsWith('.pdf') || s.name.endsWith('.typ'))", 150)
    saved = json.loads(p.ev("JSON.stringify(window.__saved || [])") or "[]")
    return max([s["size"] for s in saved if s["name"].endswith(".pdf")] or [0])


def run():
    print("== the shipped files: the app as always")
    for name in FILES:
        put(name, shipped(name))
    p = browser.Page("wide", "en", viewport=(1500, 1000))
    p.open("/app/#tab=diagrams&sample=road-luminaire", settle=7)
    check("the app is up", wait(p, "!!document.querySelector('[data-tool=\"street\"]')", 25))
    s = state(p)
    check("our colour, name and link", s.get("primary") == ours(s) and s.get("brand") == "Candelabra" and s.get("link") == "../" and not s.get("logo"), s)
    check("every tab offered", s.get("street") and s.get("interior") and s.get("gonio"), s)
    check("the theme file is asked for, after the app's styles",
          p.ev("""(() => { const l = [...document.querySelectorAll('link[rel=stylesheet]')].map(e => e.getAttribute('href'));
              const t = l.findIndex(h => h.startsWith('theme.css')), a = l.findIndex(h => h.includes('styles-'));
              return t > a && a >= 0; })()"""))
    usual = report(p)
    check("a report in the built-in style", usual > 100_000, usual)
    p.close()

    print("== a theme, a config and a report style of our own")
    put("theme.css", THEME)
    put("theming-check-logo.svg", LOGO)
    put("candelabra.config.json", json.dumps({
        "name": "ACME Light", "logo": "theming-check-logo.svg", "home": "",
        "defaults": {"units": "imperial", "theme": "light", "language": "de"},
        "tools": {"hide": ["street", "goniometer", "quiz"]},
        "report": {"style": "report-style.typ"}}))
    put("report-style.typ", shipped("report-style.typ")
        .replace("#let style-footer = none", "#let style-footer = [ACME Light · acme.example]")
        .replace('#let style-accent = rgb("#1d4ed8")', '#let style-accent = rgb("#0a7d4b")'))
    p = browser.Page("wide", None, viewport=(1500, 1000))
    p.open("/app/#tab=diagrams&sample=road-luminaire", settle=7)
    check("the app is up", wait(p, "!!document.querySelector('[data-tool=\"interior\"]')", 25))
    s = state(p)
    check("the theme's colour, font and corners", s.get("primary") == "#0a7d4b" and s.get("font", "").startswith("Georgia") and s.get("corner") == "2px", s)
    check("the name, without a link, with the logo", s.get("brand") == "ACME Light" and s.get("tag") == "SPAN" and s.get("logo"), s)
    check("the page's title", "ACME Light" in s.get("title", "") and "Candelabra" not in s.get("title", ""), s.get("title"))
    check("light on a first visit", s.get("dark") is False, s)
    check("imperial on a first visit", "IMP" in s.get("units", "").upper(), s.get("units"))
    check("German on a first visit", p.ev("document.documentElement.lang === 'de' || /Diagramme|Datei/.test(document.body.innerText)"))
    check("street and goniometer left out of the tab bar, interior kept", s.get("street") is False and s.get("gonio") is False and s.get("interior") is True, s)
    custom = report(p)
    check("a report in our style compiles", custom > 100_000, custom)
    check("no complaint about the files", not [e for e in p.page_errors() if "config" in e or "report-style" in e], p.page_errors())
    p.open("/app/", settle=7)
    wait(p, "document.querySelectorAll('[data-node^=\"showcase/\"]').length > 5", 20)
    s = state(p)
    check("the app's texts name it", p.ev("/ACME Light/.test((document.querySelector('[data-node=\"showcase\"]') || document.body).innerText) && !/Candelabra/.test(document.querySelector('[data-screen=\"overview\"]').innerText)"))
    check("no button without a name", p.ev("[...document.querySelectorAll('[data-screen=\"overview\"] [data-kind=button]')].every(e => e.innerText.trim().length > 0)"))
    check("left out of the overview too", s.get("cards") and "street" not in s["cards"] and "quiz" not in s["cards"] and "interior" in s["cards"], s.get("cards"))
    p.shot("theming_overview")
    p.close()

    print("== the landing page takes the theme file too")
    landing = os.path.join(browser.ROOT, "crates/eulumdat-wasm/dist/index.html")
    kept = open(landing, encoding="utf-8").read()
    with open(os.path.join(browser.ROOT, "crates/eulumdat-wasm/landing/index.html"), encoding="utf-8") as f:
        fresh = f.read()
    try:
        with open(landing, "w", encoding="utf-8") as f:
            f.write(fresh)
        p = browser.Page("wide", "en", viewport=(1300, 900))
        p.open("/", settle=3)
        look = json.loads(p.ev("""JSON.stringify({dark: document.documentElement.classList.contains('theme-dark'),
            button: getComputedStyle(document.querySelector('.btn.primary')).backgroundColor,
            font: getComputedStyle(document.body).fontFamily})""") or "{}")
        want = "rgb(79, 211, 154)" if look.get("dark") else "rgb(10, 125, 75)"
        check("its button in the theme's colour, its text in the theme's font", look.get("button") == want and look.get("font", "").startswith("Georgia"), look)
        p.shot("theming_landing")
        p.close()
    finally:
        with open(landing, "w", encoding="utf-8") as f:
            f.write(kept)

    print("== the first tool, and mistakes said")
    put("candelabra.config.json", json.dumps({"start": "interior"}))
    p = browser.Page("wide", "en", viewport=(1500, 1000))
    p.open("/app/", settle=7)
    check("a visit that asks for nothing opens the Interior designer", wait(p, "!!document.querySelector('[data-screen=\"interior\"]')", 25))
    p.close()
    put("candelabra.config.json", json.dumps({"nmae": "ACME"}))
    put("theme.css", shipped("theme.css"))
    p = browser.Page("wide", "en", viewport=(1500, 1000))
    p.open("/app/", settle=7)
    wait(p, "!!document.querySelector('.brand-link')", 25)
    s = state(p)
    check("a mistyped key: the usual values", s.get("brand") == "Candelabra" and s.get("primary") == ours(s), s)
    said = p.page_errors()
    check("and the console names the key", any("nmae" in e for e in said), said)
    p.close()


if __name__ == "__main__":
    if not browser.LOCAL:
        print("skip: this check rewrites the build's own pages; it runs on the local build only")
        sys.exit(0)
    browser.ensure_site()
    kept = {}
    for name in FILES:
        path = os.path.join(APP, name)
        kept[name] = open(path, encoding="utf-8").read() if os.path.exists(path) else None
    try:
        run()
    finally:
        for name, text in kept.items():
            if text is None:
                os.remove(os.path.join(APP, name))
            else:
                put(name, text)
        logo = os.path.join(APP, "theming-check-logo.svg")
        if os.path.exists(logo):
            os.remove(logo)
    print("\n" + ("ok: a look of one's own from three files" if not fails else f"FAILED: {fails}"))
    sys.exit(1 if fails else 0)
