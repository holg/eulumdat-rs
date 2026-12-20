"""A deployed site as its visitors get it: nothing of the site is changed. Its own
`candelabra.config.json` and `theme.css` are read and held against this checkout's names (a key
or a token the app does not know is silently without effect there), the files they name are
there, the app starts without complaint under the site's name, wears the site's theme, leaves
out what the config leaves out, and every tool the navigation offers opens.

    CHECK_SITE=https://user:password@host/path python3 crates/eulumdat-wasm/checks/deployed.py
    python3 crates/eulumdat-wasm/checks/deployed.py            # the local build

Run it after every deploy (`run.py --deployed` runs it together with the theme sweep).
"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

STATIC = os.path.join(browser.ROOT, "crates/eulumdat-wasm/src/static")
BAR = '[data-screen="app-bar"]'
fails = []
notes = []


def check(what, ok, detail=""):
    print(("  ok   " if ok else "  FAIL ") + what + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        fails.append(what)


def note(text):
    print("  note " + text)
    notes.append(text)


def wait(p, js, secs=15):
    for _ in range(int(secs * 5)):
        p.pump(0.2)
        if p.ev(js):
            return True
    return False


def fetch(path):
    """A file of the site, or None when the site has none (or answers with its page)."""
    try:
        text = browser.site_text(path)
    except Exception:
        return None
    return None if text.lstrip().lower().startswith("<!doctype html") else text


def known_tokens():
    """The names a theme file may set: this checkout's token block and the optional data colours."""
    css = open(os.path.join(STATIC, "styles.css"), encoding="utf-8").read()
    block = css[: css.rfind("/* tokens:end */")]
    names = set(re.findall(r"^\s*(--[a-z0-9-]+)\s*:", block, re.M))
    return names | {f"--data-{n}" for n in ("red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink")}


def unknown_keys(mine, usual, path=""):
    """Keys of `mine` the usual config does not have (lists of objects are not looked into)."""
    found = []
    for key, value in mine.items():
        if key not in usual:
            found.append(path + key)
        elif isinstance(value, dict) and isinstance(usual[key], dict):
            found += unknown_keys(value, usual[key], path + key + ".")
    return found


def theme_blocks(css):
    """{selector: {name: value}} of a theme file's top-level rules that set names."""
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    blocks = {}
    for selector, body in re.findall(r"([^{}@;]+)\{([^{}]*)\}", css):
        names = dict(re.findall(r"(--[a-zA-Z0-9-]+)\s*:\s*([^;]+);?", body))
        if names:
            blocks.setdefault(" ".join(selector.split()), {}).update({k: v.strip() for k, v in names.items()})
    return blocks


# a value as the browser reads it for a colour property (None when it is no colour)
AS_COLOUR = """((value) => { const probe = document.createElement('i'); probe.style.color = 'rgba(1, 2, 3, 0.04)'; probe.style.color = value;
  (document.querySelector('.theme-light, .theme-dark') || document.body).appendChild(probe);
  const read = getComputedStyle(probe).color; probe.remove(); return read === 'rgba(1, 2, 3, 0.04)' ? null : read; })"""
SEEN = """(sel => [...document.querySelectorAll(sel)].some(e => { const r = e.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility !== 'hidden'; }))"""
PARTS = {"header": ".app > .header", "file-line": ".app > .file-info", "drop-zone": ".app > .drop-zone",
         "tabs": ".app .main-tabs", "sub-tabs": ".app .sub-tabs", "back": ".app .editor-back-bar"}


def run():
    print(f"== the site's files ({browser.SITE})")
    usual = json.load(open(os.path.join(STATIC, "candelabra.config.json"), encoding="utf-8"))
    text = fetch("/app/candelabra.config.json")
    config = dict(usual)
    if text is None:
        note("no candelabra.config.json: the usual values")
    else:
        try:
            mine = json.loads(text)
            check("candelabra.config.json is JSON", isinstance(mine, dict))
            strange = unknown_keys(mine, usual)
            check("every key of it is one the app knows", not strange, ", ".join(strange))
            config = {**usual, **mine}
            for key in ("defaults", "tools", "report", "products", "layout"):
                config[key] = {**usual.get(key, {}), **(mine.get(key) or {})}
        except ValueError as e:
            check("candelabra.config.json is JSON", False, str(e))
    name = config.get("name") or usual["name"]
    theme = fetch("/app/theme.css")
    check("theme.css is there (it may be empty)", theme is not None)
    blocks = theme_blocks(theme or "")
    set_names = {n for b in blocks.values() for n in b}
    strange = sorted(set_names - known_tokens())
    check("every name theme.css sets is a name of the theme", not strange, ", ".join(strange[:12]))
    print(f"       theme.css sets {len(set_names)} names; the site is called “{name}”")
    for look in config.get("looks") or []:
        check(f"the look “{look.get('name')}” has its file", fetch("/app/" + str(look.get("file", "")).lstrip("/")) is not None, str(look.get("file")))
    style = (config.get("report") or {}).get("style") or ""
    if style:
        check("the report style named is there", fetch("/app/" + style.lstrip("/")) is not None, style)
    logo = config.get("logo") or ""
    if logo and not re.match(r"https?:|data:|/", logo):
        try:
            browser.site_bytes("/app/" + logo)
            check("the logo is there", True)
        except Exception as e:
            check("the logo is there", False, f"{logo}: {e}")

    print("== a first visit")
    p = browser.Page("wide", None, viewport=(1500, 1200))
    p.open("/app/", settle=9)
    check("the app starts", wait(p, f"!!document.querySelector('.app') && (!!document.querySelector('{BAR}') || !document.querySelector('.app > .header'))", 60))
    errors = p.page_errors()
    check("nothing is complained of in the console", not errors, " | ".join(errors[:3]))
    hidden_parts = set((config.get("layout") or {}).get("hide") or [])
    if "header" not in hidden_parts:
        shown = p.ev("(document.querySelector('.app > .header h1') || {innerText: ''}).innerText") or ""
        check("the header carries the site's name" + (" or logo" if logo else ""), name in shown or bool(logo and p.ev("!!document.querySelector('.app > .header h1 img')")), shown)
    check("the page's title names it", name in (p.ev("document.title") or ""), str(p.ev("document.title")))
    start = (config.get("start") or "").strip()
    if start:
        check(f"a plain visit opens “{start}”", wait(p, f"!!document.querySelector('[data-screen=\"{start}\"]') || location.search.includes('screen={start}') || decodeURIComponent(location.hash).includes('{start}')", 30),
              str(p.ev("location.href")))
    # the theme worn: every colour the file sets for the appearance shown
    dark = bool(p.ev("!!document.querySelector('.theme-dark')"))
    mine = {}
    for selector, names in blocks.items():
        parts = [s.strip() for s in selector.split(",")]
        if (".theme-dark" in parts) == dark and (".theme-dark" in parts or ".theme-light" in parts):
            mine.update(names)
    wrong = []
    for token, value in mine.items():
        want = p.ev(f"{AS_COLOUR}({json.dumps(value)})")
        if want is None:
            continue
        got = p.ev(f"{AS_COLOUR}('var({token})')")
        if got != want:
            wrong.append(f"{token}: {got} for {value}")
    check(f"the {'dark' if dark else 'light'} appearance wears the file's {len(mine)} colours", not wrong, "; ".join(wrong[:4]))

    print("== what the config leaves out")
    tools = config.get("tools") or {}
    for part in sorted(hidden_parts & set(PARTS)):
        check(f"no {part}", not p.ev(f"{SEEN}({json.dumps(PARTS[part])})"))
    hidden = [t for t in tools.get("hide") or [] if t not in ("file-menu", "project-menu")]
    p.open("/app/#tab=diagrams&sample=road-luminaire", settle=9)
    wait(p, "!!document.querySelector('[data-screen=\"diagrams\"]')", 40)
    for tool in hidden:
        check(f"“{tool}” is not offered", not p.ev(f"{SEEN}('[data-tool=\"{tool}\"]')"))
    if "file-menu" in (tools.get("hide") or []) and "header" not in hidden_parts:
        check("no File menu", not p.ev(f"!!document.querySelector('{BAR} [data-node=\"file\"]')"))
    if "project-menu" in (tools.get("hide") or []) and "header" not in hidden_parts:
        check("no Project menu", not p.ev(f"!!document.querySelector('{BAR} [data-node=\"project\"]')"))
    only = tools.get("only") or []
    if only:
        offered = p.ev("JSON.stringify([...new Set([...document.querySelectorAll('[data-tool]')].filter(e => e.getBoundingClientRect().width > 0).map(e => e.dataset.tool))])")
        strange = [t for t in json.loads(offered or "[]") if t not in only]
        check("only the tools named are offered", not strange, ", ".join(strange))

    print("== every tool the navigation offers opens")
    if "tabs" in hidden_parts:
        note("the tabs are left out: the tools are reached by links")
    else:
        TABS = "[...document.querySelectorAll('.main-tabs button.tab')].filter(b => b.getBoundingClientRect().width > 0)"
        count = int(p.ev(f"{TABS}.length") or 0)
        check("there are tools", count > 0)
        broken = []
        opened = 0
        for i in range(count):
            label = (p.ev(f"({TABS}[{i}] || {{innerText: ''}}).innerText") or "").strip()
            p.ev(f"{TABS}[{i}] && {TABS}[{i}].click()")
            p.pump(1.2)
            subs = "[...document.querySelectorAll('.sub-tabs button')].filter(b => b.getBoundingClientRect().width > 0)"
            for j in range(max(1, int(p.ev(f"{subs}.length") or 0))):
                sub = (p.ev(f"({subs}[{j}] || {{innerText: ''}}).innerText") or "").strip()
                p.ev(f"{subs}[{j}] && {subs}[{j}].click()")
                p.pump(1.6)
                opened += 1
                errors = [e for e in p.page_errors() if "WebGPU" not in e and "GPUAdapter" not in e]
                still = bool(p.ev("!!document.querySelector('.app .main-content, .app [data-screen]')"))
                if errors or not still:
                    broken.append(f"{label} › {sub}: {(errors or ['the page is gone'])[0][:120]}")
        check(f"{opened} views open without complaint", not broken, " | ".join(broken[:4]))
    p.close()


if __name__ == "__main__":
    browser.ensure_site()
    run()
    print("\n" + (f"ok: {browser.SITE} is as its files say" if not fails else f"FAILED: {fails}"))
    sys.exit(1 if fails else 0)
