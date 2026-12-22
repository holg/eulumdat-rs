"""Candelabra Pro in the copy of the app from outside the store (`direct`).

That copy shows what is Pro and cannot sell it: the Pro screen says where it
is sold and has no purchase buttons; a paid tool's save leads there and stays
locked; a free save (a diagram) still asks where to put the file.

    python3 EulumdatAndroid/checks/pro.py [--apk path] [--shots]
"""

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from android import App, Checks  # noqa: E402

REPO = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(REPO, "tmp", "checks", "android")


def main():
    shots = "--shots" in sys.argv
    app = App()
    if "--apk" in sys.argv:
        app.install(sys.argv[sys.argv.index("--apk") + 1])
    os.makedirs(OUT, exist_ok=True)
    c = Checks("pro (direct copy)")
    app.clear_log()

    app.open("pro", cold=True, wait=4)
    c.check("the Pro screen says where Pro is sold", app.node("elsewhere") is not None)
    c.check("no purchase button", app.node("buy", scroll=False) is None)
    c.check("no restore button", app.node("restore", scroll=False) is None)
    c.check("what Pro holds is listed", app.node("includes") is not None)
    if shots:
        app.scroll_to_top()
        app.screenshot(os.path.join(OUT, "pro_direct.png"))

    # a paid tool's save: the Pro screen, nothing saved
    app.open("luminaire", "sample=road-luminaire", wait=3)
    app.open("street", wait=4)
    c.check("the street designer opens (the tool is free to use)", app.node("layout/spacing") is not None)
    app.tap("exports/plan_svg")
    time.sleep(2.5)
    c.check("a paid save leads to the Pro screen", app.node("elsewhere") is not None)
    asked = app.node("asked")
    c.check("it names the tool", asked is not None and "Street" in " ".join(asked.texts + [asked.text]), repr(asked))

    # a free save: the system asks where to put the file
    app.open("diagrams", wait=4)
    app.tap("save")
    time.sleep(2.5)
    focus = app.shell("dumpsys", "window", "displays")
    c.check("a diagram is saved without Pro", "documentsui" in focus.lower(), "no file dialog in front")
    app.key("KEYCODE_BACK")
    c.check("nothing crashed", not app.crashes(), "\n".join(app.crashes()))
    sys.exit(c.done())


if __name__ == "__main__":
    main()
