"""A headless Chrome for the browser checks of shared screens.

Standard library only (a small WebSocket client for the DevTools protocol).
The browser runs on a port and a profile of its own, with WebGPU; the site is
the local build (`crates/eulumdat-wasm/dist`, served here when nothing serves
it yet).

    import browser
    p = browser.Page()                 # a fresh tab, its storage cleared, the app in English
    p.open("/app/?screen=gallery")
    p.ev("document.title")             # evaluate JavaScript
    p.send("Input.dispatchMouseEvent", {...})
    p.page_errors()                    # exceptions and console errors since the last call
    p.close()

A check that needs files of its own beside the app (a theme, a config) puts them
with `put_file`: into the local build, or, for a site elsewhere, only before the
checks' own browser (the site itself is never changed).

Environment: CHECK_SITE (default http://localhost:8042; `https://user:password@host/path`
for a site behind a login: the login is given to that site only), CHECK_PORT (9391),
CHROME (the browser's program).
"""
import base64, json, os, re, socket, struct, subprocess, sys, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "../../.."))
PORT = int(os.environ.get("CHECK_PORT", os.environ.get("SERIES_PORT", "9391")))
SITE = os.environ.get("CHECK_SITE", "http://localhost:8042")
# a user and password in CHECK_SITE (`http://user:password@host/…`: a site
# behind HTTP Basic) are sent as a header, never kept in the address
AUTH = None
LOGIN = None
if "@" in SITE.split("//", 1)[-1].split("/", 1)[0]:
    import urllib.parse as _up
    _p = _up.urlsplit(SITE)
    AUTH = "Basic " + base64.b64encode(f"{_p.username}:{_p.password or ''}".encode()).decode()
    LOGIN = (_up.unquote(_p.username or ""), _up.unquote(_p.password or ""))
    SITE = _up.urlunsplit((_p.scheme, _p.hostname + (f":{_p.port}" if _p.port else ""), _p.path, "", ""))
# (a browser writes a host in small letters: so do we, or nothing of the site is recognised)
_scheme, _rest = SITE.split("//", 1)
_host, _, _path = _rest.partition("/")
SITE = f"{_scheme}//{_host.lower()}" + (f"/{_path}" if _path else "")
SITE = SITE.rstrip("/")
ORIGIN = "/".join(SITE.split("/", 3)[:3])
# the local build, whose files a check may write; a site elsewhere is only read
LOCAL = ORIGIN.split("//", 1)[-1].split(":")[0] in ("localhost", "127.0.0.1")
DIST = os.path.join(ROOT, "crates/eulumdat-wasm/dist")
# files put before the checks' browser for a site elsewhere: {path below the site: text}
OVERRIDES = {}
MIME = {".css": "text/css", ".json": "application/json", ".html": "text/html", ".typ": "text/plain", ".svg": "image/svg+xml"}
CHROME = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
# name -> (CSS width, CSS height, device scale factor)
FORMATS = {"wide": (1536, 864, 1.25), "tall": (540, 960, 2.0)}
# scratch output of the checks (pictures, files they make): not in git
OUT = os.path.join(ROOT, "tmp", "checks")


def out(name):
    """A path in the checks' scratch folder."""
    os.makedirs(OUT, exist_ok=True)
    return os.path.join(OUT, name)


def fixture(name):
    return os.path.join(HERE, "fixtures", name)


def site_text(path):
    """A file of the site as text (with the site's user and password)."""
    req = urllib.request.Request(SITE + path)
    if AUTH:
        req.add_header("Authorization", AUTH)
    with urllib.request.urlopen(req, timeout=10) as r:
        return r.read().decode("utf-8")


def site_bytes(path):
    """A file of the site as bytes (with the site's user and password)."""
    req = urllib.request.Request(SITE + path)
    if AUTH:
        req.add_header("Authorization", AUTH)
    with urllib.request.urlopen(req, timeout=10) as r:
        return r.read()


def read_file(name):
    """A file beside the site's pages (`app/theme.css`) as the site has it now, or None."""
    if LOCAL:
        path = os.path.join(DIST, name)
        return open(path, encoding="utf-8").read() if os.path.exists(path) else None
    try:
        text = site_text("/" + name)
    except Exception:
        return None
    return None if text.lstrip().lower().startswith("<!doctype html") and not name.endswith(".html") else text


def put_file(name, text):
    """Put a file beside the site's pages (`app/theme.css`); `None` takes it away. The local
    build's file is written (and its compressed copies removed); for a site elsewhere the
    file is only what the checks' own browser gets, from the next request on."""
    if not LOCAL:
        if text is None:
            OVERRIDES.pop(name, None)
        else:
            OVERRIDES[name] = text
        return
    path = os.path.join(DIST, name)
    if text is None:
        if os.path.exists(path):
            os.remove(path)
    else:
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
    for ending in (".br", ".gz"):
        if os.path.exists(path + ending):
            os.remove(path + ending)


def _get(path, method="GET"):
    req = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", method=method)
    return json.load(urllib.request.urlopen(req, timeout=5))


def ensure_site():
    try:
        site_text("/app/")
    except Exception:
        if "localhost:8042" not in SITE:
            sys.exit(f"{SITE} does not answer")
        subprocess.Popen([sys.executable, "-m", "http.server", "8042", "-d", os.path.join(ROOT, "crates/eulumdat-wasm/dist")],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        for _ in range(40):
            try:
                urllib.request.urlopen(SITE + "/app/", timeout=1)
                return
            except Exception:
                time.sleep(0.1)


def ensure_chrome():
    try:
        _get("/json/version")
        return
    except Exception:
        pass
    profile = os.path.join(ROOT, "tmp", "review", f"chrome-profile-{PORT}")
    os.makedirs(profile, exist_ok=True)
    subprocess.Popen([CHROME, "--headless=new", f"--remote-debugging-port={PORT}", f"--user-data-dir={profile}",
                      "--enable-unsafe-webgpu", "--use-angle=metal", "--enable-gpu", "--window-size=1920,1080",
                      "--hide-scrollbars", "--no-first-run", "--remote-allow-origins=*"],
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    for _ in range(120):
        try:
            _get("/json/version")
            return
        except Exception:
            time.sleep(0.25)
    sys.exit("headless Chrome did not start")


class Page:
    """A tab of the checks' browser."""

    def __init__(self, fmt="wide", lang="en", viewport=None):
        ensure_site()
        ensure_chrome()
        self.target = _get("/json/new?about:blank", "PUT")["id"]
        tab = next(t for t in _get("/json") if t["id"] == self.target)
        host, path = re.match(r"ws://([^/]+)(/.*)", tab["webSocketDebuggerUrl"]).groups()
        h, port = host.split(":")
        self.sock = socket.create_connection((h, int(port)), timeout=10)
        key = base64.b64encode(os.urandom(16)).decode()
        self.sock.sendall((f"GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                           f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
        self.buf = b""
        while b"\r\n\r\n" not in self.buf:
            self.buf += self.sock.recv(4096)
        head, self.buf = self.buf.split(b"\r\n\r\n", 1)
        if b" 101 " not in head.split(b"\r\n")[0]:
            sys.exit("the browser refused the connection: " + head.decode(errors="replace")[:200])
        self.id = 0
        self.parts = []
        self.events = []          # (method, params) of the kinds in self.watch, not yet consumed
        self.watch = {"Runtime.exceptionThrown", "Runtime.consoleAPICalled", "Page.fileChooserOpened"}
        self.send("Page.enable")
        self.send("Runtime.enable")
        # a page that is not in front gets no animation frames: keep it drawing
        self.send("Emulation.setFocusEmulationEnabled", {"enabled": True})
        w, h, scale = FORMATS[fmt]
        if viewport:
            w, h = viewport
        self.send("Emulation.setDeviceMetricsOverride", {"width": w, "height": h, "deviceScaleFactor": scale, "mobile": False})
        # every run starts clean: the app keeps projects, scenes and settings in its storage
        try:
            self.send("Storage.clearDataForOrigin", {"origin": ORIGIN, "storageTypes": "all"})
        except Exception:
            pass
        self.send("Network.enable")
        self.send("Network.setCacheDisabled", {"cacheDisabled": True})
        # a site elsewhere: its login is answered for its own requests only (never sent to
        # the map tiles and other sites a page asks), and files a check put are served here
        if not LOCAL:
            self.send("Fetch.enable", {"patterns": [{"urlPattern": ORIGIN + "/*"}], "handleAuthRequests": bool(LOGIN)})
        # the app's language, once per tab (a check may change it afterwards);
        # `lang=None` leaves it to the app (a first visit)
        if lang is not None:
            self.send("Page.addScriptToEvaluateOnNewDocument", {"source":
                      "try { if (!sessionStorage.getItem('__check_lang')) { localStorage.setItem('eulumdat_language', %s); "
                      "sessionStorage.setItem('__check_lang', '1'); } } catch (e) {}" % json.dumps(lang)})

    # --- WebSocket ---------------------------------------------------------
    def _write(self, text):
        data = text.encode()
        mask = os.urandom(4)
        n = len(data)
        head = b"\x81" + (bytes([0x80 | n]) if n < 126 else
                          bytes([0x80 | 126]) + struct.pack(">H", n) if n < 65536 else
                          bytes([0x80 | 127]) + struct.pack(">Q", n))
        self.sock.sendall(head + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))

    def _frame(self):
        b = self.buf
        if len(b) < 2:
            return None
        n, off = b[1] & 0x7F, 2
        if n == 126:
            if len(b) < 4:
                return None
            n, off = struct.unpack(">H", b[2:4])[0], 4
        elif n == 127:
            if len(b) < 10:
                return None
            n, off = struct.unpack(">Q", b[2:10])[0], 10
        if len(b) < off + n:
            return None
        self.buf = b[off + n:]
        return b[0], b[off:off + n]

    def _read(self, deadline):
        """One whole message as a dict, or None at the deadline."""
        while True:
            f = self._frame()
            if f is None:
                left = deadline - time.time()
                if left <= 0:
                    return None
                self.sock.settimeout(left)
                try:
                    chunk = self.sock.recv(1 << 18)
                except (socket.timeout, TimeoutError):
                    return None
                if not chunk:
                    sys.exit("the browser closed the connection")
                self.buf += chunk
                continue
            b0, data = f
            op = b0 & 0x0F
            if op == 9:       # ping
                continue
            if op == 8:
                sys.exit("the browser closed the connection")
            self.parts.append(data)
            if b0 & 0x80:
                msg, self.parts = json.loads(b"".join(self.parts)), []
                return msg

    def _tell(self, method, params):
        """A command whose answer nobody waits for."""
        self.id += 1
        self._write(json.dumps({"id": self.id, "method": method, "params": params}))

    def _take(self, msg):
        method = msg.get("method")
        if method == "Fetch.authRequired":
            q = msg["params"]
            ours = q.get("authChallenge", {}).get("origin", "") == ORIGIN and LOGIN
            self._tell("Fetch.continueWithAuth", {"requestId": q["requestId"], "authChallengeResponse":
                       {"response": "ProvideCredentials", "username": LOGIN[0], "password": LOGIN[1]} if ours else {"response": "Default"}})
            return
        if method == "Fetch.requestPaused":
            q = msg["params"]
            path = q.get("request", {}).get("url", "").split("?")[0].split("#")[0]
            name = path[len(SITE) + 1:] if path.startswith(SITE + "/") else None
            if name == "":
                name = "index.html"
            if name in OVERRIDES and q.get("request", {}).get("method") == "GET":
                kind = MIME.get(os.path.splitext(name)[1], "text/plain")
                self._tell("Fetch.fulfillRequest", {"requestId": q["requestId"], "responseCode": 200,
                           "responseHeaders": [{"name": "Content-Type", "value": kind + "; charset=utf-8"}, {"name": "Cache-Control", "value": "no-store"}],
                           "body": base64.b64encode(OVERRIDES[name].encode("utf-8")).decode()})
            else:
                self._tell("Fetch.continueRequest", {"requestId": q["requestId"]})
            return
        if msg.get("method") in self.watch:
            self.events.append((msg["method"], msg.get("params", {})))

    # --- protocol ----------------------------------------------------------
    def send(self, method, params=None, timeout=30):
        """A DevTools command; its result."""
        self.id += 1
        me = self.id
        self._write(json.dumps({"id": me, "method": method, "params": params or {}}))
        deadline = time.time() + timeout
        while True:
            msg = self._read(deadline)
            if msg is None:
                raise RuntimeError(f"{method}: no answer after {timeout} s")
            if msg.get("id") == me:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error'].get('message')}")
                return msg.get("result", {})
            self._take(msg)

    def pump(self, seconds):
        """Let the page run for `seconds`, keeping its events."""
        deadline = time.time() + seconds
        while True:
            msg = self._read(deadline)
            if msg is None:
                return
            self._take(msg)

    def ev(self, expr):
        """Evaluate JavaScript in the page; its value."""
        r = self.send("Runtime.evaluate", {"expression": expr, "awaitPromise": True, "returnByValue": True})
        return r.get("result", {}).get("value")

    # --- page ----------------------------------------------------------------
    def open(self, url, settle=7.0):
        """Navigate (through about:blank, so that a changed fragment loads the app anew) and
        let the page settle."""
        self.send("Page.navigate", {"url": "about:blank"})
        time.sleep(0.2)
        self.send("Page.navigate", {"url": url if re.match(r"https?:|data:", url) else SITE + url})
        self.pump(settle)

    def page_errors(self):
        """Exceptions and console errors since the last call."""
        found = []
        for m, p in self.events:
            if m == "Runtime.exceptionThrown":
                found.append("EXC " + json.dumps(p.get("exceptionDetails", {}))[:200])
            elif m == "Runtime.consoleAPICalled" and p.get("type") == "error":
                found.append("ERR " + " ".join(str(a.get("value", a.get("description", ""))) for a in p.get("args", []))[:200])
        self.events = [e for e in self.events if e[0] not in ("Runtime.exceptionThrown", "Runtime.consoleAPICalled")]
        return found

    def shot(self, name):
        """A picture of the page in the checks' scratch folder; its path."""
        data = self.send("Page.captureScreenshot", {"format": "png"})["data"]
        path = out(name)
        open(path, "wb").write(base64.b64decode(data))
        return path

    def close(self):
        try:
            _get(f"/json/close/{self.target}")
        except Exception:
            pass
