//! The street designer driven like a renderer drives it: the standards'
//! questions, the geometry, the plan's markings, the optimizer, the
//! observer comparison, the exports, the link.

use crate::app::CandelabraExt;
use eulumdat::street::layout_tradeoff_markers;

use super::*;
use crate::app::AppCtx;
use crate::screens::luminaire::sample;
use crate::ui::node::{ChoiceProps, Kind, NumberProps, TableProps};
use crate::ui::{EventKind, PointerPhase, Session, UiEvent, Value};

fn app_with(id: &str) -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample(id).unwrap());
    app
}

fn open_in(app: &AppCtx, link: &[(&str, &str)]) -> Session<StreetDesigner> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en").in_app(app), &link)
}

fn has(s: &Session<StreetDesigner>, id: &str) -> bool {
    s.table().get(id).is_some()
}

fn fact(s: &Session<StreetDesigner>, id: &str, key: &str) -> String {
    s.table()
        .get(id)
        .unwrap_or_else(|| panic!("{id}"))
        .facts
        .get(key)
        .cloned()
        .unwrap_or_default()
}

fn text_of(s: &Session<StreetDesigner>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Label(l) => l.text.clone(),
        Kind::Value(v) => v.text.clone(),
        Kind::Notice(n) => n.text.clone(),
        Kind::Button(b) => b.title.clone(),
        _ => panic!("{id}: no text"),
    }
}

fn options(s: &Session<StreetDesigner>, id: &str) -> (String, Vec<String>) {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("{id}: a choice"),
    }
}

fn number(s: &Session<StreetDesigner>, id: &str) -> NumberProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Number(n) => n.clone(),
        _ => panic!("{id}: a number"),
    }
}

fn table(s: &Session<StreetDesigner>, id: &str) -> TableProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("{id}: a table"),
    }
}

fn choose(s: &mut Session<StreetDesigner>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

fn set(s: &mut Session<StreetDesigner>, node: &str, value: f64) {
    s.dispatch(UiEvent::change(node, Value::Num(value)));
}

fn svg(s: &Session<StreetDesigner>, id: &str) -> String {
    match s.resource(id) {
        Some(Resource::Text { mime, text }) if mime == "image/svg+xml" => text,
        _ => panic!("{id}: a picture"),
    }
}

#[test]
fn a_street_is_lit_and_checked() {
    let app = app_with("road-luminaire");
    let mut s = open_in(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let ldt = app.luminaire().unwrap().ldt.clone();
    assert!(text_of(&s, "source").contains(&ldt.luminaire_name));
    // the roadway's illuminance is the core's, maintained
    let road = StreetLayout::default().compute(&ldt, MF);
    let avg: f64 = fact(&s, "stats", "avg").parse().unwrap();
    let min: f64 = fact(&s, "stats", "min").parse().unwrap();
    assert!((avg - road.avg_lux).abs() < 1e-3 && (min - road.min_lux).abs() < 1e-3);
    assert!(avg > 1.0 && min > 0.0 && min < avg);
    assert!(text_of(&s, "stats").ends_with(" lx"));
    assert!(svg(&s, "plan").contains("<svg"));
    // the ordinance for the luminaire, then the region's standard
    let checks = s.model().compliance().to_vec();
    assert_eq!(checks.len(), 2);
    assert!(checks[0].standard.contains("MLO") && checks[1].standard.contains("RP-8"));
    assert!(has(&s, "compliance/r0/title") && has(&s, "compliance/r1/items"));
    let items = table(&s, "compliance/r1/items");
    assert_eq!(items.columns.len(), 4);
    assert_eq!(items.rows.len(), checks[1].items.len());
    assert_eq!(
        fact(&s, "compliance/r1", "passed"),
        checks[1].passed().to_string()
    );
    // RP-8 asks two things
    assert_eq!(options(&s, "standard").0, "rp8");
    assert_eq!(options(&s, "tree/road").0, "collector");
    choose(&mut s, "tree/road", "major");
    choose(&mut s, "tree/pedestrians", "high");
    assert_eq!(
        (s.model().rp8_road, s.model().rp8_ped),
        (RoadClass::Major, PedestrianConflict::High)
    );
    assert!(s.model().compliance()[1].standard.contains("Major"));
    // EN 13201: a family, its questions, the class they give
    choose(&mut s, "standard", "en13201");
    assert!(!has(&s, "tree/road") && has(&s, "tree/family") && has(&s, "tree/speed"));
    let class = fact(&s, "tree/class", "class");
    assert_eq!(class, s.model().en_class().to_string());
    assert!(class.starts_with('C'), "{class}");
    assert!(s.model().compliance()[1].standard.contains(&class));
    choose(&mut s, "tree/speed", "very_high");
    choose(&mut s, "tree/volume", "very_high");
    choose(&mut s, "tree/task", "very_difficult");
    let harder = fact(&s, "tree/class", "class");
    assert_ne!(harder, class);
    assert_eq!(s.model().en_c.design_speed, DesignSpeed::VeryHigh);
    choose(&mut s, "tree/family", "p");
    assert!(!has(&s, "tree/speed") && has(&s, "tree/walking") && has(&s, "tree/faces"));
    assert!(fact(&s, "tree/class", "class").starts_with('P'));
    choose(&mut s, "tree/faces", "necessary");
    assert_eq!(
        s.model().en_p.facial_recognition,
        FacialRecognition::Necessary
    );
    // CJJ 45: the road's grade
    choose(&mut s, "standard", "cjj45");
    assert!(has(&s, "tree/grade") && !has(&s, "tree/family"));
    choose(&mut s, "tree/grade", "expressway");
    assert_eq!(s.model().cjj_class(), Cjj45Class::ClassI);
    assert!(s.model().compliance()[1].standard.contains("CJJ"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert_eq!(
        s.link(),
        vec![("standard".to_string(), "cjj45".to_string())]
    );
}

#[test]
fn the_geometry_in_the_users_unit() {
    let app = app_with("road-luminaire");
    let mut s = open_in(&app, &[]);
    let before: f64 = fact(&s, "stats", "avg").parse().unwrap();
    assert_eq!(number(&s, "layout/spacing").value, 30.0);
    assert_eq!(number(&s, "layout/spacing").unit, "m");
    set(&mut s, "layout/spacing", 20.0);
    assert_eq!(s.model().layout.pole_spacing_m, 20.0);
    let closer: f64 = fact(&s, "stats", "avg").parse().unwrap();
    assert!(closer > before * 1.2, "{closer} {before}");
    set(&mut s, "layout/lanes", 4.0);
    set(&mut s, "layout/height", 12.0);
    set(&mut s, "layout/tilt", 5.0);
    choose(&mut s, "layout/arrangement", "opposite");
    let l = s.model().layout.clone();
    assert_eq!(
        (l.num_lanes, l.mounting_height_m, l.tilt_deg, l.arrangement),
        (4, 12.0, 5.0, Arrangement::Opposite)
    );
    // what is out of range is held
    set(&mut s, "layout/lanes", 0.0);
    assert_eq!(s.model().layout.num_lanes, 1);
    // feet and footcandles
    app.update(|a| a.units = UnitSystem::Imperial);
    s.poll();
    let spacing = number(&s, "layout/spacing");
    assert_eq!(spacing.unit, "ft");
    assert!(
        (spacing.value - 20.0 / 0.3048).abs() < 0.01,
        "{}",
        spacing.value
    );
    assert!(text_of(&s, "stats").ends_with(" fc"));
    set(&mut s, "layout/spacing", 100.0);
    assert!((s.model().layout.pole_spacing_m - 30.48).abs() < 1e-6);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn markings_and_pictures() {
    let app = app_with("road-luminaire");
    let mut s = open_in(&app, &[]);
    assert!(!has(&s, "threshold_note") && !has(&s, "ratio"));
    let plain = svg(&s, "plan");
    choose(&mut s, "threshold", "custom");
    assert!(has(&s, "ratio"));
    assert_eq!(text_of(&s, "threshold_note"), "below 40% of avg");
    set(&mut s, "ratio", 0.7);
    assert_eq!(text_of(&s, "threshold_note"), "below 70% of avg");
    let marked = svg(&s, "plan");
    assert_ne!(marked, plain);
    // a standard's own floor
    choose(&mut s, "standard", "en13201");
    choose(&mut s, "threshold", "en13201");
    assert!(
        text_of(&s, "threshold_note").starts_with("below ")
            && text_of(&s, "threshold_note").ends_with(" lx")
    );
    assert!(!has(&s, "ratio"));
    choose(&mut s, "threshold", "off");
    s.dispatch(UiEvent::change("grid", Value::Bool(true)));
    assert_ne!(svg(&s, "plan"), plain);
    s.dispatch(UiEvent::press("save_plan"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::SaveFile {
            name: "street-plan-view.svg".into(),
            mime: "image/svg+xml".into(),
            resource: "plan".into(),
        }]
    );
    // the luminaire along and across the road
    assert!(!has(&s, "planes_chart"));
    s.dispatch(UiEvent::press("planes"));
    assert!(has(&s, "planes_chart") && s.model().planes);
    assert!(svg(&s, "planes_chart").contains("<svg"));
    s.dispatch(UiEvent::press("save_planes"));
    match s.take_effects().as_slice() {
        [Effect::SaveFile { name, resource, .. }] => {
            assert_eq!(name, "street-principal-planes.svg");
            assert!(svg(&s, resource).contains("<svg"));
        }
        other => panic!("{other:?}"),
    }
    s.dispatch(UiEvent::press("planes"));
    assert!(!has(&s, "planes_chart"));
    // a dark shell draws a dark plan
    let dark: Session<StreetDesigner> = Session::open(
        {
            let mut env = Env::new("en").in_app(&app);
            env.dark = true;
            env
        },
        &Vec::new(),
    );
    assert_ne!(svg(&dark, "plan"), plain);
}

#[test]
fn the_optimizer_finds_layouts_that_pass() {
    let app = app_with("road-luminaire");
    let mut s = open_in(&app, &[("standard", "en13201")]);
    assert!(has(&s, "optimizer/none") && !has(&s, "optimizer/results"));
    // (a coarser sweep than the usual one: a test's time)
    s.update(|m, _| {
        m.bounds.pole_spacing_step_m = 15.0;
        m.bounds.mounting_height_step_m = 3.0;
    });
    choose(&mut s, "optimizer/objective", "poles");
    s.dispatch(UiEvent::press("optimizer/run"));
    assert!(!s.working());
    let found = s.model().found().expect("layouts").clone();
    assert!(found.all.len() > 3, "{}", found.all.len());
    // cheapest first
    assert!(found.all.windows(2).all(|w| w[0].cost <= w[1].cost));
    assert_eq!(found.top().len(), 3);
    // the front is of the list as it is shown: none of its layouts has
    // another with fewer poles and more light
    assert!(!found.frontier.is_empty());
    for &i in &found.frontier {
        let a = &found.all[i];
        assert!(!found.all.iter().any(|b| b.poles_per_km < a.poles_per_km
            && b.design.avg_illuminance_lux > a.design.avg_illuminance_lux));
    }
    assert_eq!(
        fact(&s, "optimizer/results", "passing"),
        found.all.len().to_string()
    );
    assert!(has(&s, "optimizer/results/c0/apply") && has(&s, "optimizer/results/c2/numbers"));
    assert!(!has(&s, "optimizer/results/c3"));
    // the cheapest becomes the design, and the design then passes
    s.dispatch(UiEvent::press("optimizer/results/c0/apply"));
    let (l, best) = (s.model().layout.clone(), &found.all[0]);
    assert_eq!(
        (l.pole_spacing_m, l.mounting_height_m, l.arrangement),
        (
            best.pole_spacing_m,
            best.mounting_height_m,
            best.arrangement
        )
    );
    assert!(s.model().compliance()[1].passed());
    assert_eq!(fact(&s, "compliance/r1", "passed"), "true");
    // every passing layout in one chart; one pressed there is taken
    assert!(!has(&s, "optimizer/tradeoff_chart"));
    s.dispatch(UiEvent::press("optimizer/tradeoff"));
    assert!(has(&s, "optimizer/tradeoff_chart"));
    assert!(svg(&s, "optimizer/chart").contains("tradeoff-marker"));
    let pick = found.all.len() - 1;
    let (x, y, _) = layout_tradeoff_markers(&found.all, 560.0, 340.0)[pick];
    s.dispatch(UiEvent::new(
        "optimizer/tradeoff_chart",
        EventKind::Pointer {
            phase: PointerPhase::Tap,
            x,
            y,
            px_per_unit: 1.0,
            button: 0,
            mods: 0,
        },
    ));
    let taken = &found.all[pick];
    let same_place = |c: &OptimizationCandidate| {
        c.poles_per_km == taken.poles_per_km
            && c.design.avg_illuminance_lux == taken.design.avg_illuminance_lux
    };
    let l = s.model().layout.clone();
    assert!(found.all.iter().filter(|c| same_place(c)).any(|c| (
        l.pole_spacing_m,
        l.mounting_height_m,
        l.arrangement
    ) == (
        c.pole_spacing_m,
        c.mounting_height_m,
        c.arrangement
    )));
    // a press beside every marker changes nothing
    let before = s.model().layout.clone();
    s.dispatch(UiEvent::new(
        "optimizer/tradeoff_chart",
        EventKind::Pointer {
            phase: PointerPhase::Tap,
            x: 2.0,
            y: 2.0,
            px_per_unit: 1.0,
            button: 0,
            mods: 0,
        },
    ));
    assert_eq!(s.model().layout, before);
    // the table as files
    s.dispatch(UiEvent::press("exports/csv"));
    s.dispatch(UiEvent::press("exports/json"));
    let effects = s.take_effects();
    assert_eq!(effects.len(), 2);
    match s.resource("exports/csv") {
        Some(Resource::Text { text, .. }) => {
            assert_eq!(text.lines().count(), found.all.len() + 1);
            assert!(text.starts_with("spacing_m,mounting_height_m,arrangement,"));
        }
        _ => panic!("the table"),
    }
    match s.resource("exports/json") {
        Some(Resource::Text { text, .. }) => {
            let v: serde_json::Value = serde_json::from_str(&text).unwrap();
            let list = v["candidates"].as_array().unwrap();
            assert_eq!(list.len(), found.all.len());
            assert_eq!(
                list.iter().filter(|c| c["pareto_front"] == true).count(),
                found.frontier.len()
            );
        }
        _ => panic!("the table"),
    }
    // another objective: another order
    choose(&mut s, "optimizer/objective", "safety");
    s.dispatch(UiEvent::press("optimizer/run"));
    let safest = s.model().found().unwrap().clone();
    assert!(safest.all[0].design.uniformity_overall >= found.all[0].design.uniformity_overall);
    // another luminaire: what was found for the old one is gone
    app.set_luminaire(sample("fluorescent-luminaire").unwrap());
    s.poll();
    assert!(s.model().found().is_none() && has(&s, "optimizer/none"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn the_observer_comparison_for_a_road() {
    let app = app_with("demo-led-3000k");
    let mut s = open_in(&app, &[("standard", "en13201"), ("obs", "1")]);
    assert!(s.model().obs_open);
    // the demo LED: 4.64 % between the observers
    let gross: f64 = fact(&s, "observer/scenarios", "delta-gross")
        .parse()
        .unwrap();
    assert!((gross - 4.64).abs() < 0.05, "{gross}");
    let net: f64 = fact(&s, "observer/scenarios", "delta-net").parse().unwrap();
    assert!(net.abs() < gross.abs());
    let rows = table(&s, "observer/scenarios");
    assert_eq!((rows.columns.len(), rows.rows.len()), (5, 2));
    assert!(rows.rows[0].cells[2].ends_with("/ km"));
    assert!(text_of(&s, "observer/class").contains(&s.model().en_class().to_string()));
    assert!(!has(&s, "observer/ten") && !has(&s, "observer/synthesized"));
    // the energy follows the hours
    let kwh: f64 = fact(&s, "observer/energy", "kwh").parse().unwrap();
    set(&mut s, "observer/hours", 2000.0);
    let half: f64 = fact(&s, "observer/energy", "kwh").parse().unwrap();
    assert!((half / kwh - 0.5).abs() < 1e-3, "{half} {kwh}");
    choose(&mut s, "observer/reference", "none");
    assert_eq!(table(&s, "observer/scenarios").rows.len(), 1);
    s.dispatch(UiEvent::press("observer/method"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::OpenUrl {
            url: "https://doi.org/10.1038/s41598-026-79196-5".into()
        }]
    );
    // the 10° setting: a line on what the checks keep to
    app.update(|a| a.observer = Observer::V10);
    s.poll();
    assert!(has(&s, "observer/ten"));
    // folded: nothing is drawn, and the link forgets it
    s.dispatch(UiEvent::new("observer", EventKind::Open { open: false }));
    assert!(has(&s, "observer") && !has(&s, "observer/scenarios"));
    assert_eq!(
        s.link(),
        vec![("standard".to_string(), "en13201".to_string())]
    );
    // a luminaire with a colour temperature only: a synthesized spectrum
    app.set_luminaire(sample("road-luminaire").unwrap());
    s.poll();
    s.dispatch(UiEvent::new("observer", EventKind::Open { open: true }));
    assert!(has(&s, "observer/synthesized") || has(&s, "observer/none"));
}

#[test]
fn the_report_the_light_scene_and_every_language() {
    let app = app_with("road-luminaire");
    let mut s = open_in(&app, &[]);
    s.dispatch(UiEvent::press("exports/report"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Report {
            name: "street-report.pdf".into(),
            typst: "exports/typst".into(),
        }]
    );
    match s.resource("exports/typst") {
        Some(Resource::Text { text, .. }) => {
            let name = app.luminaire().unwrap().ldt.luminaire_name.clone();
            assert!(text.contains("RP-8") && text.len() > 2_000);
            assert!(text.contains(name.split_whitespace().next().unwrap()));
        }
        _ => panic!("the report"),
    }
    // (while it is made the button waits; the shell says when it is done)
    assert!(!s.table().get("exports/report").unwrap().enabled);
    s.dispatch(UiEvent::new(
        crate::ui::ROOT,
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": false, "error": "no compiler"}),
        },
    ));
    assert!(s.table().get("exports/report").unwrap().enabled && has(&s, "exports/report_failed"));
    // a shell with a Light scene is handed the street
    assert!(!has(&s, "scene"));
    let env = Env::new("en").in_app(&app).with_caps(&[CAP_LIGHT_SCENE]);
    let mut s: Session<StreetDesigner> = Session::open(env, &Vec::new());
    set(&mut s, "layout/spacing", 25.0);
    s.dispatch(UiEvent::press("scene"));
    match s.take_effects().as_slice() {
        [Effect::Intent { name, arg }] => {
            assert_eq!(name, intent::OPEN_LIGHT_SCENE);
            assert_eq!(arg["mf"], 0.8);
            let layout: StreetLayout = serde_json::from_value(arg["layout"].clone()).unwrap();
            assert_eq!(layout, s.model().layout);
            assert_eq!(layout.pole_spacing_m, 25.0);
        }
        other => panic!("{other:?}"),
    }
    // without a luminaire the screen says what it needs
    let empty: Session<StreetDesigner> = Session::open(Env::new("en"), &Vec::new());
    assert_eq!(empty.table().problems(), Vec::<String>::new());
    assert!(has(&empty, "none") && !has(&empty, "plan") && !has(&empty, "compliance"));
    assert!(!empty.table().get("optimizer/run").unwrap().enabled);
    // a kept model, shown again
    let kept = s.model().clone().resumed();
    assert_eq!(kept.layout.pole_spacing_m, 25.0);
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        for standard in ["rp8", "en13201", "cjj45"] {
            let link = vec![
                ("standard".to_string(), standard.to_string()),
                ("obs".to_string(), "1".to_string()),
            ];
            let s: Session<StreetDesigner> = Session::open(Env::new(lang).in_app(&app), &link);
            assert_eq!(
                s.table().problems(),
                Vec::<String>::new(),
                "{lang} {standard}"
            );
            // (the usual standard is not written into a link)
            let written: LinkPairs = link.iter().filter(|(_, v)| v != "rp8").cloned().collect();
            assert_eq!(s.link(), written, "{lang} {standard}");
        }
    }
}
