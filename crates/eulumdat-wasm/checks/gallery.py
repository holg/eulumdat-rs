"""The web's screen renderer against the gallery (eulumdat_app::screens::gallery):
every node kind is drawn and every control does what it should, driven with
real DOM input. Run twice: in process, and in wire mode (every event and
patch through JSON, as to a native renderer).

    python3 crates/eulumdat-wasm/checks/gallery.py [--shots]
"""
import base64, json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

SHOTS = "--shots" in sys.argv
fails = []
KINDS = ["button", "card", "choice", "dialog", "divider", "document", "file_pick", "graphic", "label", "list",
         "notice", "number", "progress", "screen", "section", "split", "stack", "table", "tabs", "text",
         "text_area", "toggle", "value", "viewport"]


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


N = lambda node: f"document.querySelector('[data-screen=\"gallery\"] [data-node=\"{node}\"]')"
TEXT = lambda node: f"(({N(node)} || {{innerText: ''}}).innerText || '')"


def click(p, node, sel="[data-part]"):
    return p.ev(f"(() => {{ const n = {N(node)}; const e = n && n.querySelector('{sel}'); if (!e) return false; e.click(); return true; }})()")


def type_in(p, node, text, commit=True, sel="input, textarea"):
    """Type like a user: focus, the value, input events, then change + blur."""
    done = "e.dispatchEvent(new Event('change', {bubbles: true})); e.blur();" if commit else ""
    return p.ev(f"""(() => {{ const e = {N(node)}.querySelector('{sel}'); if (!e) return false; e.focus();
        e.value = {json.dumps(text)}; e.dispatchEvent(new InputEvent('input', {{bubbles: true}})); {done} return true; }})()""")


def kinds(p):
    return set(json.loads(p.ev("JSON.stringify([...new Set([...document.querySelectorAll('[data-screen=\"gallery\"] [data-kind]')].map(e => e.dataset.kind))])")))


def set_files(p, selector, paths):
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    node = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": selector})
    p.send("DOM.setFileInputFiles", {"files": paths, "nodeId": node["nodeId"]})


def shot(p, name):
    if not SHOTS:
        return
    data = p.send("Page.captureScreenshot", {"format": "png", "captureBeyondViewport": True})["data"]
    out = browser.out(f"gallery_{name}.png")
    open(out, "wb").write(base64.b64decode(data))
    print("  shot", out)


def rect(p, js):
    """left, top, width, height of the element `js` names (CSS px in the viewport)."""
    return json.loads(p.ev(f"(() => {{ const e = {js}; if (!e) return 'null'; const r = e.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height]); }})()"))


def mouse(p, kind, x, y, buttons=0, **more):
    args = {"type": kind, "x": x, "y": y, "buttons": buttons, "button": "left" if kind in ("mousePressed", "mouseReleased") else "none",
            "clickCount": 1 if kind in ("mousePressed", "mouseReleased") else 0}
    args.update(more)
    p.send("Input.dispatchMouseEvent", args)


def drag(p, x0, y0, x1, y1, steps=8):
    """A real drag: press, move in steps, release."""
    mouse(p, "mouseMoved", x0, y0)
    mouse(p, "mousePressed", x0, y0, 1)
    for i in range(1, steps + 1):
        mouse(p, "mouseMoved", x0 + (x1 - x0) * i / steps, y0 + (y1 - y0) * i / steps, 1)
        p.pump(0.03)
    mouse(p, "mouseReleased", x1, y1, 0)
    p.pump(0.2)


def graphics(p):
    """The graphic node: its overlay, a handle dragged with the mouse, taps, the camera."""
    plan = N("tabs/picture/plan")
    stage = f"{plan}.querySelector('[data-part=graphic]')"
    lamp = f"{plan}.querySelector('[data-handle=lamp]')"
    label = f"({plan}.querySelector('.ui-g-text') || {{innerText: ''}}).innerText"
    p.ev(f"{plan}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    check("the overlay: a dashed frame, a text, a handle",
          p.ev(f"!!{plan}.querySelector('.ui-graphic-over polygon[stroke-dasharray]') && !!{lamp} && {label} === '60.0 / 40.0'"), p.ev(label))
    # a picture of the overlay (a resource of its own) is drawn where the screen puts it
    arrow = f"{plan}.querySelector('.ui-graphic-over image')"
    check("the overlay's picture is there", wait(p, f"!!{arrow} && ({arrow}.getAttribute('href') || '').length > 20 && {arrow}.getAttribute('opacity') === '0.85'", 4),
          p.ev(f"{arrow} ? {arrow}.outerHTML.slice(0, 160) : 'no image'"))
    a, stage_box = rect(p, arrow), rect(p, stage)
    unit = stage_box[2] / 120.0
    check("at its place and size in the world",
          abs(a[0] - (stage_box[0] + 92 * unit)) < 1.5 and abs(a[1] - (stage_box[1] + 14 * unit)) < 1.5 and abs(a[2] - 14 * unit) < 1.5 and abs(a[3] - 14 * unit) < 1.5,
          f"{a} in {stage_box}")
    box, h = rect(p, stage), rect(p, lamp)
    per_unit = box[2] / 120.0
    hx, hy = h[0] + h[2] / 2, h[1] + h[3] / 2
    check("the handle sits where the screen put it", abs(hx - (box[0] + 60 * per_unit)) < 1.5 and abs(hy - (box[1] + 40 * per_unit)) < 1.5, f"{hx},{hy} in {box}")
    # grabbed a little off its centre: it must not jump under the pointer
    drag(p, hx + 3, hy - 2, hx + 3 + 20 * per_unit, hy - 2 + 10 * per_unit)
    check("a drag moves it by what the pointer moved", wait(p, f"{label} === '80.0 / 50.0'", 3), p.ev(label))
    h2 = rect(p, lamp)
    check("and it is drawn there", abs(h2[0] + h2[2] / 2 - (hx + 20 * per_unit)) < 1.5 and abs(h2[1] + h2[3] / 2 - (hy + 10 * per_unit)) < 1.5, str(h2))
    check("the same element type, no ring left on it", p.ev(f"!{lamp}.classList.contains('is-held')"))
    # the screen holds it inside the room: dragged far out, it stops at the wall
    hx, hy = h2[0] + h2[2] / 2, h2[1] + h2[3] / 2
    drag(p, hx, hy, box[0] + box[2] + 60, hy)
    check("the screen's limit holds", wait(p, f"{label} === '110.0 / 50.0'", 3), p.ev(label))
    h3 = rect(p, lamp)
    hx, hy = h3[0] + h3[2] / 2, h3[1] + h3[3] / 2
    drag(p, hx, hy, hx - 60 * per_unit, hy)
    check("and back into the room", wait(p, f"{label} === '50.0 / 50.0'", 3), p.ev(label))
    # a tap on empty space is the screen's
    tx, ty = box[0] + 30 * per_unit, box[1] + 60 * per_unit
    mouse(p, "mouseMoved", tx, ty)
    mouse(p, "mousePressed", tx, ty, 1)
    mouse(p, "mouseReleased", tx, ty, 0)
    check("a tap leaves the screen's mark", wait(p, f"{plan}.querySelectorAll('.ui-g-dot').length === 1", 3))
    dot = rect(p, f"{plan}.querySelector('.ui-g-dot')")
    check("where it was made", abs(dot[0] + dot[2] / 2 - tx) < 1.5 and abs(dot[1] + dot[3] / 2 - ty) < 1.5, str(dot))
    # the camera: the plain wheel is the page's, ctrl + wheel zooms about the pointer
    cam = f"{plan}.querySelector('.ui-graphic-cam').style.transform"
    mouse(p, "mouseWheel", tx, ty, deltaX=0, deltaY=-240)
    p.pump(0.3)
    check("the plain wheel does not zoom this one", p.ev(cam) == "", p.ev(cam))
    p.ev(f"{plan}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    box = rect(p, stage)
    tx, ty = box[0] + 30 * per_unit, box[1] + 60 * per_unit
    mouse(p, "mouseWheel", tx, ty, deltaX=0, deltaY=-70, modifiers=2)
    check("ctrl + wheel zooms", wait(p, f"{cam}.includes('scale(')", 3), p.ev(cam))
    dot2 = rect(p, f"{plan}.querySelector('.ui-g-dot')")
    check("about the pointer (the mark under it stays)", abs(dot2[0] + dot2[2] / 2 - tx) < 2 and abs(dot2[1] + dot2[3] / 2 - ty) < 2, str(dot2))
    zoom = float(p.ev(f"{cam}.match(/scale\\(([0-9.]+)\\)/)[1]"))
    check("closer", 1.4 < zoom < 2.4, str(zoom))
    # zoomed: a drag on empty space moves the picture, a handle still drags right
    before = rect(p, lamp)
    drag(p, box[0] + box[2] * 0.5, box[1] + box[3] * 0.3, box[0] + box[2] * 0.5 - 40, box[1] + box[3] * 0.3 - 20)
    after = rect(p, lamp)
    check("a drag on empty space moves the zoomed picture", abs((after[0] - before[0]) + 40) < 2 and abs((after[1] - before[1]) + 20) < 2, f"{before} {after}")
    check("without telling the screen a tap", p.ev(f"{plan}.querySelectorAll('.ui-g-dot').length") == 1)
    hx, hy = after[0] + after[2] / 2, after[1] + after[3] / 2
    inside = box[0] < hx < box[0] + box[2] and box[1] < hy < box[1] + box[3]
    if inside:
        drag(p, hx, hy, hx - 20 * per_unit * zoom, hy)
        check("a handle dragged in the zoomed picture moves in the world's measure", wait(p, f"{label} === '30.0 / 50.0'", 3), p.ev(label))
    else:
        check("the handle is in the zoomed picture", False, f"{hx},{hy} {box}")
    click(p, "tabs/picture/plan", "[data-part=camera][data-key=reset]")
    check("the reset button shows all again", wait(p, f"{cam} === ''", 3), p.ev(cam))
    # the picture the wheel zooms
    curve = N("tabs/diagram/curve")
    p.ev(f"{curve}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    cbox = rect(p, f"{curve}.querySelector('[data-part=graphic]')")
    ccam = f"{curve}.querySelector('.ui-graphic-cam').style.transform"
    mouse(p, "mouseWheel", cbox[0] + cbox[2] / 2, cbox[1] + cbox[3] / 2, deltaX=0, deltaY=-300)
    check("a diagram's plain wheel zooms it", wait(p, f"{ccam}.includes('scale(')", 3), p.ev(ccam))
    click(p, "tabs/diagram/curve", "[data-part=camera][data-key=out]")
    click(p, "tabs/diagram/curve", "[data-part=camera][data-key=out]")
    check("the − button zooms out to all", wait(p, f"{ccam} === ''", 3), p.ev(ccam))


def key(p, name, code=None, vk=0, shift=False):
    for kind in ("keyDown", "keyUp"):
        p.send("Input.dispatchKeyEvent", {"type": kind, "key": name, "code": code or name, "windowsVirtualKeyCode": vk, "modifiers": 8 if shift else 0})


def table_to_edit(p):
    """A table whose cells are fields: typed with the keyboard, walked with Enter and the arrows."""
    table = N("tabs/table/edit")
    cell = lambda row, col: f"{table}.querySelector('tr[data-key={row}] input[data-key={col}]')"
    read = TEXT("tabs/table/edit_read")
    p.ev(f"{table}.scrollIntoView({{block: 'center'}})")
    p.pump(0.3)
    check("cells of an editable column are fields", p.ev(f"{table}.querySelectorAll('input.ui-cell').length") == 6 and p.ev(f"{cell('office', 'height')}.value") == "0.75"
          and p.ev(f"{cell('office', 'height')}.inputMode") == "decimal")
    p.ev(f"window.__cell = {cell('office', 'height')}; window.__row = {table}.querySelector('tr[data-key=office]')")
    # click into a cell: its text is selected, typing replaces it
    r = rect(p, cell("office", "height"))
    mouse(p, "mousePressed", r[0] + r[2] / 2, r[1] + r[3] / 2, 1)
    mouse(p, "mouseReleased", r[0] + r[2] / 2, r[1] + r[3] / 2, 0)
    p.send("Input.insertText", {"text": "0,85"})
    p.pump(0.2)
    check("while it is typed the screen is not told", "0.75" in p.ev(read), p.ev(read))
    key(p, "Enter", "Enter", 13)
    check("Enter tells the screen", wait(p, f"{read}.includes('heights 0.85')", 3), p.ev(read))
    check("the cell shows the number as the screen writes it", p.ev("window.__cell.value") == "0.85")
    check("the same elements still", p.ev(f"window.__cell === {cell('office', 'height')} && window.__row === {table}.querySelector('tr[data-key=office]')"))
    check("and the cell below is the one being edited", p.ev(f"document.activeElement === {cell('corridor', 'height')}"))
    # typed there, left with the arrow up: taken as it is left
    p.send("Input.insertText", {"text": "1.2"})
    key(p, "ArrowUp", "ArrowUp", 38)
    check("an arrow leaves the cell and its number is taken", wait(p, f"{read}.includes('0.85 / 1.20')", 3) and p.ev(f"document.activeElement === {cell('office', 'height')}"), p.ev(read))
    # what is no number is not taken: the cell shows what was there
    p.send("Input.insertText", {"text": "high"})
    key(p, "Enter", "Enter", 13)
    p.pump(0.3)
    check("what is no number is not taken", p.ev("window.__cell.value") == "0.85" and "0.85 / 1.20" in p.ev(read), p.ev("window.__cell.value"))
    # Escape puts back what the screen said
    p.ev(f"{cell('stairs', 'target')}.focus()")
    p.send("Input.insertText", {"text": "999"})
    key(p, "Escape", "Escape", 27)
    p.pump(0.3)
    check("Escape undoes the typing", p.ev(f"{cell('stairs', 'target')}.value") == "150" and "targets together 750" in p.ev(read), p.ev(read))
    # a click elsewhere leaves the cell too
    p.ev(f"{cell('stairs', 'target')}.focus()")
    p.send("Input.insertText", {"text": "200"})
    p.ev("document.activeElement.blur()")
    check("leaving a cell takes its number", wait(p, f"{read}.includes('targets together 800')", 3), p.ev(read))


def run(mode):
    print(f"== {mode}")
    p = browser.Page("wide", "en")
    q = "?screen=gallery" + ("&wire=1" if mode == "wire" else "")
    p.open(f"/app/{q}", settle=4)
    check("the gallery is shown", wait(p, f"!!{N('root')}", 30))
    seen = kinds(p)
    shot(p, f"{mode}_controls")

    print(" numbers")
    type_in(p, "tabs/numbers/length", "3,5")
    check("a typed number with a decimal comma", wait(p, f"{TEXT('tabs/numbers/numbers_read')}.includes('length 3.5 m')", 4), p.ev(TEXT("tabs/numbers/numbers_read")))
    check("the field shows it as the screen formats it", p.ev(f"{N('tabs/numbers/length')}.querySelector('input').value") == "3.5")
    type_in(p, "tabs/numbers/length", "abc")
    p.pump(0.3)
    check("text that is no number stays, marked", p.ev(f"(() => {{ const e = {N('tabs/numbers/length')}.querySelector('input'); return e.value === 'abc' && e.classList.contains('ui-invalid'); }})()"),
          p.ev(f"{N('tabs/numbers/length')}.querySelector('input').value"))
    check("and the value is the one before", "length 3.5 m" in p.ev(TEXT("tabs/numbers/numbers_read")))
    type_in(p, "tabs/numbers/length", "80")
    check("a number clears the mark and is held to the range", wait(p, f"(() => {{ const e = {N('tabs/numbers/length')}.querySelector('input'); return e.value === '50.0' && !e.classList.contains('ui-invalid'); }})()", 4),
          p.ev(f"{N('tabs/numbers/length')}.querySelector('input').value"))
    p.ev(f"window.__s = {N('tabs/numbers/level')}.querySelector('input[type=range]')")
    same = True
    for i in range(40):
        p.ev(f"""(() => {{ const e = window.__s; e.dispatchEvent(new PointerEvent('pointerdown', {{bubbles: true}})); e.value = '{i / 40:.3f}';
            e.dispatchEvent(new Event('input', {{bubbles: true}})); }})()""")
        same = same and p.ev(f"window.__s === {N('tabs/numbers/level')}.querySelector('input[type=range]')")
    p.ev("window.__s.dispatchEvent(new Event('change', {bubbles: true}))")
    p.pump(0.3)
    check("a slider keeps its element through a drag", same)
    check("and its value arrives snapped", "level 0.95" in p.ev(TEXT("tabs/numbers/numbers_read")) or "level 1.00" in p.ev(TEXT("tabs/numbers/numbers_read")), p.ev(TEXT("tabs/numbers/numbers_read")))
    click(p, "tabs/numbers/count", "[data-part=step][data-key=\"1\"]")
    click(p, "tabs/numbers/count", "[data-part=step][data-key=\"1\"]")
    click(p, "tabs/numbers/count", "[data-part=step][data-key=\"-1\"]")
    check("a stepper steps", wait(p, f"{TEXT('tabs/numbers/numbers_read')}.includes('count 4')", 4), p.ev(TEXT("tabs/numbers/numbers_read")))

    print(" choices and toggles")
    check("a menu has its groups and a disabled entry", p.ev(f"(() => {{ const s = {N('tabs/choices/fruit')}.querySelector('select'); return s.querySelectorAll('optgroup').length === 2 && s.querySelector('option[value=kale]').disabled && s.value === 'apple'; }})()"))
    p.ev(f"(() => {{ const s = {N('tabs/choices/fruit')}.querySelector('select'); s.value = 'leek'; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()")
    click(p, "tabs/choices/size", "[data-key=l]")
    click(p, "tabs/choices/way", "[data-key=seated]")
    click(p, "tabs/choices/colours", "[data-key=blue]")
    click(p, "tabs/choices/colours", "[data-key=amber]")
    check("menu, segments, radio and chips arrive", wait(p, f"{TEXT('tabs/choices/choices_read')} === 'leek · l · seated · blue'", 4), p.ev(TEXT("tabs/choices/choices_read")))
    check("the chosen ones are marked", p.ev(f"{N('tabs/choices/size')}.querySelector('[data-key=l]').classList.contains('on') && {N('tabs/choices/colours')}.querySelector('[data-key=blue]').classList.contains('on') && !{N('tabs/choices/colours')}.querySelector('[data-key=amber]').classList.contains('on')"))
    click(p, "tabs/toggles/switch", "input")
    check("a switch", wait(p, f"{N('tabs/toggles/switch')}.querySelector('input').checked === true", 3))
    check("a control that is off cannot be used", p.ev(f"{N('tabs/toggles/locked')}.querySelector('input').disabled && {N('tabs/toggles/locked')}.classList.contains('ui-off')"))

    print(" text")
    type_in(p, "tabs/texts/query", "lux", commit=False)
    check("a live field tells after its pause", wait(p, f"{TEXT('tabs/texts/texts_read')}.includes('search “lux”')", 3), p.ev(TEXT("tabs/texts/texts_read")))
    check("and keeps what is typed while focused", p.ev(f"{N('tabs/texts/query')}.querySelector('input').value") == "lux")
    type_in(p, "tabs/texts/day", "2026-02-01")
    type_in(p, "tabs/texts/name", "Hall 4")
    check("a date and a name", wait(p, f"{TEXT('tabs/texts/texts_read')}.startsWith('Hall 4') && {TEXT('tabs/texts/texts_read')}.includes('2026-02-01')", 3), p.ev(TEXT("tabs/texts/texts_read")))
    check("the text area's remark names its line", p.ev(f"{N('tabs/texts/notes')}.querySelectorAll('.ui-remark').length === 1 && {N('tabs/texts/notes')}.querySelector('.ui-remark').dataset.line === '3'"))
    type_in(p, "tabs/texts/notes", "1 2\n3 4", commit=False)
    check("remarks follow the typing after a pause", wait(p, f"{N('tabs/texts/notes')}.querySelectorAll('.ui-remark').length === 0", 3))
    check("the text area keeps the typed text", p.ev(f"{N('tabs/texts/notes')}.querySelector('textarea').value") == "1 2\n3 4")
    # an input method composing (Chinese pinyin): the screen hears nothing until the text is committed
    read = TEXT("tabs/texts/texts_read")
    p.ev(f"{N('tabs/texts/query')}.querySelector('input').focus(); {N('tabs/texts/query')}.querySelector('input').value = ''")
    p.ev(f"{N('tabs/texts/query')}.querySelector('input').dispatchEvent(new InputEvent('input', {{bubbles: true}}))")
    wait(p, f"{read}.includes('search “”')", 3)
    p.ev("window.__heard = []; new MutationObserver(() => window.__heard.push(%s)).observe(%s, {childList: true, characterData: true, subtree: true})" % (read, N("tabs/texts/texts_read")))
    for part in ["n", "ni", "ni h", "ni hao"]:
        p.send("Input.imeSetComposition", {"text": part, "selectionStart": len(part), "selectionEnd": len(part)})
        p.pump(0.3)
    check("text being composed is not told", p.ev("window.__heard.length") == 0 and p.ev(f"{N('tabs/texts/query')}.querySelector('input').value") == "ni hao", p.ev("JSON.stringify(window.__heard)"))
    p.send("Input.insertText", {"text": "你好"})
    check("what the input method commits arrives, once", wait(p, f"{read}.includes('search “你好”')", 3) and p.ev("window.__heard.length") == 1, p.ev("JSON.stringify(window.__heard)"))

    print(" buttons, files, dialog")
    click(p, "tabs/buttons/plain")
    click(p, "tabs/buttons/primary")
    check("buttons press", wait(p, f"{TEXT('presses')}.includes('2') && {TEXT('last')}.includes('primary')", 3), p.ev(TEXT("last")))
    check("an intent reaches the shell", wait(p, "document.querySelector('.shell-asked').dataset.count === '1' && document.querySelector('.shell-asked').innerText.includes('gallery')", 3))
    click(p, "tabs/buttons/danger")
    p.pump(0.3)
    check("a button that asks first asks", "Really delete?" in p.ev(TEXT("tabs/buttons/danger")) and "primary" in p.ev(TEXT("last")), p.ev(TEXT("tabs/buttons/danger")))
    click(p, "tabs/buttons/danger")
    check("and does it on the second press", wait(p, f"{TEXT('last')}.includes('deleted')", 3))
    p.ev(f"{N('tabs/buttons/menu')}.querySelector('details').open = true")
    check("a menu button lists its items", p.ev(f"{N('tabs/buttons/menu')}.querySelectorAll('[data-part=menu-item]').length === 3 && {N('tabs/buttons/menu')}.querySelector('[data-key=gone]').disabled"))
    click(p, "tabs/buttons/menu", "[data-key=share]")
    check("its item arrives and the menu folds", wait(p, f"{TEXT('last')}.includes('menu share') && !{N('tabs/buttons/menu')}.querySelector('details').open", 3), p.ev(TEXT("last")))
    set_files(p, "[data-node=\"tabs/buttons/file\"] input[type=file]", [os.path.join(browser.ROOT, "crates/eulumdat-wasm/templates/road_luminaire.ldt")])
    check("a picked file is listed", wait(p, f"{TEXT('tabs/buttons/files')}.includes('road_luminaire.ldt')", 4), p.ev(TEXT("tabs/buttons/files")))
    # files dropped on the screen: those of the kinds it takes come like picked ones
    took = p.ev(f"""(() => {{
        const data = new DataTransfer();
        data.items.add(new File(['x'], 'dropped.IES'));
        data.items.add(new File(['x'], 'notes.txt', {{type: 'text/plain'}}));
        const root = document.querySelector('[data-screen="gallery"]');
        const over = new DragEvent('dragover', {{dataTransfer: data, bubbles: true, cancelable: true}});
        root.querySelector('[data-node="tabs"]').dispatchEvent(over);
        const drop = new DragEvent('drop', {{dataTransfer: data, bubbles: true, cancelable: true}});
        root.querySelector('[data-node="tabs"]').dispatchEvent(drop);
        return over.defaultPrevented && drop.defaultPrevented;
    }})()""")
    check("a drop on the screen is the screen's (the browser does not open the file)", took is True)
    check("a dropped file of a kind the screen takes is listed, another is not",
          wait(p, f"{TEXT('tabs/buttons/files')}.includes('dropped dropped.IES')", 4) and "notes.txt" not in p.ev(TEXT("tabs/buttons/files")), p.ev(TEXT("tabs/buttons/files")))
    click(p, "tabs/buttons/dialog")
    check("a dialog opens", wait(p, f"!!{N('ask')} && !!{N('ask')}.querySelector('[role=dialog]')", 3))
    seen |= kinds(p)
    shot(p, f"{mode}_dialog")
    type_in(p, "ask/answer", "yes please")
    click(p, "ask", "[data-part=action][data-key=ok]")
    check("its action closes it", wait(p, f"!{N('ask')} && {TEXT('last')}.includes('dialog ok')", 3), p.ev(TEXT("last")))
    click(p, "tabs/buttons/dialog")
    wait(p, f"!!{N('ask')}", 3)
    p.ev(f"{N('ask')}.querySelector('input').dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}}))")
    check("Escape dismisses it", wait(p, f"!{N('ask')} && {TEXT('last')}.includes('dismissed')", 3), p.ev(TEXT("last")))
    click(p, "tabs/buttons/dialog")
    wait(p, f"!!{N('ask')}", 3)
    p.ev(f"{N('ask')}.querySelector('[role=dialog]').click()")
    p.pump(0.3)
    check("a click inside leaves it open", p.ev(f"!!{N('ask')}"))
    p.ev(f"{N('ask')}.querySelector('[data-part=backdrop]').click()")
    check("a click on the backdrop dismisses it", wait(p, f"!{N('ask')}", 3))

    print(" output")
    click(p, "tabs", "[data-part=option][data-key=output]")
    check("the output tab", wait(p, f"!!{N('tabs/table/grids')}", 4))
    seen |= kinds(p)
    shot(p, f"{mode}_output")
    first = lambda: p.ev(f"{N('tabs/table/grids')}.querySelector('tbody tr').dataset.key")
    check("the table starts sorted by name", first() == "carriageway", str(first()))
    click(p, "tabs/table/grids", "th[data-key=em]")
    check("a header sorts", wait(p, f"{N('tabs/table/grids')}.querySelector('tbody tr').dataset.key === 'facade'", 3), str(first()))
    click(p, "tabs/table/grids", "th[data-key=em]")
    check("again: the other way", wait(p, f"{N('tabs/table/grids')}.querySelector('tbody tr').dataset.key === 'carriageway' && {TEXT('tabs/table/table_read')}.includes('em ↓')", 3), p.ev(TEXT("tabs/table/table_read")))
    click(p, "tabs/table/grids", "tr[data-key=cycle]")
    check("a row is picked", wait(p, f"{N('tabs/table/grids')}.querySelector('tr[data-key=cycle]').classList.contains('on')", 3))
    check("a row's tone", p.ev(f"{N('tabs/table/grids')}.querySelector('tr[data-key=facade]').classList.contains('ui-tone-warning')"))
    click(p, "tabs/notices/info", "[data-part=action]")
    check("a notice's action", wait(p, f"{TEXT('last')}.includes('notice more')", 3), p.ev(TEXT("last")))
    check("progress with and without an end", p.ev(f"{N('tabs/notices/work')}.querySelector('progress').hasAttribute('value') && !{N('tabs/notices/busy')}.querySelector('progress').hasAttribute('value')"))
    click(p, "tabs/notices/work")
    check("progress can be stopped", wait(p, f"!{N('tabs/notices/work')}", 3))
    check("a section the screen keeps starts folded", p.ev(f"{N('tabs/folded')}.querySelector('.ui-section-body').hidden"))
    click(p, "tabs/folded", "[data-part=fold]")
    check("and opens when the screen says so", wait(p, f"!{N('tabs/folded')}.querySelector('.ui-section-body').hidden", 3))
    click(p, "tabs/values/tile")
    check("a card presses", wait(p, f"{TEXT('last')}.includes('card')", 3))
    check("a card's picture is drawn over its text", wait(p, f"!!{N('tabs/values/tile_picture')}.querySelector('.ui-card-pic svg circle')", 3))
    click(p, "tabs/values/tile_picture")
    check("a card with a picture presses", wait(p, f"{TEXT('last')}.includes('picture card')", 3))
    table_to_edit(p)

    print(" graphics")
    click(p, "tabs", "[data-part=option][data-key=graphics]")
    check("the picture is drawn", wait(p, f"!!{N('tabs/picture/plan')} && !!{N('tabs/picture/plan')}.querySelector('svg rect')", 4))
    seen |= kinds(p)
    graphics(p)
    shot(p, f"{mode}_graphics")
    check("every kind of the protocol was drawn", sorted(seen) == KINDS, str(sorted(set(KINDS) ^ seen)))

    print(" the toolbar and the page")
    click(p, "root", "[data-part=action][data-key=reset]")
    check("the screen's action resets it", wait(p, f"!!{N('tabs/numbers/length')} && {N('tabs/numbers/length')}.querySelector('input').value === '2.5'", 4))
    # (a select the user has changed keeps its own selection unless it is told its value)
    FRUIT = f"{N('tabs/choices/fruit')}.querySelector('select')"
    check("a menu the user changed shows the screen's choice again", wait(p, f"{FRUIT}.value === 'apple'", 4), str(p.ev(f"{FRUIT}.value")))
    p.ev(f"(() => {{ const s = {FRUIT}; s.value = 'pear'; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()")
    wait(p, f"{FRUIT}.value === 'pear'", 3)
    p.ev(f"(() => {{ const s = {FRUIT}; s.value = 'kale'; s.dispatchEvent(new Event('change', {{bubbles: true}})); }})()")
    check("a choice the screen does not take is not shown", wait(p, f"{FRUIT}.value === 'pear'", 4), str(p.ev(f"{FRUIT}.value")))
    shell(p, q)
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


def shell(p, q):
    """What a screen asks its shell to do: the web renderer does it for any screen."""
    print(" the shell's services")
    p.ev("localStorage.removeItem('eulumdat_gallery_keep')")
    click(p, "tabs", "[data-part=option][data-key=shell]")
    check("the shell tab", wait(p, f"!!{N('tabs/files/save')}", 4))
    # what leaves the page is caught: downloads, a page to open, the clipboard; and this
    # browser shares no files (then a shared file is saved)
    p.ev("""(() => { window.__saved = []; window.__opened = []; window.__copied = [];
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () { if (this.download) { window.__saved.push(this.download); } else { click.call(this); } };
        window.open = (url) => { window.__opened.push(url); return null; };
        try { navigator.clipboard.writeText = (t) => { window.__copied.push(t); return Promise.resolve(); }; } catch (e) {}
        try { Object.defineProperty(Navigator.prototype, 'canShare', {value: undefined, configurable: true}); } catch (e) {}
    })()""")
    click(p, "tabs/files/save")
    check("a file is saved", wait(p, "JSON.stringify(window.__saved) === '[\"gallery-note.txt\"]'", 4), p.ev("JSON.stringify(window.__saved)"))
    click(p, "tabs/files/share")
    check("a file that cannot be shared here is saved", wait(p, "window.__saved.length === 2", 4), p.ev("JSON.stringify(window.__saved)"))
    click(p, "tabs/say/copy")
    check("text goes to the clipboard", wait(p, "window.__copied.length === 1 && window.__copied[0].startsWith('Hall')", 4), p.ev("JSON.stringify(window.__copied)"))
    click(p, "tabs/say/toast")
    check("a passing message is shown", wait(p, "!!document.querySelector('.ui-toasts .ui-toast') && document.querySelector('.ui-toast').innerText.startsWith('Hello from Hall')", 4))
    check("in the app's theme", p.ev("!!document.querySelector('.theme-dark .ui-toasts, .theme-light .ui-toasts')"))
    click(p, "tabs/say/url")
    check("a page is opened", wait(p, "JSON.stringify(window.__opened) === '[\"https://candelabra.eu/\"]'", 4), p.ev("JSON.stringify(window.__opened)"))
    # the system's file dialog: the renderer's own input; what is picked comes as the screen's files
    # (a real click: a browser opens its file dialog only for the user; the dialog itself is
    # taken over here)
    p.send("Page.setInterceptFileChooserDialog", {"enabled": True})
    r = json.loads(p.ev(f"(() => {{ const e = {N('tabs/files/pick')}.querySelector('[data-part=button]'); e.scrollIntoView({{block: 'center'}}); const r = e.getBoundingClientRect(); return JSON.stringify([r.left + r.width / 2, r.top + r.height / 2]); }})()"))
    for kind in ("mousePressed", "mouseReleased"):
        p.send("Input.dispatchMouseEvent", {"type": kind, "x": r[0], "y": r[1], "button": "left", "buttons": 1 if kind == "mousePressed" else 0, "clickCount": 1})
    check("a file dialog is asked for", wait(p, "!!document.querySelector('input.ui-open-file[type=file]') && document.querySelector('input.ui-open-file').multiple && document.querySelector('input.ui-open-file').accept === '.ldt,.ies'", 4))
    doc = p.send("DOM.getDocument", {"depth": -1, "pierce": True})
    inp = p.send("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": "input.ui-open-file"})
    p.send("DOM.setFileInputFiles", {"files": [os.path.join(browser.ROOT, "crates/eulumdat-wasm/templates/road_luminaire.ldt")], "nodeId": inp["nodeId"]})
    p.send("Page.setInterceptFileChooserDialog", {"enabled": False})
    check("the picked file comes to the screen", wait(p, f"{TEXT('tabs/files/opened')}.includes('road_luminaire.ldt')", 4), p.ev(TEXT("tabs/files/opened")))
    check("and the dialog's input is gone", p.ev("!document.querySelector('input.ui-open-file')"))
    # a value kept between runs
    check("nothing is kept yet", p.ev(f"{N('tabs/kept/forget')}.querySelector('[data-part=button]').disabled") is True)
    type_in(p, "tabs/kept/keep", "amber")
    check("a value is kept", wait(p, f"{TEXT('tabs/kept/stored')}.includes('amber') && localStorage.getItem('eulumdat_gallery_keep') === 'amber'", 4),
          p.ev("localStorage.getItem('eulumdat_gallery_keep')"))
    p.open(f"/app/{q}#tab=shell", settle=3)
    check("and is there when the screen opens again", wait(p, f"!!{N('tabs/kept/keep')} && {N('tabs/kept/keep')}.querySelector('input').value === 'amber' && {TEXT('tabs/kept/stored')}.includes('amber')", 20),
          p.ev(TEXT("tabs/kept/stored")))
    click(p, "tabs/kept/forget")
    check("until it is forgotten", wait(p, "localStorage.getItem('eulumdat_gallery_keep') === null", 4))
    # another screen (here: this one in another state)
    click(p, "tabs/say/go")
    check("going to another screen opens it in the state of its link", wait(p, f"location.hash === '#tab=graphics' && !!{N('tabs/picture/plan')}", 20), p.ev("location.href"))


for mode in ["in process", "wire"]:
    run(mode)
print("\nFAILED: " + ", ".join(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
