"""The Lisp console in the web editor (Data → λ Lisp console): AutoLISP
(acadlisp) on the luminaire in work. A script reads the luminaire, changes
it (the editor takes it over), defines functions that stay, saves a file,
and `APP-SHOW` switches the editor's tab; back on the console its history
is as it was.

    python3 crates/eulumdat-wasm/checks/lisp.py [--shots]
"""
import json, os, sys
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


ROOT = '[data-screen="lisp-console"]'
N = lambda node: f"document.querySelector('{ROOT} [data-node=\"{node}\"]')"
TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '').trim()"
RUNS = f"parseInt(({N('history')} || {{dataset: {{}}}}).dataset.runs || '0')"


def run(p, code):
    """Type the code like a user and press Run; wait for its entry."""
    before = p.ev(RUNS)
    p.ev(f"""(() => {{ const e = {N('code')}.querySelector('textarea'); e.focus();
        e.value = {json.dumps(code)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}}));
        e.dispatchEvent(new Event('change', {{bubbles: true}})); e.blur(); }})()""")
    p.pump(0.5)
    p.ev(f"{N('run')}.querySelector('[data-part]').click()")
    wait(p, f"{RUNS} > {before}", 10)
    last = p.ev(RUNS) - 1
    return p.ev(TEXT(f"history/r{last}/value"))


def catch_downloads(p):
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.text()).then(t => window.__saved.push({name, head: t.slice(0, 12)}));
        }; })()""")


p = browser.Page("wide", "en", viewport=(1300, 900))
p.open("/app/#tab=lisp&sample=road-luminaire", settle=8)
check("the console is the Data group's second tab", wait(p, f"!!document.querySelector('.lisp-tab {ROOT}')", 30))
check("nothing run yet", wait(p, f"!!{N('history/nothing')}", 10))
catch_downloads(p)

value = run(p, "(LDT-FLUX)")
check("it reads the luminaire in work (road, 33 200 lm)", value == "= 33200.0", value)
value = run(p, "(defun lm/w () (/ (LDT-FLUX) (LDT-WATTS)))\n(lm/w)")
check("a function defined and called", value.startswith("= 120.2"), value)
value = run(p, "(NOPE)")
check("an error is shown as such", "no function definition" in value.lower(), value)
check("…and marked", p.ev(f"{N('history/r2')}.dataset.ok") == "false")

# a change goes into the editor
value = run(p, '(LDT-SET-NAME "Road, scripted")')
check("a change is taken over", value == "= T", value)
check("the editor's luminaire carries it", wait(p, "document.body.innerText.includes('Road, scripted')", 10))

# a file it saves is the browser's download
run(p, '(LDT-SAVE "road.ies")')
check("LDT-SAVE downloads the file", wait(p, "window.__saved.length > 0", 10))
saved = json.loads(p.ev("JSON.stringify(window.__saved)") or "[]")
check("as IES text", bool(saved) and saved[0]["name"] == "road.ies" and saved[0]["head"].startswith("IES"), saved)

if SHOTS:
    p.shot("lisp_console.png")

# APP-SHOW switches the editor's tab
run(p, '(APP-SHOW "diagrams" "view" "heatmap")')
check("APP-SHOW shows the heatmap tab",
      wait(p, "[...document.querySelectorAll('button.tab.active')].some(b => /heat/i.test(b.innerText))", 10))
# back to the console: as it was, and the definition still there
p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.trim() === 'Data')?.click()")
p.pump(0.5)
p.ev("[...document.querySelectorAll('button.tab')].find(b => b.innerText.includes('Lisp'))?.click()")
check("the console is back", wait(p, f"!!{N('history')}", 10))
check("with its history", p.ev(RUNS) >= 6, p.ev(RUNS))
value = run(p, "(lm/w)")
check("and its definitions", value.startswith("= 120.2"), value)

print("\n" + ("all good" if not fails else f"{len(fails)} FAILED: {fails}"))
sys.exit(1 if fails else 0)
