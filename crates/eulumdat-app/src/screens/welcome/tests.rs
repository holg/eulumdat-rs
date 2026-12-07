//! The welcome page: the landing page's texts in every language, the
//! switch kept, and where its links go (a screen of the app with its
//! example's luminaire, or the website).

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::ui::node::Kind;
use crate::ui::{Session, UiEvent, Value};

fn page(lang: &str) -> (AppCtx, Session<Welcome>) {
    let app = AppCtx::new();
    let s = Session::open(Env::new(lang).in_app(&app), &Vec::new());
    (app, s)
}

fn text(s: &Session<Welcome>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Label(l) => l.text.clone(),
        Kind::Button(b) => b.title.clone(),
        _ => panic!("{id}: no text"),
    }
}

#[test]
fn every_language_has_the_page() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let (_, s) = page(lang);
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
        // the title without "in your browser"
        let title = text(&s, "hero/title");
        assert!(!title.is_empty(), "{lang}");
        let full = Words::of(lang).get("h1");
        assert!(title.len() < full.len(), "{lang}: {title} / {full}");
        for id in [
            "hero/lead",
            "views/sub",
            "lab/sub",
            "colour/sub",
            "sensors/sub",
            "emergency/sub",
        ] {
            assert!(!text(&s, id).is_empty(), "{lang}: {id}");
        }
        // no markup left in the texts
        let lead = text(&s, "hero/lead");
        assert!(
            !lead.contains('<') && !lead.contains("&amp;"),
            "{lang}: {lead}"
        );
    }
    // the words are the language's own
    assert_ne!(Words::of("de").get("sens_h"), Words::of("en").get("sens_h"));
    assert_eq!(
        first_sentence("See it at work. In your browser."),
        "See it at work."
    );
    assert_eq!(first_sentence("任何灯具。在浏览器中。"), "任何灯具。");
    assert_eq!(first_sentence("One sentence."), "One sentence.");
}

#[test]
fn every_key_the_page_reads_is_written_in_every_language() {
    let en = texts().get("en").expect("English");
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let words = texts().get(lang).expect(lang);
        let missing: Vec<&String> = en.keys().filter(|k| !words.contains_key(*k)).collect();
        assert!(missing.is_empty(), "{lang}: {missing:?}");
    }
}

#[test]
fn the_switch_is_kept() {
    let (_, mut s) = page("en");
    s.dispatch(UiEvent::change("at_start", Value::Bool(false)));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Store {
            key: "welcome_at_start".into(),
            value: Some("0".into())
        }]
    );
    s.dispatch(UiEvent::change("at_start", Value::Bool(true)));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Store {
            key: "welcome_at_start".into(),
            value: None
        }]
    );
    // a page opened with the switch off shows it off
    let app = AppCtx::new();
    let mut env = Env::new("en").in_app(&app);
    env.stored.insert("welcome_at_start".into(), "0".into());
    let s = Session::<Welcome>::open(env, &Vec::new());
    match &s.table().get("at_start").unwrap().kind {
        Kind::Toggle(t) => assert!(!t.value),
        _ => panic!("a toggle"),
    }
}

#[test]
fn its_links_go_to_the_tools() {
    let (app, mut s) = page("en");
    // the colour-quality example: the demo LED, then its card
    s.dispatch(UiEvent::press("colour/open"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "spectral".into(),
            link: vec![("spectralview".into(), "colour-quality".into())],
        }]
    );
    assert_eq!(app.luminaire().unwrap().name, "demo_led_3000k.xml");
    // sensor planning in a classroom
    s.dispatch(UiEvent::press("sensors/planning/open"));
    match s.take_effects().as_slice() {
        [Effect::Navigate { route, link }] => {
            assert_eq!(route, "interior");
            assert!(link.contains(&("sensor".into(), "demo0".into())));
        }
        other => panic!("{other:?}"),
    }
    // the workbench itself
    s.dispatch(UiEvent::press("hero/open"));
    assert!(matches!(
        s.take_effects().as_slice(),
        [Effect::Navigate { route, .. }] if route == "overview" || route == "luminaire"
    ));
    // the Light scene is the shell's own: not offered where it has none
    // (the website is never linked)
    assert!(s.table().get("views/v0/open").is_none());
    let mut env = Env::new("en").in_app(&app);
    env = env.with_caps(&[crate::screens::interior::CAP_LIGHT_SCENE]);
    let mut with_scene = Session::<Welcome>::open(env, &Vec::new());
    with_scene.dispatch(UiEvent::press("views/v0/open"));
    assert_eq!(
        with_scene.take_effects(),
        vec![Effect::Navigate {
            route: "light-scene".into(),
            link: vec![("scene".into(), "street".into())],
        }]
    );
    // a sister site
    s.dispatch(UiEvent::press("family/eco_gldf/site"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::OpenUrl {
            url: "https://gldf.icu".into()
        }]
    );
    // a link inside a text becomes a button under it (the samples' links
    // are the Light scene's)
    assert!(with_scene.table().get("views/samples_links").is_some());
    assert!(s.table().get("views/samples_links").is_none());
}

#[test]
fn pictures_only_with_the_feature() {
    let (_, s) = page("en");
    let picture = s.table().get("hero/picture");
    if cfg!(feature = "welcome-pictures") {
        let node = picture.expect("the hero's picture");
        assert!(matches!(node.kind, Kind::Graphic(_)));
        match s.resource("hero/picture") {
            Some(Resource::Bytes { mime, bytes }) => {
                assert_eq!(mime, "image/jpeg");
                assert!(bytes.len() > 10_000);
            }
            _ => panic!("the picture's bytes"),
        }
        assert!(s.table().get("colour/picture").is_some());
    } else {
        assert!(picture.is_none());
        assert!(s.table().get("hero/caption").is_none());
    }
}

/// Every button of the page, pressed in every language, with and without
/// the shell's own Light scene: nothing opens the web app's site.
#[test]
fn no_link_leaves_for_the_website() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        for caps in [&[][..], &[crate::screens::interior::CAP_LIGHT_SCENE][..]] {
            let app = AppCtx::new();
            let env = Env::new(lang).in_app(&app).with_caps(caps);
            let mut s = Session::<Welcome>::open(env, &Vec::new());
            let buttons: Vec<String> = s
                .table()
                .nodes
                .iter()
                .filter(|n| matches!(n.kind, Kind::Button(_)))
                .map(|n| n.id.clone())
                .collect();
            assert!(buttons.len() > 10, "{lang}: {}", buttons.len());
            for id in buttons {
                s.dispatch(UiEvent::press(&id));
                for effect in s.take_effects() {
                    if let Effect::OpenUrl { url } = &effect {
                        assert!(
                            !url.starts_with(crate::links::SITE),
                            "{lang} {caps:?}: {id} opens {url}"
                        );
                    }
                }
            }
        }
    }
}
