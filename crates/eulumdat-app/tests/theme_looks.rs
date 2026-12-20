//! Looks of a site's own in the theme editor (`looks` and `defaults.look`
//! in `candelabra.config.json`). Its own test program: the config is the
//! process's.

use eulumdat_app::config::{self, Config};
use eulumdat_app::screens::theme::{intent, key, Draft, ThemeEditor};
use eulumdat_app::ui::{Effect, Env, Session, UiEvent, Value};

#[test]
fn a_sites_own_look_is_offered_worn_first_and_gone_back_to() {
    let text = r#"{"looks": [{"name": "Ours", "file": "themes/ours.css"}],
                    "defaults": {"look": "Ours"}}"#;
    config::set(Config::parse(text).unwrap());
    assert!(Config::parse(r#"{"defaults": {"look": "Theirs"}}"#).is_err());
    assert!(Config::parse(r#"{"looks": [{"name": "Ours"}]}"#).is_err());

    // a first visit wears it; nothing is kept for that
    let mut s = Session::<ThemeEditor>::open(Env::new("en"), &Vec::new());
    assert!(s.table().problems().is_empty());
    assert_eq!(s.model().draft, Draft::of_look("Ours"));
    assert!(s
        .model()
        .file()
        .contains("@import url(\"themes/ours.css\");"));
    let applied = |s: &mut Session<ThemeEditor>| {
        s.take_effects()
            .into_iter()
            .rev()
            .find_map(|e| match e {
                Effect::Intent { name, arg } if name == intent::APPLY => Some(arg),
                _ => None,
            })
            .expect("the shell is asked")
    };

    // the build's own look can be chosen: that is kept
    s.dispatch(UiEvent::change("preset", Value::Text("usual".into())));
    assert_eq!(s.model().draft, Draft::default());
    let arg = applied(&mut s);
    assert_eq!(
        (arg["css"].as_str(), arg["file"].as_str()),
        (Some(""), Some(""))
    );
    let kept = serde_json::to_string(&s.model().draft).unwrap();
    let mut env = Env::new("en");
    env.stored.insert(key::DRAFT.into(), kept);
    assert_eq!(
        Session::<ThemeEditor>::open(env, &Vec::new()).model().draft,
        Draft::default()
    );

    // the site's look by its chip, and an accent on top of it
    s.dispatch(UiEvent::change("preset", Value::Text("look:Ours".into())));
    assert_eq!(applied(&mut s)["file"], "themes/ours.css");
    s.dispatch(UiEvent::change(
        "colours/accent",
        Value::Text("#0a7d4b".into()),
    ));
    let arg = applied(&mut s);
    assert_eq!(arg["file"], "themes/ours.css");
    assert!(arg["css"].as_str().unwrap().contains("#0a7d4b"));
    // "back to the usual look" is the site's
    s.dispatch(UiEvent::press("file/reset"));
    assert_eq!(s.model().draft, Draft::of_look("Ours"));
    // a built-in look takes the site's off
    s.dispatch(UiEvent::change("preset", Value::Text("forest".into())));
    assert_eq!(applied(&mut s)["file"], "");
}
