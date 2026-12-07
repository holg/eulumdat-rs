//! "Compare sources" driven like a renderer drives it: the sources a
//! comparison starts with, adding and removing, filters, a spectrum typed
//! in, files, the table's order, what is taken away (CSV, report, link).

use crate::app::CandelabraExt;
use eulumdat_spectrum::weighting_compare::MAX_SOURCES;

use super::compare::{Notice, COPY_LINK, KEEP_SPECTRUM};
use super::*;
use crate::app::AppCtx;
use crate::screens::luminaire::sample;
use crate::ui::node::{ChoiceProps, DialogProps, Kind as NodeKind, TableProps};
use crate::ui::{EventKind, Session, UiEvent, Value};
use crate::weighting_compare::{FilterSlot, Kind, LibraryOrigin, LibrarySource};

fn app_with(id: &str) -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample(id).unwrap());
    app
}

fn open_in(app: &AppCtx, link: &[(&str, &str)]) -> Session<Weighting> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut env = Env::new("en").in_app(app);
    env.today = "2026-12-03".into();
    Session::open(env, &link)
}

/// The comparison on the demo LED (a measured spectrum).
fn compare() -> (AppCtx, Session<Weighting>) {
    let app = app_with("demo-led-3000k");
    let s = open_in(&app, &[("wcmp", "1")]);
    (app, s)
}

fn press(s: &mut Session<Weighting>, node: &str) {
    s.dispatch(UiEvent::press(node));
}

fn item(s: &mut Session<Weighting>, node: &str, item: &str) {
    s.dispatch(UiEvent::new(node, EventKind::Press { item: item.into() }));
}

fn change(s: &mut Session<Weighting>, node: &str, text: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(text.into())));
}

fn number(s: &mut Session<Weighting>, node: &str, value: f64) {
    s.dispatch(UiEvent::change(node, Value::Num(value)));
}

fn file(s: &mut Session<Weighting>, node: &str, name: &str, bytes: &[u8]) {
    s.dispatch(UiEvent::new(
        node,
        EventKind::File {
            token: format!("t-{name}"),
            name: name.into(),
            size: bytes.len() as u64,
        },
    ));
    let asked = s.take_effects();
    assert!(
        asked.contains(&Effect::ReadFile {
            token: format!("t-{name}")
        }),
        "{asked:?}"
    );
    s.give(&format!("file:t-{name}"), bytes.to_vec());
}

fn has(s: &Session<Weighting>, id: &str) -> bool {
    s.table().get(id).is_some()
}

fn fact(s: &Session<Weighting>, id: &str, key: &str) -> String {
    s.table()
        .get(id)
        .unwrap_or_else(|| panic!("{id}"))
        .facts
        .get(key)
        .cloned()
        .unwrap_or_default()
}

fn ratio(s: &Session<Weighting>, row: &str) -> f64 {
    fact(s, &format!("cmp/sources/{row}"), "ratio")
        .parse()
        .unwrap_or(f64::NAN)
}

fn table(s: &Session<Weighting>) -> TableProps {
    match &s.table().get("cmp/numbers").expect("the table").kind {
        NodeKind::Table(t) => t.clone(),
        _ => panic!("a table"),
    }
}

fn options(s: &Session<Weighting>, id: &str) -> Vec<String> {
    let node = s.table().get(id).unwrap_or_else(|| panic!("{id}"));
    match &node.kind {
        NodeKind::Choice(ChoiceProps { options, .. }) => {
            options.iter().map(|o| o.key.clone()).collect()
        }
        NodeKind::Button(b) => b.menu.iter().map(|o| o.key.clone()).collect(),
        _ => panic!("{id}: options"),
    }
}

fn label(s: &Session<Weighting>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        NodeKind::Label(l) => l.text.clone(),
        _ => panic!("{id}: a label"),
    }
}

fn dialog(s: &Session<Weighting>, id: &str) -> DialogProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        NodeKind::Dialog(d) => d.clone(),
        _ => panic!("{id}: a dialog"),
    }
}

fn link_of(s: &Session<Weighting>, key: &str) -> String {
    s.link()
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .unwrap_or_default()
}

const LED: &str = include_str!("../../../demo/demo_led_3000k.spd");

#[test]
fn it_starts_with_illuminant_a_and_the_luminaire() {
    let (_app, mut s) = compare();
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // the switch, and the comparison in place of the one source
    assert!(has(&s, "mode") && has(&s, "cmp/curve") && !has(&s, "curve"));
    assert!((ratio(&s, "s0") - 1.0).abs() < 1e-3);
    assert!((ratio(&s, "s1") - 0.68).abs() < 0.01, "{}", ratio(&s, "s1"));
    assert_eq!(
        label(&s, "cmp/sources/s1/name"),
        "Luminaire: Demo LED downlight 3000 K, Ra 80 (synthetic spectrum)"
    );
    assert_eq!(
        fact(&s, "cmp/sources/s1", "baseline-ratio"),
        fact(&s, "cmp/sources/s1", "ratio")
    );
    let t = table(&s);
    assert_eq!(t.columns.len(), 10);
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.rows[0].cells[1], "1.00");
    assert_eq!(t.rows[0].tone, Tone::Accent);
    assert_eq!(t.rows[1].tone, Tone::Normal);
    // the two charts and what is taken away
    for id in [
        "cmp/spectra/chart",
        "cmp/weighted/chart",
        "cmp/spectra/svg",
        "cmp/weighted/png",
        "cmp/csv",
        "cmp/report",
        "cmp/share",
    ] {
        assert!(has(&s, id), "{id}");
    }
    assert!(!has(&s, "cmp/kelvin"));
    assert_eq!(
        s.link(),
        [
            ("wcmp", "1"),
            ("wcurve", "ppix"),
            ("wsrc", "a,lum"),
            ("wbase", "0"),
            ("wbb", "2700")
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .to_vec()
    );
    // one source again: its own view and its own link
    change(&mut s, "mode", "one");
    assert!(has(&s, "curve") && has(&s, "dose") && !has(&s, "cmp/curve"));
    assert_eq!(
        s.link(),
        vec![("weighting".to_string(), "ppix".to_string())]
    );
}

/// Without a measured spectrum: the incandescent lamp behind a yellow
/// filter (2700 K + ideal long-pass 500 nm: 0.4114 × A for ppix).
#[test]
fn without_a_measured_spectrum() {
    let app = app_with("fluorescent-luminaire");
    let mut s = open_in(&app, &[("wcmp", "1")]);
    assert_eq!(link_of(&s, "wsrc"), "a,bb~ideal:lp500");
    assert!(
        (ratio(&s, "s1") - 0.4114).abs() < 5e-4,
        "{}",
        ratio(&s, "s1")
    );
    assert!(has(&s, "cmp/sources/s1/filter_note") && has(&s, "cmp/sources/s1/unfilter"));
    // the luminaire is not offered, the blackbody's temperature is
    assert!(!options(&s, "cmp/add").contains(&"lum".to_string()));
    assert!(has(&s, "cmp/kelvin"));
    number(&mut s, "cmp/kelvin", 2400.0);
    assert_eq!(link_of(&s, "wbb"), "2400");
    assert!(label(&s, "cmp/sources/s1/name").contains("2400 K"));
    assert!(ratio(&s, "s1") < 0.41);
    // a luminaire with a measured spectrum comes: what the user set stays
    app.set_luminaire(sample("demo-led-3000k").unwrap());
    s.poll();
    assert_eq!(link_of(&s, "wsrc"), "a,bb~ideal:lp500");
    assert!(options(&s, "cmp/add").contains(&"lum".to_string()));
    // untouched, the start follows the luminaire
    let mut fresh = open_in(&app_with("fluorescent-luminaire"), &[("wcmp", "1")]);
    assert_eq!(link_of(&fresh, "wsrc"), "a,bb~ideal:lp500");
    fresh
        .env()
        .app
        .set_luminaire(sample("demo-led-3000k").unwrap());
    fresh.poll();
    assert_eq!(link_of(&fresh, "wsrc"), "a,lum");
}

#[test]
fn a_link_brings_its_comparison() {
    let app = app_with("demo-led-3000k");
    let mut s = open_in(
        &app,
        &[
            ("wcmp", "1"),
            ("wcurve", "melanopic"),
            (
                "wsrc",
                "a,a~ideal:lp500,tpl:demo-led-3000k,file:my%20lamp.spd~gel%20105.txt,tpl:gone",
            ),
            ("wbase", "1"),
            ("wbb", "2400"),
        ],
    );
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert_eq!(s.model().cmp.slots.len(), 5);
    assert_eq!(s.model().cmp.baseline, Some(1));
    assert_eq!(s.model().cmp.curve, Choice::Builtin("melanopic".into()));
    // the app's own sample is found; a file and its filter wait
    assert!(ratio(&s, "s2") > 0.0);
    assert_eq!(label(&s, "cmp/sources/s2/origin"), "template");
    assert!(ratio(&s, "s3").is_nan());
    assert_eq!(
        label(&s, "cmp/sources/s3/missing"),
        "Load file my lamp.spd · Load filter gel 105.txt"
    );
    assert!(has(&s, "cmp/sources/s3/load") && has(&s, "cmp/sources/s3/filter"));
    assert_eq!(
        label(&s, "cmp/sources/s4/missing"),
        "gone is not available here"
    );
    // the link is the same again
    assert_eq!(
        link_of(&s, "wsrc"),
        "a,a~ideal:lp500,tpl:demo-led-3000k,file:my%20lamp.spd~gel%20105.txt,tpl:gone"
    );
    assert_eq!(link_of(&s, "wcurve"), "melanopic");
    assert_eq!(link_of(&s, "wbase"), "1");
    // the row's file is loaded: it has a spectrum, the filter still waits
    file(
        &mut s,
        "cmp/sources/s3/load",
        "other name.spd",
        LED.as_bytes(),
    );
    assert!(!has(&s, "cmp/sources/s3/load"));
    assert_eq!(
        label(&s, "cmp/sources/s3/missing"),
        "Load filter gel 105.txt"
    );
    // its filter: the dialog opens on a measured one, named as the link said
    press(&mut s, "cmp/sources/s3/filter");
    assert_eq!(s.model().cmp.filter.kind, "measured");
    assert_eq!(s.model().cmp.filter.name, "gel 105.txt");
    assert!(!dialog(&s, "cmp/filter").actions[0].enabled);
    file(
        &mut s,
        "cmp/filter/file",
        "gel 105.txt",
        b"380 0\n480 2\n520 50\n560 88\n780 90\n",
    );
    assert!(has(&s, "cmp/filter/read") && dialog(&s, "cmp/filter").actions[0].enabled);
    item(&mut s, "cmp/filter", "apply");
    assert!(!has(&s, "cmp/filter") && !has(&s, "cmp/sources/s3/missing"));
    assert!(ratio(&s, "s3") > 0.0 && ratio(&s, "s3") < ratio(&s, "s2"));
    assert!(label(&s, "cmp/sources/s3/filter_note").contains("percent"));
    // older links: the blackbody behind an ideal long-pass
    let old = open_in(
        &app,
        &[
            ("wcmp", "1"),
            ("wsrc", "a,bblp"),
            ("wcut", "530"),
            ("wcurve", "builtin:ppix"),
        ],
    );
    assert_eq!(link_of(&old, "wsrc"), "a,bb~ideal:lp530");
    assert!(!old.link().iter().any(|(k, _)| k == "wcut"));
}

#[test]
fn sources_come_and_go() {
    let (_app, mut s) = compare();
    let menu = options(&s, "cmp/add");
    // the references, the luminaire, then the Demo's spectra (more of them
    // with every template)
    assert!(
        menu.starts_with(&[
            "a".to_string(),
            "bb".into(),
            "lum".into(),
            "tpl:demo-led-3000k".into(),
            "tpl:demo-led-2700k-nir".into(),
            "tpl:tm-33-23-horticultural-led".into(),
        ]),
        "{menu:?}"
    );
    // (the BIM documents carry no spectrum)
    assert!(!menu.contains(&"tpl:tm-32-24-office-downlight-bim".to_string()));
    if cfg!(feature = "templates") {
        assert!(
            menu.contains(&"tpl:atla-grow-light-rb".to_string()),
            "{menu:?}"
        );
    }
    item(&mut s, "cmp/add", "bb");
    item(&mut s, "cmp/add", "tpl:demo-led-3000k");
    item(&mut s, "cmp/add", "nothing");
    assert_eq!(link_of(&s, "wsrc"), "a,lum,bb,tpl:demo-led-3000k");
    assert!(has(&s, "cmp/kelvin"));
    // colours: each its own, kept when another goes
    let colours = |s: &Session<Weighting>| -> Vec<usize> {
        s.model().cmp.slots.iter().map(|x| x.colour).collect()
    };
    assert_eq!(colours(&s), [0, 1, 2, 3]);
    press(&mut s, "cmp/sources/s1/remove");
    assert_eq!(colours(&s), [0, 2, 3]);
    item(&mut s, "cmp/add", "a");
    assert_eq!(colours(&s), [0, 2, 3, 1]);
    // the baseline goes with its row: the first one takes over
    change(&mut s, "cmp/baseline", "s2");
    assert_eq!(link_of(&s, "wbase"), "1");
    assert_eq!(table(&s).rows[1].tone, Tone::Accent);
    press(&mut s, "cmp/sources/s2/remove");
    assert_eq!(s.model().cmp.baseline, Some(0));
    assert!(!has(&s, "cmp/kelvin"));
    // hidden: out of the charts, still in the table
    s.dispatch(UiEvent::change(
        "cmp/sources/s3/show",
        Value::List(Vec::new()),
    ));
    assert_eq!(fact(&s, "cmp/sources/s3", "shown"), "false");
    assert_eq!(table(&s).rows.len(), 3);
    // six at most
    for _ in 0..6 {
        item(&mut s, "cmp/add", "a");
    }
    assert_eq!(s.model().cmp.slots.len(), MAX_SOURCES);
    assert!(has(&s, "cmp/max") && !s.table().get("cmp/add").unwrap().enabled);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn filters_ideal_and_measured() {
    let (_app, mut s) = compare();
    press(&mut s, "cmp/sources/s0/filter");
    assert!(has(&s, "cmp/filter/kind") && has(&s, "cmp/filter/ideal_note"));
    assert_eq!(
        options(&s, "cmp/filter/kind"),
        ["yellow", "orange", "red", "lp", "sp", "bp", "measured"]
    );
    // a template
    change(&mut s, "cmp/filter/kind", "orange");
    item(&mut s, "cmp/filter", "apply");
    assert!(!has(&s, "cmp/filter"));
    assert_eq!(link_of(&s, "wsrc"), "a~ideal:lp550,lum");
    assert!(label(&s, "cmp/sources/s0/name").contains("Orange filter"));
    assert!(ratio(&s, "s0") < 0.4);
    // off again, then own edges
    press(&mut s, "cmp/sources/s0/unfilter");
    assert_eq!(link_of(&s, "wsrc"), "a,lum");
    press(&mut s, "cmp/sources/s0/filter");
    change(&mut s, "cmp/filter/kind", "bp");
    number(&mut s, "cmp/filter/from", 600.0);
    number(&mut s, "cmp/filter/to", 450.0);
    item(&mut s, "cmp/filter", "apply");
    assert_eq!(link_of(&s, "wsrc"), "a~ideal:bp450-600,lum");
    // a measured one, typed: bad lines are named, apply waits
    press(&mut s, "cmp/sources/s1/filter");
    change(&mut s, "cmp/filter/kind", "measured");
    change(&mut s, "cmp/filter/text", "400 0\n500 abc\n600 0.9\n");
    assert!(!dialog(&s, "cmp/filter").actions[0].enabled);
    change(&mut s, "cmp/filter/text", "400 0\n500 250\n600 90\n");
    assert!(has(&s, "cmp/filter/errors") && !dialog(&s, "cmp/filter").actions[0].enabled);
    change(&mut s, "cmp/filter/name", "my gel");
    change(
        &mut s,
        "cmp/filter/text",
        "380 0\n500 0.1\n600 0.9\n780 0.9\n",
    );
    assert!(dialog(&s, "cmp/filter").actions[0].enabled);
    item(&mut s, "cmp/filter", "apply");
    assert_eq!(link_of(&s, "wsrc"), "a~ideal:bp450-600,lum~my%20gel");
    assert!(matches!(
        &s.model().cmp.slots[1].filter,
        Some(FilterSlot::Measured { name, trans: Some(_) }) if name == "my gel"
    ));
    // closed without applying: nothing changes
    press(&mut s, "cmp/sources/s1/unfilter");
    press(&mut s, "cmp/sources/s1/filter");
    s.dispatch(UiEvent::new("cmp/filter", EventKind::Dismiss));
    assert!(!has(&s, "cmp/filter"));
    assert_eq!(link_of(&s, "wsrc"), "a~ideal:bp450-600,lum");
}

#[test]
fn a_spectrum_typed_in_and_files() {
    let (_app, mut s) = compare();
    press(&mut s, "cmp/type");
    assert!(has(&s, "cmp/typed/text") && !dialog(&s, "cmp/typed").actions[0].enabled);
    assert_eq!(dialog(&s, "cmp/typed").actions[0].title, "Add");
    change(&mut s, "cmp/typed/text", "400 1\nx y\n");
    assert!(!dialog(&s, "cmp/typed").actions[0].enabled);
    change(&mut s, "cmp/typed/text", "400 1\n");
    assert!(has(&s, "cmp/typed/errors"));
    change(&mut s, "cmp/typed/text", "400 0\n500 0\n");
    assert!(has(&s, "cmp/typed/errors"));
    change(&mut s, "cmp/typed/name", "amber");
    change(&mut s, "cmp/typed/text", "560 0\n590 1\n620 0\n");
    assert!(dialog(&s, "cmp/typed").actions[0].enabled);
    item(&mut s, "cmp/typed", "add");
    assert!(!has(&s, "cmp/typed"));
    // alone it is a source of this session
    assert_eq!(link_of(&s, "wsrc"), "a,lum,file:amber.spd");
    assert!(ratio(&s, "s2") > 0.0 && ratio(&s, "s2") < 0.3);
    assert!(s.take_effects().is_empty());
    // cancelled: nothing is added
    press(&mut s, "cmp/type");
    item(&mut s, "cmp/typed", "cancel");
    assert_eq!(s.model().cmp.slots.len(), 3);
    // a file with a spectrum is a source, another is said to hold none
    file(&mut s, "cmp/file", "led 3000.spd", LED.as_bytes());
    assert_eq!(
        link_of(&s, "wsrc"),
        "a,lum,file:amber.spd,file:led%203000.spd"
    );
    assert_eq!(label(&s, "cmp/sources/s3/origin"), "file led 3000.spd");
    file(&mut s, "cmp/file", "notes.txt", b"hello\n");
    assert_eq!(
        s.model().cmp.notice,
        Some(Notice::NotSpectrum("notes.txt".into()))
    );
    assert!(has(&s, "cmp/not_spectrum"));
    assert_eq!(s.model().cmp.slots.len(), 4);
}

/// A host with a project: its files are offered, a typed spectrum is kept
/// there, the link is the host's.
#[test]
fn a_host_with_a_project() {
    let app = app_with("demo-led-3000k");
    let mut model = Weighting::page(
        &Env::new("en").in_app(&app),
        &vec![("wcmp".into(), "1".into())],
    );
    model.cmp.host_keeps = true;
    model.cmp.host_links = true;
    let lamp = crate::weighting_compare::spectrum_from_text("lamp.spd", LED).unwrap();
    model.cmp.set_library(vec![
        LibrarySource {
            token: "item:f1".into(),
            name: "lamp.spd".into(),
            origin: LibraryOrigin::Project,
            spd: Some(lamp.clone()),
            offered: true,
        },
        LibrarySource {
            token: "item:f2".into(),
            name: "road.ldt".into(),
            origin: LibraryOrigin::Project,
            spd: None,
            offered: true,
        },
        // (a template outside the demo project: found by a row, not offered)
        LibrarySource {
            token: "tpl:lamp".into(),
            name: "A template".into(),
            origin: LibraryOrigin::Template,
            spd: Some(lamp),
            offered: false,
        },
    ]);
    let mut s = Session::with_model(Env::new("en").in_app(&app), model);
    assert!(has(&s, "cmp/heading"));
    // only what has a spectrum is offered; the app's samples are not a host's
    assert_eq!(options(&s, "cmp/add"), ["a", "bb", "lum", "item:f1"]);
    item(&mut s, "cmp/add", "item:f1");
    assert_eq!(link_of(&s, "wsrc"), "a,lum,item:f1:lamp.spd");
    assert_eq!(label(&s, "cmp/sources/s2/origin"), "project");
    // a typed spectrum: shown at once, kept by the host
    press(&mut s, "cmp/type");
    assert_eq!(
        dialog(&s, "cmp/typed").actions[0].title,
        "Add and keep in the project"
    );
    change(&mut s, "cmp/typed/text", "560 0\n590 1\n620 0\n");
    item(&mut s, "cmp/typed", "add");
    let asked = s.take_effects();
    let Some(Effect::Intent { name, arg }) = asked.first() else {
        panic!("{asked:?}")
    };
    assert_eq!(name, KEEP_SPECTRUM);
    assert_eq!(arg["key"], 3);
    assert_eq!(arg["name"], "custom.spd");
    assert!(arg["text"]
        .as_str()
        .unwrap()
        .starts_with("# custom spectrum\n# name: custom\n560 0"));
    assert_eq!(
        link_of(&s, "wsrc"),
        "a,lum,item:f1:lamp.spd,file:custom.spd"
    );
    let before = ratio(&s, "s3");
    s.update(|m, _| m.cmp.kept(3, "f9", "custom.spd"));
    assert_eq!(
        link_of(&s, "wsrc"),
        "a,lum,item:f1:lamp.spd,item:f9:custom.spd"
    );
    assert_eq!(label(&s, "cmp/sources/s3/origin"), "custom");
    assert_eq!(ratio(&s, "s3"), before);
    assert!(matches!(&s.model().cmp.slots[3].kind, Kind::Item { id, .. } if id == "f9"));
    // a file that left the project
    s.update(|m, _| m.cmp.set_library(Vec::new()));
    assert_eq!(
        label(&s, "cmp/sources/s2/missing"),
        "lamp.spd is not in the current project"
    );
    // the link is the host's own
    press(&mut s, "cmp/share");
    assert_eq!(s.take_effects(), vec![Effect::intent(COPY_LINK)]);
    assert!(has(&s, "cmp/status"));
}

#[test]
fn the_table_is_sorted_and_taken_away() {
    let (_app, mut s) = compare();
    item(&mut s, "cmp/add", "bb");
    let order = |s: &Session<Weighting>| -> Vec<String> {
        table(s).rows.iter().map(|r| r.key.clone()).collect()
    };
    assert_eq!(order(&s), ["s0", "s1", "s2"]);
    let sort = |s: &mut Session<Weighting>, column: &str, descending: bool| {
        s.dispatch(UiEvent::new(
            "cmp/numbers",
            EventKind::Sort {
                column: column.into(),
                descending,
            },
        ));
    };
    // a number's column: largest first, whatever the renderer proposes
    // (illuminant A 1, the cooler blackbody below it, the LED 0.68)
    sort(&mut s, "ratio", false);
    assert_eq!(order(&s), ["s0", "s2", "s1"]);
    assert_eq!(
        (table(&s).sort.as_str(), table(&s).descending),
        ("ratio", true)
    );
    // the same column again: the other way
    sort(&mut s, "ratio", false);
    assert_eq!(order(&s), ["s1", "s2", "s0"]);
    // names: A to Z first
    sort(&mut s, "source", true);
    assert_eq!(
        (table(&s).sort.as_str(), table(&s).descending),
        ("source", false)
    );
    assert_eq!(order(&s), ["s2", "s0", "s1"]);
    sort(&mut s, "nothing", false);
    assert_eq!(table(&s).sort, "source");

    // the CSV in that order
    press(&mut s, "cmp/csv");
    assert_eq!(
        s.take_effects(),
        vec![Effect::SaveFile {
            name: "weighting_comparison_ppix.csv".into(),
            mime: "text/csv".into(),
            resource: "cmp/csv".into(),
        }]
    );
    let Some(Resource::Text { text, mime }) = s.resource("cmp/csv") else {
        panic!()
    };
    assert_eq!(mime, "text/csv");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[1].starts_with("\"Incandescent, blackbody 2700 K\",built-in,"));
    assert!(lines[2].starts_with(
        "\"Incandescent, CIE illuminant A (2856 K)\",built-in,1.000000,ratio_to_illuminant_a,1.0000,"
    ));
    // a chart as a file: on white, as a picture too
    press(&mut s, "cmp/weighted/png");
    assert_eq!(
        s.take_effects(),
        vec![Effect::SaveFile {
            name: "weighting_weighted_ppix.png".into(),
            mime: "image/png".into(),
            resource: "cmp/weighted/file".into(),
        }]
    );
    let Some(Resource::Text { text, mime }) = s.resource("cmp/weighted/file") else {
        panic!()
    };
    assert_eq!(mime, "image/svg+xml");
    assert!(
        text.contains(r##"<rect width="760" height="326" fill="#ffffff"/>"##),
        "{}",
        &text[..300]
    );
    let Some(Resource::Text { text, .. }) = s.resource("cmp/spectra/chart") else {
        panic!()
    };
    assert!(text.starts_with("<svg") && !text.contains("<rect"));

    // the report: asked of the shell, busy until it answers
    press(&mut s, "cmp/report");
    assert_eq!(
        s.take_effects(),
        vec![Effect::Report {
            name: "weighting_comparison_ppix.pdf".into(),
            typst: "cmp/typst".into(),
        }]
    );
    assert!(s.model().cmp.report_busy && !s.table().get("cmp/report").unwrap().enabled);
    let Some(Resource::Text { text: source, .. }) = s.resource("cmp/typst") else {
        panic!()
    };
    assert!(source.contains("Compare light sources") && source.contains("2026-12-03"));
    assert!(source.contains("Planck"));
    // (the one source's report is asked for meanwhile: each answer is its own)
    change(&mut s, "mode", "one");
    press(&mut s, "report");
    assert!(s.model().report_busy);
    assert_eq!(
        s.take_effects(),
        vec![Effect::Report {
            name: "spectral_weighting_ppix.pdf".into(),
            typst: "typst".into(),
        }]
    );
    s.dispatch(UiEvent::new(
        "root",
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": false, "error": "x"}),
        },
    ));
    assert!(!s.model().cmp.report_busy && s.model().cmp.report_failed);
    assert!(s.model().report_busy);
    s.dispatch(UiEvent::new(
        "root",
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": true}),
        },
    ));
    assert!(!s.model().report_busy && !s.model().report_failed);
    change(&mut s, "mode", "compare");
    assert!(has(&s, "cmp/report_failed"));

    // the link, alone: the app's address with the comparison
    press(&mut s, "cmp/share");
    let asked = s.take_effects();
    let Some(Effect::CopyText { text }) = asked.first() else {
        panic!("{asked:?}")
    };
    assert_eq!(
        text,
        "https://candelabra.eu/app/#tab=spectral&spectralview=weighting&wcmp=1&wcurve=ppix&wsrc=a%2Clum%2Cbb&wbase=0&wbb=2700"
    );
    assert_eq!(s.model().cmp.notice, Some(Notice::LinkCopied));
}

/// The curve in the editor and saved curves weight the comparison too; the
/// observer changes what a lux is.
#[test]
fn curves_and_the_observer() {
    let (app, mut s) = compare();
    let curves = options(&s, "cmp/curve");
    assert!(
        curves.contains(&"builtin:melanopic".to_string()) && curves.contains(&"editor".to_string())
    );
    change(&mut s, "cmp/curve", "builtin:melanopic");
    assert_eq!(link_of(&s, "wcurve"), "melanopic");
    assert_eq!(table(&s).columns[1].title, "× D65");
    // the editor's text (here still protoporphyrin IX's)
    change(&mut s, "cmp/curve", "editor");
    assert_eq!(link_of(&s, "wcurve"), "draft");
    assert!((ratio(&s, "s1") - 0.68).abs() < 0.01);
    // a curve saved in the one-source view is offered here
    change(&mut s, "mode", "one");
    change(
        &mut s,
        "edit/editor",
        "# name: mine\n380 0\n400 0.5\n450 1\n500 0.5\n600 0.2\n700 0\n",
    );
    change(&mut s, "edit/name", "mine");
    press(&mut s, "edit/save");
    change(&mut s, "mode", "compare");
    assert!(options(&s, "cmp/curve").contains(&"saved:mine".to_string()));
    // (the editor's curve is the comparison's: it follows what was typed)
    let typed = ratio(&s, "s1");
    assert!((typed - 0.68).abs() > 0.02, "{typed}");
    change(&mut s, "cmp/curve", "saved:mine");
    assert_eq!(link_of(&s, "wcurve"), "saved:mine");
    assert_eq!(ratio(&s, "s1"), typed);
    // the 10° observer
    change(&mut s, "cmp/curve", "builtin:ppix");
    let v2 = ratio(&s, "s1");
    app.update(|state| state.observer = Observer::V10);
    s.poll();
    assert!((ratio(&s, "s1") - v2).abs() > 1e-4);
}

/// A host keeps the model while the view is away: the comparison is the
/// same when it is shown again, without what only lasts while it is open.
#[test]
fn a_model_kept_by_its_host() {
    let (app, mut s) = compare();
    item(&mut s, "cmp/add", "bb");
    press(&mut s, "cmp/sources/s0/filter");
    press(&mut s, "cmp/report");
    s.take_effects();
    assert!(s.model().cmp.report_busy && has(&s, "cmp/filter"));
    let env = Env::new("en").in_app(&app);
    let kept = s.model().clone().resumed(&env);
    let again = Session::with_model(env, kept);
    assert_eq!(link_of(&again, "wsrc"), "a,lum,bb");
    assert!(!has(&again, "cmp/filter") && !again.model().cmp.report_busy);
    assert!(again.table().get("cmp/report").unwrap().enabled);
    assert!((ratio(&again, "s1") - 0.68).abs() < 0.01);
}

#[test]
fn every_language() {
    let app = app_with("demo-led-3000k");
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let link: LinkPairs = vec![
            ("wcmp".into(), "1".into()),
            ("wsrc".into(), "a,bb~ideal:lp500,lum,file:x.spd".into()),
        ];
        let mut s: Session<Weighting> = Session::open(Env::new(lang).in_app(&app), &link);
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert_eq!(table(&s).rows.len(), 4, "{lang}");
        press(&mut s, "cmp/type");
        press(&mut s, "cmp/sources/s0/filter");
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(has(&s, "cmp/typed") && has(&s, "cmp/filter"), "{lang}");
    }
}
