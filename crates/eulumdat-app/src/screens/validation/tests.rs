//! The validation screen: a sound luminaire passes, a broken one is listed
//! with its codes, in the user's language; it follows the app's luminaire.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::Kind;
use crate::ui::Session;

fn open(app: &AppCtx, lang: &str) -> Session<Validation> {
    let mut env = Env::new(lang);
    env.app = app.clone();
    Session::open(env, &Vec::new())
}

fn table(s: &Session<Validation>, id: &str) -> Vec<(String, String, Tone)> {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t
            .rows
            .iter()
            .map(|r| (r.cells[0].clone(), r.cells[1].clone(), r.tone))
            .collect(),
        _ => panic!("{id} is a table"),
    }
}

#[test]
fn without_a_luminaire_there_is_nothing_to_check() {
    let app = AppCtx::new();
    let s = open(&app, "en");
    assert!(s.table().get("empty").is_some() && s.table().get("schemas").is_none());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_sound_luminaire_and_a_broken_one() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = open(&app, "en");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let sound = s.model().findings().unwrap().clone();
    assert_eq!(sound.counts().0, 0, "{:?}", sound.ldt);
    assert_eq!(sound.s001(), Verdict::Valid);
    // the cards say how each schema's check came out
    assert!(
        matches!(&s.table().get("schemas/s001").unwrap().kind, Kind::Value(v) if v.text.starts_with('✓'))
    );
    // broken: a negative dimension and no lamp flux
    app.edit_ldt(|ldt| {
        ldt.length = -5.0;
        for lamp in &mut ldt.lamp_sets {
            lamp.total_luminous_flux = 0.0;
        }
    });
    s.poll();
    let broken = s.model().findings().unwrap().clone();
    assert!(broken.ldt.len() > sound.ldt.len(), "{:?}", broken.ldt);
    let listed = table(&s, "ldt/list");
    assert_eq!(listed.len(), broken.ldt.len());
    // errors first, each row in its tone, with its code
    assert!(listed
        .iter()
        .all(|(code, message, _)| !code.is_empty() && !message.is_empty()));
    let (errors, warnings) = broken.counts();
    assert_eq!(listed.iter().filter(|r| r.2 == Tone::Error).count(), errors);
    assert_eq!(
        listed.iter().filter(|r| r.2 == Tone::Warning).count(),
        warnings
    );
    let facts = &s.table().get("ldt").unwrap().facts;
    assert_eq!(facts["errors"], errors.to_string());
    assert_eq!(facts["warnings"], warnings.to_string());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn findings_are_said_in_the_users_language() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    app.edit_ldt(|ldt| ldt.length = -5.0);
    let english = table(&open(&app, "en"), "ldt/list");
    let mut s = open(&app, "de");
    let german = table(&s, "ldt/list");
    assert_eq!(english.len(), german.len());
    // the same codes, other words
    assert_eq!(
        english.iter().map(|r| &r.0).collect::<Vec<_>>(),
        german.iter().map(|r| &r.0).collect::<Vec<_>>()
    );
    assert_ne!(english[0].1, german[0].1);
    // another language while it is open: checked again
    s.set_env({
        let mut env = Env::new("en");
        env.app = app.clone();
        env
    });
    assert_eq!(table(&s, "ldt/list"), english);
}

#[test]
fn a_host_brings_its_own_luminaire() {
    let app = AppCtx::new();
    let mut s = Session::with_model(
        {
            let mut env = Env::new("en");
            env.app = app.clone();
            env
        },
        Validation::hosted(),
    );
    assert!(s.table().get("empty").is_some());
    s.update(|m, _| m.show(Some(sample("projector").unwrap().ldt)));
    assert!(s.table().get("schemas").is_some());
    assert!(matches!(&s.table().get("root").unwrap().kind, Kind::Screen(p) if p.title.is_empty()));
}
