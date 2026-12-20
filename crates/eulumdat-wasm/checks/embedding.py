"""What a site that embeds the app and keeps the work itself sets: a maintenance factor of its
own in the Interior designer's link (`mf`), and in `candelabra.config.json` the File and
Project menus taken away (`tools.hide`: `file-menu`, `project-menu`) and no presence sensor
until one is chosen (`defaults.sensors`: `none`). With the shipped config everything is as
always. The served build's config is put back afterwards.

    python3 crates/eulumdat-wasm/checks/embedding.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

APP = os.path.join(browser.ROOT, "crates/eulumdat-wasm/dist/app")
STATIC = os.path.join(browser.ROOT, "crates/eulumdat-wasm/src/static")
CONFIG = "candelabra.config.json"
BAR = '[data-screen="app-bar"]'
DESIGNER = '[data-screen="interior"]'
HASH = "decodeURIComponent(location.hash)"
RESULTS = "(document.querySelector('.interior-results') || {dataset: {}}).dataset"
ROOM = "/app/#interior?preset=2&sample=demo-led-3000k&mode=count&count=12"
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


def put(text):
    browser.put_file("app/" + CONFIG, text)


def N(node, root=DESIGNER):
    return f"document.querySelector('{root} [data-node=\"{node}\"]')"


def TEXT(node, root=DESIGNER):
    return f"(({N(node, root)} || {{innerText: ''}}).innerText || '').trim()"


def VALUE(node, root=DESIGNER):
    return f"(({N(node, root)} || document.createElement('i')).querySelector('select, input') || {{value: null}}).value"


def lux(p):
    return float(p.ev(f"{RESULTS}.achieved || '0'") or 0)


def run():
    with open(os.path.join(STATIC, CONFIG), encoding="utf-8") as f:
        shipped = f.read()

    print("== the shipped config: as always")
    put(shipped)
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open(ROOM, settle=10)
    check("the designer with its design", wait(p, f"{RESULTS}.luminaires === '12'", 60), p.ev(f"JSON.stringify({RESULTS})"))
    check("both menus in the header", p.ev(f"!!{N('file', BAR)} && !!{N('project', BAR)} && !{N('about_app', BAR)}"))
    check("the preset's loss factors: no key in the link", wait(p, f"{HASH}.includes('llf=0') && !{HASH}.includes('mf=')", 8), p.ev(HASH)[:160])
    check("their product 0.838", p.ev(TEXT("llf/total")).endswith("0.838"), p.ev(TEXT("llf/total")))
    usual = lux(p)
    check("a sensor at hand is planned with", wait(p, "!!document.querySelector('.sensor-plan-coverage')", 20) and p.ev(VALUE("s/sensors/sensor")) != "-", p.ev(VALUE("s/sensors/sensor")))
    p.close()

    print("== a maintenance factor of one's own in the link")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open(ROOM + "&mf=0.8", settle=10)
    check("the designer with its design", wait(p, f"{RESULTS}.luminaires === '12'", 60), p.ev(f"JSON.stringify({RESULTS})"))
    check("the total is 0.800", p.ev(TEXT("llf/total")).endswith("0.800"), p.ev(TEXT("llf/total")))
    check("the link keeps it", wait(p, f"{HASH}.includes('mf=0.800')", 8), p.ev(HASH)[:160])
    own = lux(p)
    ratio = own / usual if usual else 0
    check("the illuminance follows it (0.8 / 0.838)", abs(ratio - 0.8 / 0.8379) < 0.004, f"{own} / {usual} = {ratio:.4f}")
    # a loss factor moved by hand is kept as the product
    p.ev(f"""(() => {{ const i = {N('llf/ldd')}.querySelector('input'); i.value = '90'; i.dispatchEvent(new Event('input', {{bubbles: true}})); i.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    check("a factor moved by hand: the product in the link", wait(p, f"{HASH}.includes('mf=0.720')", 8), p.ev(HASH)[:160])
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()

    print("== a host's config: no File and Project menus, no sensor at the start")
    config = json.loads(shipped)
    config["tools"]["hide"] = ["file-menu", "project-menu"]
    config["defaults"]["sensors"] = "none"
    put(json.dumps(config))
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open("/app/", settle=8)
    check("the header without the two menus", wait(p, f"!!{N('language', BAR)}", 30) and p.ev(f"!{N('file', BAR)} && !{N('project', BAR)}"))
    check("the overview without its project bar", wait(p, "!!document.querySelector('[data-screen=\"overview\"]')", 20)
          and p.ev("!document.querySelector('[data-screen=\"overview\"] .overview-project') && !document.querySelector('[data-screen=\"overview\"] [data-node=\"luminaires/all_projects\"]')"))
    check("About stays, as a button", p.ev(f"(() => {{ const b = {N('about_app', BAR)}; const e = b && (b.matches('button') ? b : b.querySelector('button')); if (!e) return false; e.click(); return true; }})()")
          and wait(p, f"!!{N('about', BAR)}", 6))
    said = p.page_errors()
    check("the config is taken without complaint", not said, str(said[:3]))
    p.close()

    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open(ROOM, settle=10)
    check("the designer with its design", wait(p, f"{RESULTS}.luminaires === '12'", 60), p.ev(f"JSON.stringify({RESULTS})"))
    p.pump(2)
    check("no sensor is chosen and none planned", p.ev(VALUE("s/sensors/sensor")) == "-" and not p.ev("!!document.querySelector('.sensor-plan-coverage')"), p.ev(VALUE("s/sensors/sensor")))
    check("the link says so", wait(p, f"{HASH}.includes('sensor=none') && !{HASH}.includes('splace')", 8), p.ev(HASH)[-120:])
    p.close()
    # a link that names a sensor still brings it
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open(ROOM + "&sensor=demo0", settle=10)
    check("a link's sensor still wins", wait(p, "!!document.querySelector('.sensor-plan-coverage')", 60))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    browser.ensure_site()
    kept = browser.read_file("app/" + CONFIG)
    try:
        run()
    finally:
        put(kept)
    print("\n" + ("ok: what an embedding site sets" if not fails else f"FAILED: {fails}"))
    sys.exit(1 if fails else 0)
