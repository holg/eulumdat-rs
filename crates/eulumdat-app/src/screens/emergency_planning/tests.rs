//! The emergency planning fragments driven like a renderer drives them:
//! the landing page's office, a route and points by taps on the plan, a
//! standard with places, the room's own luminaires, the planning by
//! itself, the results and the floor's legend.

use crate::app::CandelabraExt;
use eulumdat::emergency::EmphasisKind;

use super::*;
use crate::app::AppCtx;
use crate::screens::luminaire::sample;
use crate::ui::node::{ChoiceProps, Kind, TableProps};
use crate::ui::{Session, UiEvent, Value};

/// The landing page's office: an L of 20 × 15 m, 3 m high.
fn l_office() -> EmSite {
    EmSite {
        length: 20.0,
        width: 15.0,
        height: 3.0,
        outline: Arc::new(vec![
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 7.5),
            (10.0, 7.5),
            (10.0, 15.0),
            (0.0, 15.0),
        ]),
        luminaires: Arc::default(),
    }
}

/// The emergency keys of the landing page's link.
const LANDING: &str = "em=1&eml=route&emstd=en1838&emr=19.5,3.75;5,3.75;5,14.5~2&emp=fe:15,7.4,270_fa:0.1,10,0_ex:20,3.75,180_ex:5,15,270";

fn settings(link: &str) -> EmSettings {
    let mut s = EmSettings::new("en1838-2024");
    s.take_link(|key| {
        link.split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
    });
    s
}

fn hosted(settings: EmSettings, site: EmSite) -> Session<EmergencyPlanning> {
    let mut model = EmergencyPlanning::hosted(settings);
    model.site = Some(site);
    Session::with_model(Env::new("en"), model)
}

fn has<S: Screen>(s: &Session<S>, id: &str) -> bool {
    s.table().get(id).is_some()
}

fn fact<S: Screen>(s: &Session<S>, id: &str, key: &str) -> String {
    s.table()
        .get(id)
        .unwrap_or_else(|| panic!("{id}"))
        .facts
        .get(key)
        .cloned()
        .unwrap_or_default()
}

fn text_of<S: Screen>(s: &Session<S>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Label(l) => l.text.clone(),
        Kind::Notice(n) => n.text.clone(),
        _ => panic!("{id}: no text"),
    }
}

fn options<S: Screen>(s: &Session<S>, id: &str) -> (String, Vec<String>) {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("{id}: a choice"),
    }
}

fn table<S: Screen>(s: &Session<S>, id: &str) -> TableProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("{id}: a table"),
    }
}

fn choose<S: Screen>(s: &mut Session<S>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

fn press<S: Screen>(s: &mut Session<S>, node: &str) {
    s.dispatch(UiEvent::press(node));
}

#[test]
fn the_landing_pages_office_is_planned() {
    let mut s = hosted(settings(LANDING), l_office());
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // 11 luminaires of the demo route optic meet every requirement of EN
    // 1838:2013 (the landing page quotes it)
    let result = s.model().result().expect("a result").clone();
    assert_eq!(result.limits.id, "en1838");
    assert_eq!(result.positions.len(), 11);
    assert!(result.report.pass() && result.has_checks());
    assert_eq!(format!("{:.0}", result.room_area), "225");
    assert_eq!(
        (result.report.routes.len(), result.report.points.len()),
        (1, 4)
    );
    assert_eq!(result.move_key, "route:11");
    let source = s.model().source().expect("the luminaire").clone();
    assert_eq!(source.which, EmLuminaire::DemoRoute);
    assert_eq!((source.height, source.mf), (3.0, 0.8));
    assert!(source.spacing.is_some() && source.flux == source.own_flux);
    for id in [
        "emergency/intro",
        "emergency/enable",
        "emergency/standard",
        "emergency/std_note",
        "emergency/luminaire",
        "emergency/flux",
        "emergency/flux_auto",
        "emergency/height",
        "emergency/mf",
        "emergency/spacing_note",
        "emergency/routes_title",
        "emergency/routes/r0/name",
        "emergency/routes/r0/remove",
        "emergency/width",
        "emergency/draw",
        "emergency/open_area",
        "emergency/open_hint",
        "emergency/points_title",
        "emergency/place",
        "emergency/points/p0/name",
        "emergency/points/p3/remove",
    ] {
        assert!(has(&s, id), "{id}");
    }
    // (EN 1838 has one minimum for every route, and nothing at the end of
    // the duration)
    assert!(!has(&s, "emergency/routes/r0/place") && !has(&s, "emergency/room_place"));
    assert!(!has(&s, "emergency/end_output") && !has(&s, "emergency/pct"));
    assert!(text_of(&s, "emergency/routes/r0/name").contains("25.2"));
    assert!(text_of(&s, "emergency/open_hint").contains("225.0"));
    // every standard on offer, by region
    let (chosen, standards) = options(&s, "emergency/standard");
    assert_eq!(chosen, "en1838");
    assert_eq!(standards.len(), Limits::all().len());
    // the link's keys, as a designer's link has them
    assert_eq!(
        s.model().link_query().as_deref(),
        Some("em=1&eml=route&emstd=en1838&emr=19.50,3.75;5.00,3.75;5.00,14.50~2.00&emp=fe:15.00,7.40,270_fa:0.10,10.00,0_ex:20.00,3.75,180_ex:5.00,15.00,270")
    );
    assert_eq!(settings(&s.model().link_query().unwrap()), s.model().s);
    // a host keeps the settings in its own link
    assert!(s.link().is_empty());

    // a luminaire moved by hand on the designer's plan
    let rev = s.model().rev();
    s.update(|m, _| m.moved(0, 1.0, 1.25));
    let moved = s.model().result().unwrap().clone();
    assert_eq!((moved.positions[0].0, moved.positions[0].1), (1.0, 1.25));
    assert_eq!(moved.moved, 1);
    assert!(s.model().rev() > rev);
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .ends_with("emmove=route:11~0:1.00:1.25"));
    // (the luminaire's spacing was not searched again)
    assert!(Arc::ptr_eq(s.model().source().unwrap(), &source));

    // the floor in the emergency light, only while the plan shows it
    assert!(s.model().floor().is_none());
    let floors = s.model().floor_rev();
    s.update(|m, _| m.s.show = true);
    let (least, most) = s.model().floor().expect("the floor").min_max().unwrap();
    assert!(least > 0.2 && most > least && most < 60.0, "{least} {most}");
    assert!(s.model().floor_rev() > floors);
    assert!(s.model().link_query().unwrap().contains("emview=1"));
    s.update(|m, _| m.s.show = false);
    assert!(s.model().floor().is_none());

    // a weaker luminaire, a lower ceiling, another factor
    s.dispatch(UiEvent::change("emergency/flux", Value::Num(40.0)));
    assert_eq!(s.model().source().unwrap().flux, 40.0);
    assert!(s.model().link_query().unwrap().contains("emflux=40"));
    assert_ne!(s.model().result().unwrap().positions.len(), 11);
    // (nothing typed: the file's own flux again)
    s.dispatch(UiEvent::change("emergency/flux", Value::Num(0.0)));
    assert_eq!(s.model().s.flux, None);
    s.dispatch(UiEvent::change("emergency/height", Value::Num(2.5)));
    assert_eq!(s.model().source().unwrap().height, 2.5);
    s.dispatch(UiEvent::change("emergency/mf", Value::Num(0.1)));
    assert_eq!(s.model().s.mf, 0.3);
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .contains("emh=2.50&emmf=0.30"));
    // the room is no open area: only the route and the points are checked
    s.dispatch(UiEvent::change("emergency/open_area", Value::Bool(false)));
    assert!(s.model().result().unwrap().report.open_areas.is_empty());
    assert!(s.model().link_query().unwrap().contains("emo=0"));

    // planning off: nothing is made, the link has no keys
    s.dispatch(UiEvent::change("emergency/enable", Value::Bool(false)));
    assert!(s.model().result().is_none() && s.model().source().is_none());
    assert_eq!(s.model().link_query(), None);
    assert!(!has(&s, "emergency/standard") && has(&s, "emergency/enable"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_route_and_points_by_taps_on_the_plan() {
    let mut on = EmSettings::new("en1838-2024");
    on.enabled = true;
    let mut s = hosted(on, EmSite::rectangle(10.0, 8.0, 3.0));
    // no tool: a tap is not the planning's
    assert!(!s.model().s.clone().tap(1.0, 1.0, 10.0, 8.0, &[]));
    let tap = |s: &mut Session<EmergencyPlanning>, x: f64, y: f64| {
        let mut took = false;
        s.update(|m, _| took = m.tap(x, y));
        took
    };
    assert!(!tap(&mut s, 1.0, 4.0));

    // an escape route: its points, the last one twice
    press(&mut s, "emergency/draw");
    assert_eq!(s.model().s.tool, EmTool::Route);
    assert!(has(&s, "emergency/route_hint") && has(&s, "emergency/finish"));
    assert!(has(&s, "emergency/cancel") && !has(&s, "emergency/draw"));
    assert!(tap(&mut s, 1.0, 4.0));
    assert!(tap(&mut s, 9.04, 4.0));
    // (off the room: taken and ignored)
    assert!(tap(&mut s, 20.0, 4.0));
    // (a double tap lands twice on the same point)
    assert!(tap(&mut s, 9.0, 4.0));
    assert_eq!(s.model().s.wip, vec![(1.0, 4.0), (9.0, 4.0)]);
    s.update(|m, _| m.double_tap());
    assert_eq!(s.model().s.tool, EmTool::Off);
    assert!(s.model().s.wip.is_empty());
    let routes = s.model().s.routes.clone();
    assert_eq!(routes.len(), 1);
    assert_eq!(
        (routes[0].path.clone(), routes[0].width),
        (vec![(1.0, 4.0), (9.0, 4.0)], 2.0)
    );
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .contains("emr=1.00,4.00;9.00,4.00~2.00"));
    assert_eq!(s.model().result().unwrap().report.routes.len(), 1);
    assert!(text_of(&s, "emergency/routes/r0/name").contains("8.0"));

    // a narrower one; one point is no route
    s.dispatch(UiEvent::change("emergency/width", Value::Num(1.2)));
    press(&mut s, "emergency/draw");
    tap(&mut s, 5.0, 1.0);
    press(&mut s, "emergency/finish");
    assert_eq!(s.model().s.routes.len(), 1);
    press(&mut s, "emergency/draw");
    tap(&mut s, 5.0, 1.0);
    tap(&mut s, 5.0, 7.0);
    press(&mut s, "emergency/finish");
    assert_eq!(s.model().s.routes.len(), 2);
    assert_eq!(s.model().s.routes[1].width, 1.2);
    // given up
    press(&mut s, "emergency/draw");
    tap(&mut s, 2.0, 2.0);
    press(&mut s, "emergency/cancel");
    assert!(s.model().s.wip.is_empty() && s.model().s.tool == EmTool::Off);
    assert_eq!(s.model().s.routes.len(), 2);
    press(&mut s, "emergency/routes/r0/remove");
    assert_eq!(s.model().s.routes.len(), 1);
    assert_eq!(s.model().s.routes[0].width, 1.2);

    // points of emphasis: on the wall they face into the room
    let (tool, kinds) = options(&s, "emergency/place");
    assert_eq!(tool, "off");
    assert_eq!(kinds.len(), 1 + POINT_KINDS.len());
    choose(&mut s, "emergency/place", "fe");
    assert_eq!(s.model().s.tool, EmTool::Point(EmphasisKind::FireEquipment));
    assert!(has(&s, "emergency/point_hint") && has(&s, "emergency/done"));
    assert!(tap(&mut s, 0.0, 4.0));
    // (near the room: on the wall)
    assert!(tap(&mut s, 10.2, 4.0));
    let points = s.model().s.points.clone();
    assert_eq!(points.len(), 2);
    assert_eq!((points[0].x, points[0].y), (0.0, 4.0));
    assert!(points[0].facing.rem_euclid(360.0).abs() < 1e-6);
    assert_eq!(points[1].x, 10.0);
    assert!((points[1].facing.rem_euclid(360.0) - 180.0).abs() < 1e-6);
    // the tool stays until the planner is done
    assert_eq!(options(&s, "emergency/place").0, "fe");
    press(&mut s, "emergency/done");
    assert_eq!(s.model().s.tool, EmTool::Off);
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .contains("emp=fe:0.00,4.00,0_fe:10.00,4.00,180"));
    assert_eq!(s.model().result().unwrap().report.points.len(), 2);
    assert!(text_of(&s, "emergency/points/p1/name").contains("10.0"));
    press(&mut s, "emergency/points/p0/remove");
    assert_eq!(s.model().s.points.len(), 1);
    assert_eq!(s.model().s.points[0].x, 10.0);
    // another tool chosen while a route is drawn: the route is dropped
    press(&mut s, "emergency/draw");
    tap(&mut s, 3.0, 3.0);
    choose(&mut s, "emergency/place", "ex");
    assert!(s.model().s.wip.is_empty());
    assert_eq!(s.model().s.tool, EmTool::Point(EmphasisKind::Exit));
    choose(&mut s, "emergency/place", "off");
    assert_eq!(s.model().s.tool, EmTool::Off);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_standard_with_places_and_one_with_an_end_of_duration() {
    let mut s = hosted(settings(LANDING), l_office());
    // China: what a route and the room are decides their minimum
    choose(&mut s, "emergency/standard", "gb55037");
    assert_eq!(s.model().result().unwrap().limits.id, "gb55037");
    let (place, places) = options(&s, "emergency/routes/r0/place");
    assert_eq!(place, "corridor");
    assert!(places.contains(&"stairs".to_string()));
    assert!(has(&s, "emergency/room_place") && !has(&s, "emergency/open_hint"));
    choose(&mut s, "emergency/routes/r0/place", "stairs");
    assert_eq!(s.model().s.routes[0].place, PlaceCategory::StairsOrRefuge);
    assert!(s.model().link_query().unwrap().contains("~2.00~stairs&"));
    let (room_place, room_places) = options(&s, "emergency/room_place");
    assert_eq!(room_place, "crowded");
    let other = room_places
        .iter()
        .find(|p| *p != "crowded")
        .unwrap()
        .clone();
    choose(&mut s, "emergency/room_place", &other);
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .contains(&format!("emoplace={other}")));
    // a standard that knows no such place: the first it offers
    for id in Limits::all().into_iter().map(|l| l.id) {
        choose(&mut s, "emergency/standard", &id);
        assert_eq!(s.model().s.standard, id);
        let limits = s.model().s.limits();
        if let Some(places) = &limits.places {
            assert!(
                places.route_places.contains(&s.model().s.routes[0].place),
                "{id}"
            );
            assert!(places.area_places.contains(&s.model().s.open_place), "{id}");
        }
        assert!(s.model().result().is_some(), "{id}");
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{id}");
        // values at the end of the rated duration, where a standard has them
        assert_eq!(
            has(&s, "emergency/end_output"),
            limits.end_of_duration.is_some(),
            "{id}"
        );
    }
    choose(&mut s, "emergency/standard", "nfpa101");
    assert!(has(&s, "emergency/end_output_hint"));
    s.dispatch(UiEvent::change("emergency/end_output", Value::Num(60.0)));
    assert_eq!(s.model().s.end_pct, 60.0);
    assert!(s.model().link_query().unwrap().ends_with("emend=60"));
    assert_eq!(
        s.model().result().unwrap().report.settings.end_output_share,
        0.6
    );
    // an id that is none changes nothing
    s.update(|m, _| m.s.set_standard("nowhere"));
    assert_eq!(s.model().s.standard, "nfpa101");
}

#[test]
fn the_rooms_own_luminaires_and_the_loaded_one() {
    let mut on = EmSettings::new("en1838");
    on.enabled = true;
    let mut site = EmSite::rectangle(10.0, 8.0, 3.0);
    site.luminaires = Arc::new(vec![(2.5, 2.0), (7.5, 2.0), (2.5, 6.0), (7.5, 6.0)]);
    let mut s = hosted(on, site);
    let ldt = sample("fluorescent-luminaire").unwrap().ldt;
    // without a luminaire of the designer's there is nothing to light with
    choose(&mut s, "emergency/luminaire", "room");
    assert!(s.model().result().is_none());
    assert!(has(&s, "emergency/pct") && !has(&s, "emergency/flux"));
    s.update(|m, _| m.loaded = Some(ldt.clone()));
    // the room's luminaires at a tenth of their flux, where they hang
    let result = s.model().result().expect("a result").clone();
    assert_eq!(result.source.which, EmLuminaire::Room);
    assert_eq!(
        result.positions,
        vec![
            (2.5, 2.0, 0.0),
            (7.5, 2.0, 0.0),
            (2.5, 6.0, 0.0),
            (7.5, 6.0, 0.0)
        ]
    );
    assert!((result.source.flux - 0.1 * result.source.own_flux).abs() < 1e-9);
    assert!(result.source.spacing.is_none() && !has(&s, "emergency/spacing_note"));
    assert_eq!(result.move_key, "room:4");
    s.dispatch(UiEvent::change("emergency/pct", Value::Num(50.0)));
    let half = s.model().result().unwrap().clone();
    assert!((half.source.flux - 0.5 * half.source.own_flux).abs() < 1e-9);
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .contains("eml=room&emstd=en1838&empct=50"));
    // the room's luminaires moved: the emergency light moves with them
    s.update(|m, _| {
        let site = m.site.as_mut().unwrap();
        site.luminaires = Arc::new(vec![(5.0, 4.0)]);
    });
    assert_eq!(s.model().result().unwrap().positions, vec![(5.0, 4.0, 0.0)]);

    // the loaded luminaire as an emergency luminaire, laid out for the room
    choose(&mut s, "emergency/luminaire", "loaded");
    let loaded = s.model().result().expect("a result").clone();
    assert_eq!(loaded.source.which, EmLuminaire::Loaded);
    assert!(Arc::ptr_eq(&loaded.source.ldt, &ldt));
    assert!(loaded.source.spacing.is_some() && !loaded.positions.is_empty());
    assert!(has(&s, "emergency/flux") && has(&s, "emergency/spacing_note"));
    let (_, luminaires) = options(&s, "emergency/luminaire");
    assert_eq!(luminaires, ["route", "open", "loaded", "room"]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn by_itself_it_plans_a_links_room_with_the_apps_luminaire() {
    let app = AppCtx::new();
    let link: LinkPairs = [("l", "10"), ("w", "8"), ("h", "3"), ("em", "1")]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .to_vec();
    let mut s: Session<EmergencyPlanning> = Session::open(Env::new("en").in_app(&app), &link);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let site = s.model().site.clone().unwrap();
    assert_eq!((site.length, site.width, site.height), (10.0, 8.0, 3.0));
    assert_eq!(site.area(), 80.0);
    // the demo optic over the room as an open area (80 m² > 60 m²)
    let result = s.model().result().expect("a result").clone();
    assert!(!result.positions.is_empty());
    assert_eq!(result.report.open_areas.len(), 1);
    assert!(s.link().contains(&("em".to_string(), "1".to_string())));
    assert!(s.link().iter().any(|(k, _)| k == "emstd"));
    // the app's luminaire is "the loaded luminaire", and hangs in the room
    assert!(s.model().loaded.is_none());
    app.set_luminaire(sample("fluorescent-luminaire").unwrap());
    s.poll();
    assert!(s.model().loaded.is_some());
    assert!(!s.model().site.as_ref().unwrap().luminaires.is_empty());
    choose(&mut s, "emergency/luminaire", "room");
    assert_eq!(
        s.model().result().unwrap().positions.len(),
        s.model().site.as_ref().unwrap().luminaires.len()
    );
    // a language's own standard, every language's words
    for (lang, standard) in [
        ("en", "en1838-2024"),
        ("de", "en1838-2024"),
        ("fr", "en1838-2024"),
        ("es", "en1838-2024"),
        ("it", "en1838-2024"),
        ("ru", "sp52"),
        ("pt-BR", "nbr10898"),
        ("zh", "gb55037"),
    ] {
        let s: Session<EmergencyPlanning> = Session::open(Env::new(lang).in_app(&app), &link);
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert_eq!(s.model().s.standard, standard, "{lang}");
        assert!(has(&s, "emergency/spacing_note"), "{lang}");
    }
}

#[test]
fn the_results_of_a_plan_and_the_floors_legend() {
    let mut planning = hosted(settings(LANDING), l_office());
    let results = |planning: &Session<EmergencyPlanning>, lang: &str| {
        Session::with_model(
            Env::new(lang),
            EmergencyResults {
                part: Part::Checks,
                result: planning.model().result().cloned(),
                floor: None,
            },
        )
    };
    let s = results(&planning, "en");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let locale = eulumdat_i18n::Locale::for_code("en");
    let t = &locale.zonal_designer.emergency;
    assert!(text_of(&s, "emergency/title").ends_with("EN 1838:2013"));
    assert_eq!(text_of(&s, "emergency/verdict"), t.pass);
    assert_eq!(s.table().get("emergency/verdict").unwrap().tone, Tone::Good);
    assert!(text_of(&s, "emergency/summary").contains("11"));
    // a row per check of the standard: what, value, required, the mark
    let report = planning.model().result().unwrap().report.clone();
    let checks = table(&s, "emergency/checks");
    assert_eq!(checks.columns.len(), 4);
    assert_eq!(checks.rows.len(), report.checks.len());
    assert!(checks.rows.len() >= 8);
    assert!(checks.rows.iter().all(|r| r.tone == Tone::Normal));
    assert!(checks.rows.iter().any(|r| r.cells[3] == "✓"));
    assert!(checks.rows[0].cells[1].ends_with(" lx") && checks.rows[0].cells[2].starts_with('≥'));
    for (key, value) in [
        ("standard", "en1838"),
        ("luminaires", "11"),
        ("failed", "0"),
        ("pass", "true"),
    ] {
        assert_eq!(fact(&s, "emergency/checks", key), value, "{key}");
    }
    assert!(has(&s, "emergency/std_note") && has(&s, "emergency/method"));
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s = results(&planning, lang);
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert_eq!(
            table(&s, "emergency/checks").rows.len(),
            report.checks.len()
        );
    }

    // too little light: the rows that fail, the verdict
    planning.dispatch(UiEvent::change("emergency/flux", Value::Num(3.0)));
    let weak = results(&planning, "en");
    assert_eq!(text_of(&weak, "emergency/verdict"), t.fail);
    assert_eq!(
        weak.table().get("emergency/verdict").unwrap().tone,
        Tone::Error
    );
    let failed: usize = fact(&weak, "emergency/checks", "failed").parse().unwrap();
    assert!(failed > 0);
    assert_eq!(fact(&weak, "emergency/checks", "pass"), "false");
    let rows = table(&weak, "emergency/checks").rows;
    assert_eq!(
        rows.iter().filter(|r| r.tone == Tone::Error).count(),
        failed
    );
    assert!(rows
        .iter()
        .all(|r| (r.tone == Tone::Error) == (r.cells[3] == "✗")));
    planning.dispatch(UiEvent::change("emergency/flux", Value::Num(0.0)));

    // nothing to check: said so
    let mut bare = EmSettings::new("en1838");
    bare.enabled = true;
    bare.open_area = false;
    let nothing = results(&hosted(bare, EmSite::rectangle(6.0, 5.0, 3.0)), "en");
    assert_eq!(text_of(&nothing, "emergency/verdict"), t.nothing);

    // the legend of the floor in the emergency light
    let legend = |floor: Option<(f64, f64)>| {
        Session::with_model(
            Env::new("en"),
            EmergencyResults {
                part: Part::Legend,
                result: planning.model().result().cloned(),
                floor,
            },
        )
    };
    let shown = legend(Some((0.61, 7.25)));
    assert_eq!(shown.table().problems(), Vec::<String>::new());
    assert!(!has(&shown, "emergency/checks"));
    match shown.resource("floor/bands") {
        Some(Resource::Text { mime, text }) => {
            assert_eq!(mime, "image/svg+xml");
            assert!(text.contains("≥ 5 lx") && text.contains("&lt; 0.5"));
        }
        _ => panic!("the legend"),
    }
    let range = text_of(&shown, "floor/range");
    assert!(range.contains("0.61") && range.contains("7.2") && range.contains("0.80"));
    // (the normal luminaires are off: said, unless they are the emergency
    // lighting)
    assert!(range.ends_with(&t.lum_off));
    assert_eq!(fact(&shown, "floor", "min"), "0.610");
    // the plan does not show the floor: no legend
    let hidden = legend(None);
    assert!(!has(&hidden, "floor/bands"));
    // without a result there is nothing to show
    let empty = Session::with_model(Env::new("en"), EmergencyResults::default());
    assert_eq!(empty.table().problems(), Vec::<String>::new());
    assert!(!has(&empty, "emergency/checks"));
}
