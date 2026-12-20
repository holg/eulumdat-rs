"""What the Interior designer hands on is made by shared code (`eulumdat_app::interior_design`):
the design's report (compiled by the browser's Typst), the emergency lighting's own report,
the IFC model (read back here), and the Light scene's plan. The landing page's office with
its emergency lighting and sensors.

    python3 crates/eulumdat-wasm/checks/interior_exports.py
"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

fails = []

LINK = ("/app/#interior?preset=0&sample=demo-led-3000k&sensor=demo0&shape=0,0;1,0;1,0.5;0.5,0.5;0.5,1;0,1"
        "&em=1&eml=route&emstd=en1838&emr=19.5,3.75;5,3.75;5,14.5~2&emp=fe:15,7.4,270_fa:0.1,10,0_ex:20,3.75,180_ex:5,15,270")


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
    p.ev("""(() => { window.__saved = []; URL.revokeObjectURL = () => {};
        const click = HTMLAnchorElement.prototype.click;
        HTMLAnchorElement.prototype.click = function () {
            if (!this.download) return click.call(this);
            const name = this.download;
            fetch(this.href).then(r => r.blob()).then(b => b.size < 900000 && !name.endsWith('.pdf') ? b.text().then(text => window.__saved.push({name, text, size: b.size}))
                : b.slice(0, 5).text().then(head => window.__saved.push({name, text: head, size: b.size})));
        }; })()""")


def saved(p, name):
    return json.loads(p.ev(f"JSON.stringify((window.__saved || []).find(s => s.name === {json.dumps(name)}) || null)"))


def press(p, text):
    return p.ev(f"""(() => {{ const b = [...document.querySelectorAll('.interior-export button')].find(b => b.innerText.includes({json.dumps(text)}));
        if (!b) return false; b.click(); return true; }})()""")


def run():
    print("== what the Interior designer hands on")
    p = browser.Page("wide", "en", viewport=(1500, 1400))
    p.open(LINK, settle=10)
    check("the office with its emergency lighting and sensors",
          wait(p, "(document.querySelector('.emergency-results .emergency-checks') || {dataset: {}}).dataset.luminaires === '11' && !!document.querySelector('.sensor-plan-coverage')", 60))
    catch_downloads(p)

    # the design's report
    check("the report is offered", press(p, "Export PDF"))
    check("the report is compiled and saved", wait(p, "(window.__saved || []).some(s => s.name === 'zonal_design_report.pdf' || s.name === 'zonal_design_report.typ')", 120))
    report = saved(p, "zonal_design_report.pdf")
    check("it is a PDF of several pages' weight", report is not None and report["text"].startswith("%PDF") and report["size"] > 150_000, str(report and (report["text"], report["size"])))

    # the emergency lighting alone
    check("the emergency report is offered for its standard", press(p, "EN 1838:2013"))
    check("it is compiled and saved under the standard's name", wait(p, "(window.__saved || []).some(s => s.name.startsWith('emergency_lighting_en1838.'))", 120))
    alone = saved(p, "emergency_lighting_en1838.pdf")
    check("a PDF", alone is not None and alone["text"].startswith("%PDF") and alone["size"] > 40_000, str(alone and (alone["text"], alone["size"])))

    # the IFC model, read back
    if press(p, "IFC model"):
        check("the model is saved under the room's name", wait(p, "(window.__saved || []).some(s => s.name === 'open_office.ifc')", 30), p.ev("JSON.stringify((window.__saved || []).map(s => s.name))"))
        ifc = saved(p, "open_office.ifc") or {"text": ""}
        text = ifc["text"]
        fixtures = len(re.findall(r"=\s*IFCLIGHTFIXTURE\(", text))
        check("an IFC4 file with the room", text.startswith("ISO-10303-21") and "IFC4" in text[:600] and len(re.findall(r"=\s*IFCSPACE\(", text)) == 1, text[:120])
        check("60 luminaires and 11 emergency luminaires", fixtures == 71, str(fixtures))
        contents = len(re.findall(r"'LDT_0_Content'", text))
        check("the LDT once per luminaire type, not per luminaire", contents == 2, f"{contents} LDT contents, {ifc.get('size')} bytes")
        check("both exits are doors", len(re.findall(r"=\s*IFCDOOR\(", text)) == 2, str(len(re.findall(r"=\s*IFCDOOR\(", text))))
    else:
        print("  (this build has no IFC export: the button is not offered)")

    # the Light scene's plan
    opened = p.ev("(() => { const b = document.querySelector('.interior-open-scene [data-part=button]'); if (!b) return false; b.click(); return true; })()")
    check("the plan opens in the Light scene", opened and wait(p, "!!document.querySelector('.rt-scene')", 30))
    check("as the office's plan, with its emergency section and its sensors",
          wait(p, "!!document.querySelector('[data-screen=\"light-scene-panel\"] [data-node=\"emergency\"]')", 30)
          and wait(p, "document.querySelector('[data-screen=\"light-scene-panel\"]').innerText.includes('Open Office')", 10),
          p.ev("document.querySelector('[data-screen=\"light-scene-panel\"]').innerText.slice(0, 200)"))
    errors = p.page_errors()
    check("no errors", not errors, str(errors[:3]))
    p.close()


if __name__ == "__main__":
    run()
    print()
    if fails:
        print(f"FAILED: {len(fails)}")
        for f in fails:
            print("  -", f)
        sys.exit(1)
    print("ok: the Interior designer's exports from shared code")
