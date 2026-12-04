"""The quiz is the app's shared screen `quiz` (the old separate quiz app is gone; `quiz.html` forwards
to it): a level and three questions chosen, answered (one skipped), the results by category; the way
back to the app; in German; the start page's card opens it.

    python3 crates/eulumdat-wasm/checks/quiz.py
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

Q = '[data-screen="quiz"]'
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


def n(node):
    return f'{Q} [data-node="{node}"]'


def press(p, node):
    return p.ev(f"""(() => {{ const e = document.querySelector('{n(node)}');
        const b = e && (e.matches('button') ? e : e.querySelector('button')); if (!b || b.disabled) return false;
        b.click(); return true; }})()""")


def run():
    print("== the quiz is the shared screen")
    p = browser.Page("wide", "en", viewport=(1300, 1100))
    p.open("/app/?screen=quiz", settle=6)
    check("the quiz screen", wait(p, f"!!document.querySelector('{n('start')}')", 20))
    check("a way back to the app", p.ev("(document.querySelector('.shell-back') || {}).getAttribute('href') === './'"))
    available = int(p.ev(f"(document.querySelector('{n('available')}') || {{dataset: {{}}}}).dataset.available || '0'") or 0)
    check("questions available", available > 100, available)
    p.ev(f"document.querySelector('{n('level')} [data-part=option][data-key=\"beginner\"]').click()")
    p.pump(0.4)
    fewer = int(p.ev(f"document.querySelector('{n('available')}').dataset.available") or 0)
    check("a level: fewer questions", 0 < fewer < available, (fewer, available))
    p.ev(f"""(() => {{ const e = document.querySelector('{n('count')} input[type=range]'); e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}}));
        e.value = '3'; e.dispatchEvent(new Event('input', {{bubbles: true}})); e.dispatchEvent(new Event('change', {{bubbles: true}})); }})()""")
    p.pump(0.4)
    press(p, "start")
    check("the first question", wait(p, f"!!document.querySelector('{n('question')}')", 8))
    # answered, skipped, answered
    press(p, "o0")
    check("an answer: told right or wrong", wait(p, f"!!document.querySelector('{n('feedback')}')", 5))
    press(p, "next")
    check("the second question", wait(p, f"!document.querySelector('{n('feedback')}') && !!document.querySelector('{n('o0')}')", 5))
    press(p, "skip")
    check("skipped: the third", wait(p, f"!!document.querySelector('{n('o1')}')", 5))
    press(p, "o1")
    wait(p, f"!!document.querySelector('{n('next')}')", 5)
    press(p, "next")
    check("the results", wait(p, f"!!document.querySelector('{n('score')}')", 6))
    total = p.ev(f"document.querySelector('{n('score')}').dataset.total")
    check("…of three questions", total == "3", total)
    check("…by category", p.ev(f"!!document.querySelector('{n('by_category_title')}')"))
    press(p, "again")
    check("again from the start", wait(p, f"!!document.querySelector('{n('start')}')", 5))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()
    # in German
    p = browser.Page("wide", "de", viewport=(1300, 1100))
    p.open("/app/?screen=quiz", settle=6)
    check("in German", wait(p, f"(document.querySelector('{n('start')}') || {{innerText: ''}}).innerText.includes('Quiz')", 15),
          p.ev(f"(document.querySelector('{n('start')}') || {{innerText: ''}}).innerText"))
    p.close()
    # the old address forwards
    p = browser.Page("wide", "en", viewport=(1300, 1100))
    p.open("/app/quiz.html", settle=6)
    check("quiz.html forwards to the screen", wait(p, f"!!document.querySelector('{n('start')}')", 20), p.ev("location.href"))
    p.close()
    # the start page's card
    p = browser.Page("wide", "en", viewport=(1300, 1100))
    p.open("/app/", settle=10)
    card = p.ev("(document.querySelector('[data-screen=\"overview\"] [data-node$=\"/quiz\"]') || {dataset: {}}).dataset.node")
    if card:
        p.ev(f"document.querySelector('[data-node=\"{card}\"] [data-part]').click()")
    check("the start page's card opens it", wait(p, f"!!document.querySelector('{n('start')}')", 15), card)
    p.close()


if __name__ == "__main__":
    run()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the quiz is the shared screen")
