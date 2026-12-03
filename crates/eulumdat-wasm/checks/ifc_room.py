"""The Interior designer takes a room from an IFC building model through the shared fragment
`ifc-room` of eulumdat_app: our synthetic sample (the landing page's office as a model: 60
luminaires with their LDT, 11 emergency luminaires, two exits) is opened, its room taken with
its outline, its luminaires where the model has them, their photometry and its exits; a file
that is no model; the fragment by itself, in process and through JSON.

    python3 crates/eulumdat-wasm/checks/ifc_room.py [--shots]
"""
import base64, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
HERE = os.path.dirname(os.path.abspath(__file__))
SAMPLE = os.path.normpath(os.path.join(HERE, "..", "..", "eulumdat-ifc", "tests", "fixtures", "interior_sample.ifc"))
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


SIDE = ".interior-designer [data-screen=\"interior\"]"
ALONE = "[data-screen=\"ifc-room\"]"
HASH = "decodeURIComponent(location.hash)"
PLAN = "document.querySelector('[data-screen=\"interior\"] [data-node=\"p/plan\"]')"


def tools(p, root=SIDE, prefix=""):
    N = lambda node: f"document.querySelector('{root} [data-node=\"{prefix}{node}\"]')"
    TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
    FACT = lambda node, key: f"(({N(node)} || {{dataset: {{}}}}).dataset.{key} || '')"

    def click(node, sel="[data-part]"):
        return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")

    def pick(path):
        doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
        inp = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": f'{root} [data-node="{prefix}ifc/open"] input[type=file]'})
        p.send("DOM.setFileInputFiles", {"files": [path], "nodeId": inp["nodeId"]})

    return N, TEXT, FACT, click, pick


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png"})["data"]
    out = browser.out(f"ifc_room_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def designer():
    print("== the Interior designer takes a room of a building model")
    p = browser.Page("wide", "en", viewport=(1500, 1500))
    p.open("/app/#interior?preset=2&sample=demo-led-3000k&sensor=none", settle=10)
    N, TEXT, FACT, click, pick = tools(p, SIDE, "i/")
    check("the sidebar's section is the shared fragment", wait(p, f"!!{N('ifc/open')} && !!{N('ifc/intro')}", 40))
    check("nothing to choose before a file is opened", p.ev(f"!{N('ifc/room')} && !{N('ifc/apply')}"))
    pick(SAMPLE)
    check("the model is read: a room with 60 luminaires and two exits",
          wait(p, f"{FACT('ifc/in_room', 'luminaires')} === '60' && {FACT('ifc/in_room', 'exits')} === '2'", 30),
          p.ev(TEXT("ifc")))
    check("what the model holds is told", "interior_sample.ifc" in p.ev(TEXT("ifc/file")) and p.ev(FACT("ifc/file", "rooms")) == "1" and p.ev(FACT("ifc/file", "luminaires")) == "71", p.ev(TEXT("ifc/file")))
    check("the storey and the room to choose, and what to take", p.ev(f"!!{N('ifc/storey')} && !!{N('ifc/room')} && !!{N('ifc/use_luminaires')} && !!{N('ifc/use_photometry')} && !!{N('ifc/use_exits')}"))
    check("the room's size", "225.0" in p.ev(TEXT("ifc/room_info")), p.ev(TEXT("ifc/room_info")))
    shot(p, "read")
    click("ifc/apply")
    check("taken: said so", wait(p, f"!!{N('ifc/applied')}", 8), p.ev(TEXT("ifc")))
    check("the designer has the room's size and its outline", wait(p, f"{HASH}.includes('l=20.00&w=15.00') && {HASH}.includes('shape=')", 10), p.ev(HASH)[:200])
    check("the luminaires where the model has them", wait(p, f"({HASH}.match(/lfix=([^&]*)/) || ['', ''])[1].split(';').length === 60", 10), p.ev(HASH)[-200:])
    check("the plan draws the 60 luminaires", wait(p, f"!!{PLAN} && {PLAN}.dataset.luminaires === '60'", 20), p.ev(f"({PLAN} || {{dataset: {{}}}}).dataset.luminaires"))
    check("the model's photometry is the luminaire", wait(p, "document.body.innerText.includes('interior_sample · ')", 20))
    # the exits are points of the emergency planning
    p.ev("document.querySelector('.interior-designer [data-node=\"e/emergency/enable\"] input').click()")
    check("the exits are points of emphasis", wait(p, f"({HASH}.match(/emp=([^&]*)/) || ['', ''])[1].split('_').filter(s => s.startsWith('ex:')).length === 2", 20), p.ev(HASH)[-260:])
    shot(p, "taken")
    # taken again without the luminaires' places: the designer lays them out itself
    N, TEXT, FACT, click, pick = tools(p, SIDE, "i/")
    click("ifc/use_luminaires", "input")
    click("ifc/apply")
    check("without the model's places the designer lays the luminaires out", wait(p, f"!{HASH}.includes('lfix=')", 10), p.ev(HASH)[-200:])

    # a file that is no model
    bad = browser.out("ifc_room_not_a_model.ifc")
    open(bad, "w").write("this is no building model\n")
    pick(bad)
    check("what is no model is said so, or has no room", wait(p, f"{N('ifc/status')} ? {N('ifc/status')}.innerText.length > 0 : {FACT('ifc/file', 'rooms')} === '0'", 20), p.ev(TEXT("ifc")))
    check("nothing to take then", p.ev(f"!{N('ifc/apply')}"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def by_itself():
    for q, how in [("", "in process"), ("&wire=1", "through JSON")]:
        print(f"== the fragment by itself, {how}")
        p = browser.Page("wide", "en", viewport=(900, 1200))
        p.open(f"/app/?screen=ifc-room{q}", settle=6)
        N, TEXT, FACT, click, pick = tools(p, ALONE)
        check("the screen", wait(p, f"!!{N('ifc/open')}", 40))
        pick(SAMPLE)
        check("the model is read", wait(p, f"{FACT('ifc/in_room', 'luminaires')} === '60'", 30), p.ev(TEXT("ifc")))
        click("ifc/apply")
        check("taken: the room's photometry is the app's luminaire", wait(p, f"!!{N('ifc/applied')}", 8))
        errors = p.page_errors()
        check("no errors", not errors, str(errors[:3]))
        p.close()


if __name__ == "__main__":
    designer()
    by_itself()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: a room from an IFC model as a shared fragment")
