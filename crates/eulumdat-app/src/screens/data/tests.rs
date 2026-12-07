//! The luminaire's data: every header field changed through the screen is
//! the app's luminaire changed; lamp sets added and removed; the direct
//! ratios computed; the summary; parts as a host's pages.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::Kind;
use crate::ui::{Session, UiEvent, Value};

fn open(app: &AppCtx, link: &[(&str, &str)]) -> Session<LuminaireData> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en").in_app(app), &link)
}

fn with_sample(id: &str) -> (AppCtx, Session<LuminaireData>) {
    let app = AppCtx::new();
    app.set_luminaire(sample(id).unwrap());
    let s = open(&app, &[]);
    (app, s)
}

/// What a value node says.
fn value(s: &Session<LuminaireData>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Value(p) => p.text.clone(),
        other => panic!("{id}: {other:?}"),
    }
}

/// What a number field shows.
fn number(s: &Session<LuminaireData>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Number(p) => p.text.clone(),
        other => panic!("{id}: {other:?}"),
    }
}

fn text(s: &mut Session<LuminaireData>, id: &str, typed: &str) {
    s.dispatch(UiEvent::change(id, Value::Text(typed.into())));
}

#[test]
fn without_a_luminaire_it_says_so() {
    let app = AppCtx::new();
    let mut s = open(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("empty").is_some() && s.table().get("general").is_none());
    app.set_luminaire(sample("road-luminaire").unwrap());
    s.poll();
    assert!(s.table().get("empty").is_none());
    assert!(s.table().get("general/identification").is_some());
}

#[test]
fn every_part_is_there_in_every_language() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    for lang in ["en", "de", "zh", "ru", "fr"] {
        let s: Session<LuminaireData> = Session::open(Env::new(lang).in_app(&app), &Vec::new());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        for part in Part::ALL {
            let node = s
                .table()
                .get(part.id())
                .unwrap_or_else(|| panic!("{lang} {part:?}"));
            assert!(matches!(node.kind, Kind::Section(_)));
            assert!(!node.label.is_empty(), "{lang} {part:?}");
        }
        for id in [
            "general/identification",
            "general/type",
            "general/symmetry",
            "general/c_planes",
            "general/name",
            "dimensions/length",
            "dimensions/hc270",
            "dimensions/tilt",
            "lamps/set",
            "lamps/flux",
            "lamps/rendering",
            "direct-ratios/k0",
            "direct-ratios/k9",
            "direct-ratios/calculate",
            "summary/flux",
            "summary/beam",
            "summary/bug",
            "summary/ugr_cross",
        ] {
            assert!(s.table().get(id).is_some(), "{lang} {id}");
        }
    }
}

#[test]
fn a_header_field_changed_is_the_apps_luminaire_changed() {
    let (app, mut s) = with_sample("road-luminaire");
    let before = app.ldt().1;
    text(&mut s, "general/name", "Road Runner 2");
    let (ldt, rev) = app.ldt();
    let ldt = ldt.unwrap();
    assert_eq!(
        (ldt.luminaire_name.as_str(), rev),
        ("Road Runner 2", before + 1)
    );
    // the screen shows the app's luminaire, the very one
    assert!(Arc::ptr_eq(s.model().luminaire().unwrap(), &ldt));
    // the same text again changes nothing
    text(&mut s, "general/name", "Road Runner 2");
    assert_eq!(app.ldt().1, before + 1);
    // a line holds 80 characters: the rest is not taken
    text(&mut s, "general/identification", &"x".repeat(120));
    assert_eq!(app.ldt().0.unwrap().identification.chars().count(), 80);
    // the kind of file
    s.dispatch(UiEvent::change("general/symmetry", Value::Text("0".into())));
    assert_eq!(app.ldt().0.unwrap().symmetry, Symmetry::None);
    s.dispatch(UiEvent::change("general/type", Value::Text("2".into())));
    assert_eq!(app.ldt().0.unwrap().type_indicator, TypeIndicator::Linear);
    // what is no kind is not taken
    s.dispatch(UiEvent::change("general/type", Value::Text("9".into())));
    assert_eq!(app.ldt().0.unwrap().type_indicator, TypeIndicator::Linear);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn sizes_in_the_users_unit() {
    let (app, mut s) = with_sample("road-luminaire");
    s.dispatch(UiEvent::change("dimensions/length", Value::Num(640.0)));
    assert_eq!(app.ldt().0.unwrap().length, 640.0);
    assert_eq!(number(&s, "dimensions/length"), "640");
    // typed with a decimal comma
    text(&mut s, "dimensions/hc0", "12,5");
    assert_eq!(app.ldt().0.unwrap().height_c0, 12.5);
    // inches: shown and taken in the user's unit, kept in mm
    app.update(|a| a.units = UnitSystem::Imperial);
    s.poll();
    let shown: f64 = number(&s, "dimensions/length").parse().unwrap();
    assert!((shown - 640.0 / 25.4).abs() < 0.06, "{shown}");
    s.dispatch(UiEvent::change("dimensions/width", Value::Num(10.0)));
    assert!((app.ldt().0.unwrap().width - 254.0).abs() < 1e-6);
    // the optical values are plain numbers
    s.dispatch(UiEvent::change("dimensions/lor", Value::Num(84.5)));
    assert_eq!(app.ldt().0.unwrap().light_output_ratio, 84.5);
}

#[test]
fn lamp_sets_added_changed_and_removed() {
    let (app, mut s) = with_sample("road-luminaire");
    let sets = |app: &AppCtx| app.ldt().0.unwrap().lamp_sets.clone();
    assert_eq!(sets(&app).len(), 1);
    assert!(
        s.table().get("lamps/remove").is_none(),
        "the only set stays"
    );
    s.dispatch(UiEvent::press("lamps/add"));
    assert_eq!(sets(&app).len(), 2);
    // the new set is the one shown, here and for every tool
    assert_eq!(s.model().lamp_set, 1);
    assert_eq!(app.luminaire().unwrap().lamp_set, 1);
    assert_eq!(number(&s, "lamps/flux"), "1000");
    s.dispatch(UiEvent::change("lamps/flux", Value::Num(2500.0)));
    text(&mut s, "lamps/lamp_type", "LED module");
    s.dispatch(UiEvent::change("lamps/count", Value::Num(-1.0)));
    let set = sets(&app)[1].clone();
    assert_eq!(
        (
            set.total_luminous_flux,
            set.lamp_type.as_str(),
            set.num_lamps
        ),
        (2500.0, "LED module", -1)
    );
    // the first set is as it was
    assert_eq!(
        sets(&app)[0],
        sample("road-luminaire").unwrap().ldt.lamp_sets[0]
    );
    // back to the first, and the second removed
    s.dispatch(UiEvent::change("lamps/set", Value::Text("0".into())));
    assert_eq!(app.luminaire().unwrap().lamp_set, 0);
    s.dispatch(UiEvent::change("lamps/set", Value::Text("1".into())));
    assert!(s.table().get("lamps/remove").is_some());
    s.dispatch(UiEvent::press("lamps/remove"));
    assert_eq!(sets(&app).len(), 1);
    assert_eq!(
        (s.model().lamp_set, app.luminaire().unwrap().lamp_set),
        (0, 0)
    );
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // a link names the set to show: held to the sets there are
    let s = open(&app, &[("lampset", "3")]);
    assert_eq!(s.model().lamp_set, 0);
    s_with_two(&app);
}

/// A link's lamp set is the app's (every tool looks at the same).
fn s_with_two(app: &AppCtx) {
    app.edit_ldt(|l| l.lamp_sets.push(l.lamp_sets[0].clone()));
    let s = open(app, &[("lampset", "2")]);
    assert_eq!(s.model().lamp_set, 1);
    assert_eq!(app.luminaire().unwrap().lamp_set, 1);
    assert_eq!(s.link(), vec![("lampset".to_string(), "2".to_string())]);
}

#[test]
fn direct_ratios_typed_and_computed() {
    let (app, mut s) = with_sample("road-luminaire");
    s.dispatch(UiEvent::change("direct-ratios/k2", Value::Num(0.5)));
    assert_eq!(app.ldt().0.unwrap().direct_ratios[2], 0.5);
    assert_eq!(number(&s, "direct-ratios/k2"), "0.500");
    // held to 0–1
    s.dispatch(UiEvent::change("direct-ratios/k3", Value::Num(7.0)));
    assert_eq!(app.ldt().0.unwrap().direct_ratios[3], 1.0);
    // computed from the light distribution: what the core says
    s.dispatch(UiEvent::press("direct-ratios/calculate"));
    let ldt = app.ldt().0.unwrap();
    let computed = PhotometricCalculations::calculate_direct_ratios(&ldt, "1.00");
    assert_eq!(&ldt.direct_ratios[..], &computed[..]);
    assert!(ldt.direct_ratios.iter().all(|r| (0.0..=1.0).contains(r)));
}

#[test]
fn the_summary_is_what_the_core_computes() {
    let (app, s) = with_sample("road-luminaire");
    let ldt = app.ldt().0.unwrap();
    let c = s.model().computed().expect("the summary");
    assert_eq!(*c, Computed::of(&ldt));
    assert_eq!(value(&s, "summary/flux"), "33200 lm");
    assert_eq!(value(&s, "summary/bug"), "B0 U0 G5");
    assert!(value(&s, "summary/beam").contains("C0–C180"));
    assert!(
        value(&s, "summary/cie_flux_code")
            .split_whitespace()
            .count()
            >= 5
    );
    // (shares of the light that leaves the luminaire)
    let zones: f64 = c.zones.iter().sum();
    assert!((zones - 100.0).abs() < 0.5, "{zones}");
    // computed once per luminaire: the same again after another kind of change
    let mut s = s;
    let before = s.model().computed.as_ref().unwrap().1.clone();
    s.dispatch(UiEvent::change("lamps/set", Value::Text("0".into())));
    assert!(Arc::ptr_eq(
        &before,
        &s.model().computed.as_ref().unwrap().1
    ));
    // and anew for a changed luminaire
    s.dispatch(UiEvent::change("lamps/flux", Value::Num(10_000.0)));
    assert_eq!(value(&s, "summary/flux"), "10000 lm");
    // where numbers are written with a decimal comma
    let mut env = Env::new("de").in_app(&app);
    env.decimal_comma = true;
    let s: Session<LuminaireData> = Session::open(env, &Vec::new());
    assert!(
        value(&s, "summary/lor").contains(','),
        "{}",
        value(&s, "summary/lor")
    );
}

#[test]
fn parts_as_pages_and_a_hosts_own_luminaire() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    // a page of a host with its own navigation: these parts, no sections
    let page = LuminaireData::page(&[Part::General, Part::Summary]);
    let mut s = Session::with_model(Env::new("en").in_app(&app), page);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(matches!(
        s.table().get("general").unwrap().kind,
        Kind::Stack(_)
    ));
    assert!(s.table().get("general/name").is_some() && s.table().get("summary/flux").is_some());
    assert!(s.table().get("dimensions").is_none() && s.table().get("lamps").is_none());
    // the same ids as in the tool by itself, and it is the app's luminaire
    text(&mut s, "general/name", "Page");
    assert_eq!(app.ldt().0.unwrap().luminaire_name, "Page");
    // a page without the summary does not compute it
    let s = Session::with_model(
        Env::new("en").in_app(&app),
        LuminaireData::page(&[Part::Dimensions]),
    );
    assert!(s.model().computed().is_none());
    assert_eq!(
        s.model().link(),
        vec![("part".to_string(), "dimensions".to_string())]
    );

    // a host's own luminaire: a change stays in the model for the host
    let rev = app.ldt().1;
    let mut s = Session::with_model(
        Env::new("en").in_app(&app),
        LuminaireData::hosted(&[Part::General]),
    );
    assert!(s.table().get("empty").is_some());
    let own = sample("projector").unwrap().ldt;
    s.update(|m, _| m.show(Some(own.clone())));
    text(&mut s, "general/name", "Host's");
    assert_eq!(s.model().luminaire().unwrap().luminaire_name, "Host's");
    assert!(!Arc::ptr_eq(s.model().luminaire().unwrap(), &own));
    assert_eq!(app.ldt().1, rev, "the app's luminaire is not touched");
    assert_ne!(app.ldt().0.unwrap().luminaire_name, "Host's");
}

#[test]
fn opened_by_a_link() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let s = open(&app, &[("part", "lamps")]);
    assert_eq!(s.model().parts, vec![Part::LampSets]);
    assert!(s.table().get("lamps/flux").is_some() && s.table().get("general").is_none());
    assert_eq!(s.link(), vec![("part".to_string(), "lamps".to_string())]);
    let s = open(&app, &[("part", "nothing")]);
    assert!(s.model().parts.is_empty());
}
