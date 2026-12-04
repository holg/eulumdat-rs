"""The TM-25 panel by itself (`?screen=tm25-panel`): where no 3D viewer runs (the
Android and HarmonyOS apps) it reads ray files itself. The sample read, its files
offered, the luminance map from the direction set in the panel (the map's section
stays open when the map arrives: a section the renderer folds keeps the user's
choice when its contents change); in process and through JSON.

    python3 crates/eulumdat-wasm/checks/tm25_panel.py
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

ROOT = '[data-screen="tm25-panel"]'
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
def N(node):
    return f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
def TEXT(node):
    return f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"

for q in ["", "&wire=1"]:
    p = browser.Page("wide", "en", viewport=(1200, 1000))
    p.open(f"/app/?screen=tm25-panel{q}", settle=4)
    tag = " (through JSON)" if q else ""
    check("the panel reads itself" + tag, wait(p, f"!!{N('reads_here')}", 20))
    p.ev(f"(() => {{ const e = {N('sample')}.querySelector('[data-part]'); e.click(); }})()")
    check("the sample is read" + tag, wait(p, f"{TEXT('info')}.includes('2000')", 20), p.ev(TEXT('info')))
    check("its files are offered" + tag, wait(p, f"!!{N('files/save_ldt')}", 5))
    p.ev(f"(() => {{ const e = {N('camera')}.querySelector('[data-part=fold]'); if (e) e.click(); }})()")
    p.pump(0.5)
    p.ev(f"(() => {{ const e = {N('camera/on')}.querySelector('input'); if (e) e.click(); }})()")
    check("the map from the set direction" + tag, wait(p, f"{TEXT('camera')}.includes('rays leave towards')", 10), p.ev(TEXT('camera'))[:200])
    check("  its section stays open" + tag, not p.ev(f"{N('camera')}.querySelector('.ui-section-body').hidden"))
    errors = p.page_errors()
    check("no errors" + tag, not errors, str(errors[:3]))
    p.close()
print()
print("FAILED: %d" % len(fails) if fails else "ok: the TM-25 panel reading files itself")
sys.exit(1 if fails else 0)
