"""Run the browser checks of shared screens against a built site and summarise.

    python3 crates/eulumdat-wasm/checks/run.py [name part …] [--site http://localhost:8042]

Each check runs in a process of its own; its output goes to tmp/checks/<name>.log.
A check passes when it exits with 0 and prints no line starting with FAIL and no
traceback. Build the web app first (scripts/dev-web.sh after a full
scripts/build-wasm-split.sh); run on a machine that is not busy compiling (page
loads then miss their waits).
"""
import os, re, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import browser  # noqa: E402

args = sys.argv[1:]
env = dict(os.environ)
if "--site" in args:
    i = args.index("--site")
    env["CHECK_SITE"] = args[i + 1]
    del args[i:i + 2]
checks = sorted(f[:-3] for f in os.listdir(HERE) if f.endswith(".py") and f not in ("browser.py", "run.py"))
if args:
    checks = [c for c in checks if any(a in c for a in args)]
rows = []
for name in checks:
    t = time.time()
    try:
        r = subprocess.run([sys.executable, os.path.join(HERE, name + ".py")], capture_output=True, text=True,
                           timeout=1200, cwd=browser.ROOT, env=env)
        text, code = r.stdout + r.stderr, r.returncode
    except subprocess.TimeoutExpired as e:
        text = "".join(x.decode("utf-8", "replace") if isinstance(x, bytes) else (x or "") for x in (e.stdout, e.stderr)) + "\nTIMEOUT"
        code = 124
    open(browser.out(name + ".log"), "w").write(text)
    lines = text.splitlines()
    bad = [l for l in lines if re.match(r"\s*FAIL\b", l)]
    ok = sum(1 for l in lines if re.match(r"\s*ok\b", l))
    trace = "Traceback" in text or "TIMEOUT" in text
    passed = code == 0 and not bad and not trace
    rows.append(passed)
    print(("pass " if passed else "FAIL ") + f"{name:16} ok {ok:3}  failed {len(bad):2}  {time.time() - t:4.0f} s"
          + ("  (traceback / timeout)" if trace else ""), flush=True)
    for l in bad[:4]:
        print("      " + l.strip()[:200], flush=True)
print(f"{sum(rows)} of {len(rows)} checks pass on {env.get('CHECK_SITE', browser.SITE)}")
sys.exit(0 if all(rows) else 1)
