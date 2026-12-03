//! The site map's part of the Outdoor designer, driven like a renderer
//! drives it: a site typed and found, the map shown, its style and
//! opacity, the map dragged under the plan, what is kept and linked.

use super::*;
use crate::ui::node::{ChoiceProps, Kind};
use crate::ui::{Effect, Session, UiEvent, Value};

fn has<S: Screen>(s: &Session<S>, id: &str) -> bool {
    s.table().get(id).is_some()
}

fn text_of<S: Screen>(s: &Session<S>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Label(l) => l.text.clone(),
        Kind::Button(b) => b.title.clone(),
        _ => panic!("{id}: no text"),
    }
}

fn stores(effects: &[Effect]) -> Vec<(String, Option<String>)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Store { key, value } => Some((key.clone(), value.clone())),
            _ => None,
        })
        .collect()
}

fn get(link: &'static str) -> impl Fn(&str) -> Option<String> {
    move |key: &str| {
        link.split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
    }
}

#[test]
fn a_links_keys_and_what_was_kept() {
    let mut st = SiteSettings::default();
    assert_eq!(st.link_query(), None);
    assert!(st.map((10.0, 10.0)).is_none());
    // the last visit's site and style
    let mut env = Env::new("en");
    env.stored.insert(
        "site".into(),
        "[47.3769,8.5417,\"🇨🇭 Zürich, Switzerland\"]".into(),
    );
    env.stored.insert("site_style".into(), "hot".into());
    st.take_stored(&env);
    assert_eq!(st.site, Some((47.3769, 8.5417)));
    assert_eq!(st.label.as_deref(), Some("🇨🇭 Zürich, Switzerland"));
    assert_eq!(st.style, "hot");
    // (known, but not shown until asked for)
    assert!(!st.shown() && st.map((10.0, 10.0)).is_none());
    assert_eq!(
        st.link_query().as_deref(),
        Some("site=47.376900,8.541700&mapstyle=hot")
    );
    // a link names its own site, and shows the map
    let link = "site=52.520008,13.404954&map=1&mapop=0.60&mapstyle=topo";
    st.take_link(get(link));
    assert_eq!(st.link_query().as_deref(), Some(link));
    assert_eq!(st.label, None);
    let map = st.map((30.0, 20.0)).expect("the map");
    assert_eq!(
        (map.lat, map.lon, map.anchor),
        (52.520008, 13.404954, (30.0, 20.0))
    );
    assert_eq!((map.opacity, map.style.key), (0.6, "topo"));
    // what is no site, no style: nothing changed, the first style
    let mut other = SiteSettings::default();
    other.take_link(get("site=95,10&mapstyle=nowhere&mapop=7"));
    assert_eq!(other.site, None);
    assert_eq!((other.style.as_str(), other.opacity), (STYLES[0].key, 1.0));
}

#[test]
fn a_site_typed_found_and_dragged() {
    let env = Env::new("en").with_caps(&[CAP_PLACE_PICKER]);
    let mut s = Session::with_model(env, SiteMapPart::hosted(SiteSettings::default()));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    for id in [
        "sitemap/show",
        "sitemap/desc",
        "sitemap/pick",
        "sitemap/site",
        "sitemap/lat",
        "sitemap/lon",
    ] {
        assert!(has(&s, id), "{id}");
    }
    // no site yet: no style, nothing to move
    assert!(!has(&s, "sitemap/style") && !has(&s, "sitemap/move"));
    assert_eq!(s.model().link_query(), None);
    // found with the shell's picker: shown, and kept for the next visit
    s.dispatch(UiEvent::press("sitemap/pick"));
    assert_eq!(s.take_effects(), vec![Effect::intent(intent::PICK_SITE)]);
    s.update(|m, _| m.set_site(47.3769, 8.5417, Some("Zürich".into())));
    assert!(s.model().s.shown());
    assert_eq!(
        stores(&s.take_effects()),
        vec![(
            "site".to_string(),
            Some("[47.3769,8.5417,\"Zürich\"]".to_string())
        )]
    );
    assert!(text_of(&s, "sitemap/site").contains("Zürich · 47.37690°, 8.54170°"));
    assert!(has(&s, "sitemap/style") && has(&s, "sitemap/opacity") && has(&s, "sitemap/move"));
    assert_eq!(
        s.model().link_query().as_deref(),
        Some("site=47.376900,8.541700&map=1")
    );
    // another style (kept), less opaque
    s.dispatch(UiEvent::change("sitemap/style", Value::Text("hot".into())));
    assert_eq!(
        stores(&s.take_effects()),
        vec![("site_style".to_string(), Some("hot".to_string()))]
    );
    match &s.table().get("sitemap/style").unwrap().kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => {
            assert_eq!((value.as_str(), options.len()), ("hot", STYLES.len()));
        }
        _ => panic!("a choice"),
    }
    s.dispatch(UiEvent::change("sitemap/opacity", Value::Num(0.5)));
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .ends_with("&map=1&mapop=0.50&mapstyle=hot"));

    // the map moved under the plan: only while that is asked for
    assert!(!s.model().clone().drag_from((10.0, 10.0)));
    s.dispatch(UiEvent::press("sitemap/move"));
    assert!(s.model().s.moving && has(&s, "sitemap/move_hint"));
    let before = s.model().s.site.unwrap();
    s.update(|m, _| {
        assert!(m.drag_from((10.0, 10.0)));
    });
    assert!(s.model().dragging());
    // 100 m to the east and 50 m to the south: the site lies west and north
    s.update(|m, _| m.drag_to((110.0, 60.0), (30.0, 20.0)));
    let after = s.model().s.site.unwrap();
    assert!(
        after.1 < before.1 && after.0 > before.0,
        "{before:?} {after:?}"
    );
    let metres_north = (after.0 - before.0) * 111_320.0;
    assert!((metres_north - 50.0).abs() < 1.0, "{metres_north}");
    // (a dragged site has no name any more)
    assert_eq!(s.model().s.label, None);
    assert!(stores(&s.take_effects()).is_empty());
    s.update(|m, _| m.drag_end());
    assert!(!s.model().dragging());
    let kept = stores(&s.take_effects());
    assert_eq!(kept.len(), 1);
    assert!(kept[0].1.as_ref().unwrap().ends_with(",\"\"]"));
    s.dispatch(UiEvent::press("sitemap/move"));
    assert!(!s.model().s.moving && !has(&s, "sitemap/move_hint"));

    // typed: the longitude wraps, the latitude is held
    s.dispatch(UiEvent::change("sitemap/lon", Value::Num(-179.5)));
    s.dispatch(UiEvent::change("sitemap/lat", Value::Num(60.0)));
    assert_eq!(s.model().s.site, Some((60.0, -179.5)));
    // hidden again: the site stays in the link
    s.dispatch(UiEvent::change("sitemap/show", Value::Bool(false)));
    assert!(!has(&s, "sitemap/style"));
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .starts_with("site=60.000000,-179.500000&mapop"));
    assert!(s.link().is_empty());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn by_itself_from_a_link_and_without_a_picker() {
    let link: LinkPairs = [("site", "52.52,13.40"), ("map", "1")]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .to_vec();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s: Session<SiteMapPart> = Session::open(Env::new(lang), &link);
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        // no place picker at hand: the site is typed
        assert!(!has(&s, "sitemap/pick") && has(&s, "sitemap/lat"), "{lang}");
        assert!(has(&s, "sitemap/style"), "{lang}");
        assert!(s.link().contains(&("map".to_string(), "1".to_string())));
    }
}
