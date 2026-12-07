//! The overview: the luminaires at hand in a table (picked = every tool's,
//! a file of the user's own kept beside the samples, sorted on request),
//! the diagrams of the one picked, what to do with it, the sensors and the
//! tools.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::catalog::Group;
use crate::ui::node::Kind;
use crate::ui::{EventKind, Session, UiEvent};

fn overview() -> (AppCtx, Session<Overview>) {
    let app = AppCtx::new();
    let s = Session::open(Env::new("en").in_app(&app), &Vec::new());
    (app, s)
}

fn table(s: &Session<Overview>) -> crate::ui::node::TableProps {
    match &s.table().get("luminaires/table").expect("the table").kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("a table"),
    }
}

fn select(s: &mut Session<Overview>, key: &str) {
    s.dispatch(UiEvent::new(
        "luminaires/table",
        EventKind::Select {
            keys: vec![key.to_string()],
        },
    ));
}

#[test]
fn every_language_has_the_overview() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let app = AppCtx::new();
        let s = Session::<Overview>::open(Env::new(lang).in_app(&app), &Vec::new());
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
        for id in [
            "guide/title",
            "guide/selected",
            "luminaires/table",
            "sensors/demo",
        ] {
            assert!(s.table().get(id).is_some(), "{lang}: {id}");
        }
    }
}

#[test]
fn nothing_picked_yet() {
    let (_, s) = overview();
    // the samples are listed, none chosen
    let t = table(&s);
    assert_eq!(t.rows.len(), crate::demo::samples().len());
    assert!(t.selection.is_empty());
    // what needs a luminaire waits for one
    for id in ["guide/editor", "guide/interior", "guide/report"] {
        assert!(!s.table().get(id).unwrap().enabled, "{id}");
    }
    assert!(s.table().get("luminaires/cards").is_none());
}

#[test]
fn a_row_picked_is_every_tool_s_luminaire() {
    let (app, mut s) = overview();
    select(&mut s, "sample:road-luminaire");
    assert_eq!(app.luminaire().unwrap().name, "road_luminaire.ldt");
    assert_eq!(
        table(&s).selection,
        vec!["sample:road-luminaire".to_string()]
    );
    // its diagrams, drawn
    for view in VIEWS {
        let id = format!("luminaires/{}/card/diagram", view.id());
        assert!(s.table().get(&id).is_some(), "{id}");
        match s.resource(&id) {
            Some(Resource::Text { text, .. }) => assert!(text.starts_with("<svg"), "{id}"),
            _ => panic!("{id}: its picture"),
        }
    }
    assert!(s.table().get("guide/editor").unwrap().enabled);
    // the row's values
    let road = table(&s)
        .rows
        .into_iter()
        .find(|r| r.key == "sample:road-luminaire")
        .unwrap();
    assert_eq!(road.cells[3], "33200 lm");
    assert!(road.cells[5].starts_with('B'));
}

#[test]
fn a_file_of_the_user_s_own_stays_beside_the_samples() {
    let (app, mut s) = overview();
    let mut road = sample("road-luminaire").unwrap();
    road.name = "my street lamp.ldt".into();
    app.set_luminaire(road);
    s.poll();
    let t = table(&s);
    assert_eq!(t.rows.len(), crate::demo::samples().len() + 1);
    assert_eq!(t.rows[0].key, "file");
    assert_eq!(t.selection, vec!["file".to_string()]);
    // a sample looked at; the file is still there and comes back
    select(&mut s, "sample:projector");
    assert_eq!(app.luminaire().unwrap().name, "projector.ldt");
    assert_eq!(table(&s).rows[0].key, "file");
    select(&mut s, "file");
    assert_eq!(app.luminaire().unwrap().name, "my street lamp.ldt");
}

#[test]
fn sorted_as_asked() {
    let (_, mut s) = overview();
    s.dispatch(UiEvent::new(
        "luminaires/table",
        EventKind::Sort {
            column: "lumens".into(),
            descending: true,
        },
    ));
    let rows = s.model().rows();
    assert!(rows.windows(2).all(|w| w[0].flux_lm >= w[1].flux_lm));
    assert_eq!(table(&s).sort, "lumens");
    // the grow light before the road luminaire (with every template of
    // the Demo, floodlights come first)
    let at = |key: &str| rows.iter().position(|r| r.key == key).unwrap();
    assert!(at("sample:tm-33-23-horticultural-led") < at("sample:road-luminaire"));
    let brightest = rows.iter().map(|r| r.flux_lm).fold(0.0, f64::max);
    assert_eq!(rows[0].flux_lm, brightest);
}

#[test]
fn what_to_do_with_it() {
    let (_, mut s) = overview();
    select(&mut s, "sample:fluorescent-luminaire");
    // (the Demo opens its last sample again)
    assert_eq!(
        s.take_effects(),
        vec![Effect::Store {
            key: DEMO_LUMINAIRE_KEY.into(),
            value: Some("fluorescent-luminaire".into())
        }]
    );
    s.dispatch(UiEvent::press("guide/interior"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "interior".into(),
            link: Vec::new()
        }]
    );
    s.dispatch(UiEvent::press("guide/report"));
    match s.take_effects().as_slice() {
        [Effect::Report { name, typst }] => {
            assert_eq!(name, "fluorescent_luminaire.pdf");
            assert!(
                matches!(s.resource(typst), Some(Resource::Text { text, .. }) if !text.is_empty())
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(!s.table().get("guide/report").unwrap().enabled);
    s.dispatch(UiEvent::new(
        crate::ui::ROOT,
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": true}),
        },
    ));
    assert!(s.table().get("guide/report").unwrap().enabled);
}

#[test]
fn the_sensors_and_the_tools() {
    let (app, mut s) = overview();
    s.dispatch(UiEvent::press("sensors/demo"));
    assert_eq!(app.read(|a| a.sensors.len()), 6);
    assert!(s.table().get("sensors/demo").is_none());
    let first = app.read(|a| a.sensors[0].name.clone());
    s.dispatch(UiEvent::press("sensors/s0"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "sensors".into(),
            link: vec![("pick".into(), first)],
        }]
    );
    // every tool of the catalogue but the start's and the developer's, as a card
    let tools = catalog(&Env::new("en"), false);
    for tool in tools
        .iter()
        .filter(|t| !matches!(t.group, Group::Start | Group::Developer))
    {
        let group = serde_json::to_value(tool.group).unwrap();
        let id = format!("showcase/tools_{}/{}", group.as_str().unwrap(), tool.route);
        assert!(s.table().get(&id).is_some(), "{id}");
    }
    s.dispatch(UiEvent::press("showcase/tools_analysis/spectrum-lab"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "spectrum-lab".into(),
            link: Vec::new()
        }]
    );
}

#[test]
fn the_showcase_draws_the_luminaire_in_work() {
    use crate::ui::node::Kind;
    let app = crate::app::AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = Session::<Overview>::open(Env::new("en").in_app(&app), &Vec::new());
    s.poll();
    // the diagrams' card carries a picture of the road luminaire
    let card = s
        .table()
        .get("showcase/tools_analysis/diagrams")
        .expect("the card");
    let Kind::Card(p) = &card.kind else {
        panic!("{:?}", card.kind)
    };
    let res = p.picture.clone().expect("a picture");
    let Some(Resource::Text { text, .. }) = s.resource(&res.id) else {
        panic!("an SVG")
    };
    assert!(
        text.starts_with("<svg") && text.len() > 1000,
        "{}",
        &text[..80.min(text.len())]
    );
    assert!(
        s.table().get("showcase_sample").is_none(),
        "a luminaire is open"
    );
    // the highlights come with the landing page's pictures (the native apps)
    let highlight = s.table().get("showcase/tools_design/hl_emergency");
    assert_eq!(
        highlight.is_some(),
        crate::screens::welcome::has_picture("emergency_plan.svg")
    );
    if highlight.is_some() {
        s.take_effects();
        s.dispatch(UiEvent::press("showcase/tools_design/hl_emergency"));
        let effects = s.take_effects();
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::Navigate { route, .. } if route == "interior")),
            "{effects:?}"
        );
    }
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn every_tool_card_has_a_picture_and_the_fold_is_kept() {
    use crate::ui::node::Kind;
    let app = crate::app::AppCtx::new();
    let mut s = Session::<Overview>::open(Env::new("de").in_app(&app), &Vec::new());
    s.poll();
    // no luminaire open: the sample is drawn, and the page says so
    assert!(s.table().get("showcase/sample").is_some());
    let cards: Vec<_> = s
        .table()
        .nodes
        .iter()
        .filter(|n| n.id.starts_with("showcase/tools_") && matches!(n.kind, Kind::Card(_)))
        .cloned()
        .collect();
    assert!(cards.len() >= 15, "{}", cards.len());
    for card in &cards {
        let Kind::Card(p) = &card.kind else {
            unreachable!()
        };
        let landing = matches!(
            card.id.rsplit('/').next().unwrap(),
            "ppfd"
                | "spectral"
                | "compare"
                | "interior"
                | "street"
                | "sensors"
                | "sensor-compare"
                | "goniometer"
        );
        if landing && !crate::screens::welcome::has_picture("cone.svg") {
            continue;
        }
        let res = p
            .picture
            .as_ref()
            .unwrap_or_else(|| panic!("{}: no picture", card.id));
        let made = s
            .resource(&res.id)
            .unwrap_or_else(|| panic!("{}: not made", card.id));
        let size = match &made {
            Resource::Text { text, .. } => text.len(),
            Resource::Bytes { bytes, .. } => bytes.len(),
            Resource::Rgba { pixels, .. } => pixels.len(),
        };
        assert!(size > 200, "{}: {size} bytes", card.id);
    }
    // folded, and kept so
    s.dispatch(UiEvent::new("showcase", EventKind::Open { open: false }));
    let effects = s.take_effects();
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Store { key, value } if key == "overview_showcase" && value.as_deref() == Some("0"))),
        "{effects:?}"
    );
    let mut env = Env::new("de").in_app(&app);
    env.stored.insert("overview_showcase".into(), "0".into());
    let again = Session::<Overview>::open(env, &Vec::new());
    assert!(!again.model().showcase_open);
}

/// The web's dashboard templates: the AEC and alternative layouts' columns
/// and diagrams, their diagram sets, the choice kept.
#[test]
fn the_layouts() {
    let (_, mut s) = overview();
    select(&mut s, "sample:road-luminaire");
    let keys = |s: &Session<Overview>| -> Vec<String> {
        table(s).columns.iter().map(|c| c.key.clone()).collect()
    };
    assert_eq!(
        keys(&s),
        ["name", "cct", "power", "lumens", "lor", "bug", "cri", "beam"]
    );
    s.dispatch(UiEvent::change(
        "luminaires/layout",
        crate::ui::Value::Text("aec".into()),
    ));
    assert_eq!(s.model().layout, Layout::Aec);
    assert_eq!(
        keys(&s),
        ["name", "optics", "cct", "power", "lumens", "bug", "cri"]
    );
    assert!(s
        .take_effects()
        .iter()
        .any(|e| matches!(e, Effect::Store { key, value } if key == LAYOUT_KEY && value.as_deref() == Some("aec"))));
    for id in ["iso-view", "polar", "isolux-bands", "bug"] {
        let id = format!("luminaires/{id}/card/diagram");
        assert!(s.table().get(&id).is_some(), "{id}");
    }
    // the road luminaire's beam in words
    let road = table(&s)
        .rows
        .into_iter()
        .find(|r| r.key == "sample:road-luminaire")
        .unwrap();
    assert!(
        ["Narrow", "Medium", "Wide", "Very wide", "V. Wide", "–"].contains(&road.cells[1].as_str()),
        "{}",
        road.cells[1]
    );
    // the beam angles side by side, then the cone
    s.dispatch(UiEvent::change(
        "luminaires/diagram_set",
        crate::ui::Value::Text("beam".into()),
    ));
    for id in ["beam", "beam-2"] {
        let id = format!("luminaires/{id}/card/diagram");
        assert!(s.table().get(&id).is_some(), "{id}");
    }
    s.dispatch(UiEvent::change(
        "luminaires/diagram_set",
        crate::ui::Value::Text("cone".into()),
    ));
    assert!(s.table().get("luminaires/cone/card/diagram").is_some());
    assert!(s.table().get("luminaires/beam/card/diagram").is_none());
    // the alternative layout from a link, the number of lamps
    let app = AppCtx::new();
    let link = vec![("template".to_string(), "alternative".to_string())];
    let s2 = Session::<Overview>::open(Env::new("en").in_app(&app), &link);
    assert_eq!(s2.model().layout, Layout::Alternative);
    assert!(keys(&s2).contains(&"modules".to_string()));
    // a diagram's own page
    s.dispatch(UiEvent::press("luminaires/cone/open"));
    assert!(s.take_effects().iter().any(|e| matches!(
        e,
        Effect::Navigate { route, link } if route == "diagrams"
            && link.iter().any(|(k, v)| k == "diagram" && v == "cone")
    )));
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

/// The luminaire picked compared with another; a luminaire of the user's
/// project taken out of it, then all of them.
#[test]
fn compared_and_removed() {
    let (app, mut s) = overview();
    select(&mut s, "sample:road-luminaire");
    s.dispatch(UiEvent::new(
        "luminaires/compare_with",
        EventKind::Press {
            item: "sample:projector".into(),
        },
    ));
    assert_eq!(app.other().unwrap().name, "projector.ldt");
    assert!(s
        .take_effects()
        .iter()
        .any(|e| matches!(e, Effect::Navigate { route, .. } if route == "compare")));
    // a project of the user's own with two luminaires
    let id = app.update(|a| a.projects.create("Office"));
    app.choose_project(&id);
    for name in ["road-luminaire", "projector"] {
        let text = crate::screens::luminaire::SAMPLES
            .iter()
            .find(|x| x.0 == name)
            .unwrap()
            .3;
        let file = format!("{name}.ldt");
        app.update(|a| {
            a.projects.add_to(
                &id,
                crate::projects::item_of(
                    &file,
                    text.as_bytes(),
                    crate::project::ItemKind::Luminaire,
                ),
            )
        });
    }
    s.poll();
    let rows = table(&s).rows;
    assert_eq!(rows.len(), 2);
    let first = rows[0].key.clone();
    select(&mut s, &first);
    assert!(s.table().get("luminaires/remove").is_some());
    s.dispatch(UiEvent::press("luminaires/remove"));
    s.poll();
    assert_eq!(table(&s).rows.len(), 1);
    s.dispatch(UiEvent::press("luminaires/clear"));
    s.poll();
    assert!(table(&s).rows.is_empty());
    // the Demo: nothing to take out
    app.choose_project(crate::project::DEMO_ID);
    s.poll();
    assert!(s.table().get("luminaires/clear").is_none());
}

/// The project bar (the Demo's note, a new project of the user's, renamed,
/// the Demo chosen again) and two sensors compared from their cards.
#[test]
fn the_project_bar_and_a_sensor_pair() {
    use crate::ui::Value;
    let (app, mut s) = overview();
    assert!(s.table().get("luminaires/project").is_some());
    assert!(s.table().get("luminaires/project_note").is_some());
    s.dispatch(UiEvent::press("luminaires/new_project"));
    let id = app.read(|a| a.projects.current_id().to_string());
    assert_ne!(id, crate::project::DEMO_ID);
    s.dispatch(UiEvent::change(
        "luminaires/project_name",
        Value::Text("Office".into()),
    ));
    assert_eq!(
        app.read(|a| a.projects.current().unwrap().name.clone()),
        "Office"
    );
    s.dispatch(UiEvent::change(
        "luminaires/project",
        Value::Text(crate::project::DEMO_ID.into()),
    ));
    assert_eq!(
        app.read(|a| a.projects.current_id().to_string()),
        crate::project::DEMO_ID
    );
    // the demo sensors, two of them compared from a card's menu
    s.dispatch(UiEvent::press("sensors/demo"));
    s.poll();
    let names: Vec<String> = app.read(|a| a.sensors.iter().map(|x| x.name.clone()).collect());
    assert!(names.len() >= 2, "{names:?}");
    s.take_effects();
    s.dispatch(UiEvent::change(
        "sensors/pair_a",
        Value::Text(names[2].clone()),
    ));
    s.dispatch(UiEvent::change(
        "sensors/pair_b",
        Value::Text(names[1].clone()),
    ));
    s.dispatch(UiEvent::press("sensors/compare"));
    let link = vec![
        ("a".to_string(), names[2].clone()),
        ("b".to_string(), names[1].clone()),
    ];
    assert!(s.take_effects().iter().any(
        |e| matches!(e, Effect::Navigate { route, link: l } if route == "sensor-compare" && *l == link)
    ));
    let c = Session::<crate::screens::sensor_compare::SensorCompare>::open(
        Env::new("en").in_app(&app),
        &link,
    );
    assert_eq!(c.model().a.as_deref(), Some(names[2].as_str()));
    assert_eq!(c.model().b.as_deref(), Some(names[1].as_str()));
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}
