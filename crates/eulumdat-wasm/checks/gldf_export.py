"""File › GLDF on the web: the luminaire in work saved as a GLDF container
(gldf-rs, as gldf.icu makes one), through its LDT, or through its TM-33
document when it has a spectrum.

    python3 crates/eulumdat-wasm/checks/gldf_export.py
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


def catch_downloads(p):
    """What the page saves is kept in the page: its name, first bytes, size."""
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


MENU = "[...document.querySelectorAll('[data-screen=\"app-bar\"] [data-node=\"file\"] [data-part=menu-item]')]"
ITEM = f"{MENU}.find(e => e.dataset.key === 'gldf')"

for sample in ["road-luminaire", "demo-led-3000k"]:
    print(f"== {sample}")
    p = browser.Page("wide", "en", viewport=(1300, 900))
    p.open(f"/app/#tab=info&sample={sample}", settle=8)
    catch_downloads(p)
    check("File › GLDF is offered", wait(p, f"!!{ITEM}", 30))
    p.ev(f"{ITEM}.click()")
    got = wait(p, "window.__saved.length > 0", 15)
    saved = json.loads(p.ev("JSON.stringify(window.__saved)") or "[]")
    first = saved[0] if saved else {}
    check("a .gldf file is saved", got and first.get("name", "").endswith(".gldf"), saved)
    check("a zip (the GLDF container)", first.get("head") == "PK" and first.get("size", 0) > 1000, first)

print("\n" + ("all good" if not fails else f"{len(fails)} FAILED: {fails}"))
sys.exit(1 if fails else 0)
