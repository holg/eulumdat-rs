//! The PPFD screen: the core's estimate for the app's luminaire, the height
//! the distances go up to, the picture as a file, a host's page.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::{GraphicProps, Kind};
use crate::ui::{Session, UiEvent, Value};

fn open(app: &AppCtx, link: &[(&str, &str)]) -> Session<Ppfd> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en").in_app(app), &link)
}

fn picture(s: &Session<Ppfd>) -> GraphicProps {
    match &s.table().get("diagram").expect("the picture").kind {
        Kind::Graphic(p) => p.clone(),
        _ => panic!("a graphic"),
    }
}

fn svg(s: &Session<Ppfd>, id: &str) -> String {
    match s.resource(id) {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("{id}: {other:?}"),
    }
}

fn rows(s: &Session<Ppfd>) -> Vec<Vec<String>> {
    match &s.table().get("levels").expect("the table").kind {
        Kind::Table(t) => t.rows.iter().map(|r| r.cells.clone()).collect(),
        _ => panic!("a table"),
    }
}

#[test]
fn the_cores_estimate_for_the_apps_luminaire() {
    let app = AppCtx::new();
    let mut s = open(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("empty").is_some());
    app.set_luminaire(sample("demo-led-3000k").unwrap());
    s.poll();
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let doc = app.luminaire().unwrap().doc;
    let core = GreenhouseDiagram::from_atla_with_height(&doc, 2.0);
    // the picture and the numbers are the core's
    assert_eq!(
        svg(&s, &picture(&s).base.unwrap().id),
        core.to_svg(600.0, 450.0, &GreenhouseTheme::light())
    );
    let levels = rows(&s);
    assert_eq!(levels.len(), core.ppfd_levels.len());
    assert_eq!(
        levels[0][0],
        format!("{:.2}", core.ppfd_levels[0].distance_m)
    );
    assert_eq!(levels[0][1], format!("{:.0}", core.ppfd_levels[0].ppfd));
    assert!(
        matches!(&s.table().get("ppf").unwrap().kind, Kind::Value(v) if v.text.ends_with("µmol/s"))
    );
    // nearer to the canopy there is more light
    let ppfd: Vec<f64> = core.ppfd_levels.iter().map(|l| l.ppfd).collect();
    assert!(ppfd.windows(2).all(|w| w[0] > w[1]), "{ppfd:?}");
}

#[test]
fn the_height_the_distances_go_up_to() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = open(&app, &[]);
    let before = picture(&s).base.unwrap().rev;
    s.dispatch(UiEvent::change("max_height", Value::Num(4.0)));
    assert_eq!(s.model().max_height, 4.0);
    assert_ne!(picture(&s).base.unwrap().rev, before);
    assert_eq!(rows(&s).last().unwrap()[0], "4.00");
    assert_eq!(s.link(), vec![("maxheight".to_string(), "4".to_string())]);
    // opened by that link
    let again = open(&app, &[("maxheight", "4")]);
    assert_eq!(again.model().max_height, 4.0);
    let wild = open(&app, &[("maxheight", "99")]);
    assert_eq!(wild.model().max_height, 6.0);
    // in feet where the app says so
    app.update(|a| a.units = UnitSystem::Imperial);
    s.poll();
    let feet: f64 = rows(&s).last().unwrap()[0].parse().unwrap();
    assert!((feet - 4.0 / 0.3048).abs() < 0.01, "{feet}");
    s.dispatch(UiEvent::change("max_height", Value::Num(10.0)));
    assert!((s.model().max_height - 3.048).abs() < 1e-9);
}

#[test]
fn the_picture_as_a_file_and_a_hosts_page() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut env = Env::new("de").in_app(&app);
    env.dark = true;
    let mut s: Session<Ppfd> = Session::open(env.clone(), &Vec::new());
    // dark on the screen, on white as a file, in the user's language
    let shown = svg(&s, &picture(&s).base.unwrap().id);
    let file = svg(&s, "file");
    assert!(shown != file && file.contains("#f8fafc") && shown.contains("#1e293b"));
    assert!(file.contains("Gewächshaus"));
    s.dispatch(UiEvent::press("save"));
    assert_eq!(
        s.take_effects(),
        [Effect::SaveFile {
            name: "greenhouse_ppfd.svg".into(),
            mime: "image/svg+xml".into(),
            resource: "file".into()
        }]
    );
    // a page of a host: its menus save the picture
    let page = Session::with_model(env, Ppfd::page());
    assert!(page.table().get("save").is_none() && page.table().get("heading").is_some());
    assert_eq!(svg(&page, "file"), file);
    // a host's own document
    let mut hosted = Session::with_model(Env::new("en").in_app(&app), Ppfd::hosted());
    assert!(hosted.table().get("empty").is_some());
    hosted.update(|m, _| m.show(Some(sample("projector").unwrap().doc)));
    assert!(hosted.table().get("diagram").is_some());
    assert_eq!(hosted.table().problems(), Vec::<String>::new());
}
