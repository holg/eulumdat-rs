//! The product database's picker: what it asks the shell to fetch, what it
//! shows of the answers, and a variant taken as the luminaire in work.

use super::*;
use crate::app::AppCtx;
use crate::ui::{Kind, Session, UiEvent, Value};

fn open(app: &AppCtx) -> Session<ProductSearch> {
    Session::<ProductSearch>::with_model(
        Env::new("en").in_app(app),
        ProductSearch::at("https://pim.example/", "Test products"),
    )
}

fn fetches(s: &mut Session<ProductSearch>) -> Vec<(String, String)> {
    s.take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Fetch { id, url } => Some((id, url)),
            _ => None,
        })
        .collect()
}

fn answer(next: Option<u32>, keys: &[&str]) -> Vec<u8> {
    let items: Vec<serde_json::Value> = keys
        .iter()
        .map(|k| {
            serde_json::json!({
                "key": k, "manufacturer": "ACME", "product": "Road 1", "variant": "4000 K",
                "article": "A-100", "photometry": true, "flux_lm": 33200.0, "power_w": 250.0,
                "cct_k": 4000, "cri_ra": 80
            })
        })
        .collect();
    serde_json::json!({ "total": 3, "offset": 0, "next": next, "items": items })
        .to_string()
        .into_bytes()
}

fn road() -> Vec<u8> {
    crate::screens::luminaire::sample("road-luminaire")
        .expect("the road sample")
        .ldt
        .to_ldt()
        .into_bytes()
}

#[test]
fn searched_listed_and_taken() {
    let app = AppCtx::new();
    let mut s = open(&app);
    assert!(s.table().get("found").is_none());
    // one letter asks nothing
    s.dispatch(UiEvent::change("q", Value::Text("r".into())));
    assert!(fetches(&mut s).is_empty());
    s.dispatch(UiEvent::change("q", Value::Text("road light".into())));
    let asked = fetches(&mut s);
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].1,
        "https://pim.example/api/tools/v1/search?q=road%20light&limit=30&offset=0"
    );
    // an answer to an older search is dropped
    s.give("search:0:0", answer(None, &["old/0"]));
    assert!(s.model().items.is_empty());
    s.give(&asked[0].0, answer(Some(40), &["aa/0", "aa/1"]));
    let Kind::Table(table) = &s.table().get("found").expect("the table").kind else {
        panic!()
    };
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.rows[0].cells[0], "ACME");
    assert_eq!(table.rows[0].cells[4], "33200");
    // more: from where the index says the next ones start
    s.dispatch(UiEvent::press("more"));
    let more = fetches(&mut s);
    assert!(more[0].1.ends_with("&offset=40"), "{}", more[0].1);
    s.give(&more[0].0, answer(None, &["aa/1", "aa/2"]));
    assert_eq!(s.model().items.len(), 3, "no variant twice");
    assert!(s.table().get("more").is_none(), "nothing more to ask for");

    // a row picked: its light distribution is fetched and becomes the app's
    s.dispatch(UiEvent::new(
        "found",
        crate::ui::EventKind::Select {
            keys: vec!["aa/1".into()],
        },
    ));
    let asked = fetches(&mut s);
    assert_eq!(asked[0].1, "https://pim.example/api/ldc/aa/1");
    assert!(s.table().get("loading").is_some());
    s.give(&asked[0].0, road());
    let l = app.luminaire().expect("a luminaire in work");
    assert_eq!(l.ldt.luminous_flux().round(), 33200.0);
    assert!(l.name.starts_with("ACME Road 1"), "{}", l.name);
    assert!(s.table().get("taken").is_some());
    s.dispatch(UiEvent::press("diagrams"));
    assert!(s
        .take_effects()
        .iter()
        .any(|e| matches!(e, Effect::Navigate { route, .. } if route == "diagrams")));
}

#[test]
fn what_goes_wrong_is_said() {
    let app = AppCtx::new();
    let mut s = open(&app);
    s.dispatch(UiEvent::change("q", Value::Text("road".into())));
    let asked = fetches(&mut s);
    // the shell could not reach the index
    s.give(&asked[0].0, Vec::new());
    assert_eq!(s.model().state, State::Failed);
    assert!(s.table().get("status").is_some());
    // found, but the variant's file is not a light distribution
    s.dispatch(UiEvent::change("q", Value::Text("road 1".into())));
    let asked = fetches(&mut s);
    s.give(&asked[0].0, answer(None, &["aa/0"]));
    s.dispatch(UiEvent::new(
        "found",
        crate::ui::EventKind::Select {
            keys: vec!["aa/0".into()],
        },
    ));
    let asked = fetches(&mut s);
    s.give(&asked[0].0, b"<html>not found</html>".to_vec());
    assert!(s.table().get("error").is_some());
    assert!(app.luminaire().is_none());
    // no index set up: said, nothing to search with
    let none = Session::<ProductSearch>::with_model(
        Env::new("en").in_app(&app),
        ProductSearch::at("", ""),
    );
    assert!(none.table().get("not_set").is_some());
    assert!(none.table().get("q").is_none());
}

#[test]
fn in_every_language() {
    let app = AppCtx::new();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s = Session::<ProductSearch>::with_model(
            Env::new(lang).in_app(&app),
            ProductSearch::at("https://pim.example", ""),
        );
        s.dispatch(UiEvent::change("q", Value::Text("road".into())));
        let asked = fetches(&mut s);
        s.give(&asked[0].0, answer(Some(30), &["aa/0"]));
        assert!(s.table().problems().is_empty(), "{lang}");
        if lang != "en" {
            assert_ne!(
                s.env().locale.ui.products.intro,
                eulumdat_i18n::UiProducts::default().intro,
                "{lang} has its own words"
            );
        }
    }
}

#[test]
fn filters_narrow_the_search_and_travel_in_the_link() {
    use super::filters::{gldf_url, Filters, Shown};
    let mut f = Filters::default();
    assert!(!f.any() && f.query(Shown::All).is_empty() && f.link().is_empty());
    f.environment = "interior".into();
    f.mounting = "recessed".into();
    f.ip = "44".into();
    f.cri = "80".into();
    f.cct = "neutral".into();
    f.emergency = "none".into();
    f.with_3d = true;
    assert_eq!(
        f.query(Shown::All),
        "&environment=interior&mounting=recessed&ip_min=44&cri_min=80&emergency=false\
         &cct_min=3300&cct_max=5300&has_3d=true"
    );
    // a room sets the rest itself
    assert_eq!(
        f.query(Shown::Room),
        "&cct_min=3300&cct_max=5300&has_3d=true"
    );
    let link = f.link();
    let mut back = Filters::default();
    back.take_link(|k| {
        link.iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
    });
    assert_eq!(back, f);
    // what a link cannot mean is not taken
    let mut odd = Filters::default();
    odd.take_link(|k| (k == "env").then(|| "moon".to_string()));
    assert!(!odd.any());
    // where a product's GLDF file is
    assert_eq!(gldf_url("/pimsearch", "/gldfs/a/b.gldf"), "/gldfs/a/b.gldf");
    assert_eq!(
        gldf_url("https://example.org/x", "/gldfs/a/b.gldf"),
        "https://example.org/gldfs/a/b.gldf"
    );

    // the screen: filters alone search, and a change asks again
    let mut s = Session::<ProductSearch>::with_model(
        Env::new("en"),
        ProductSearch::at("https://example.org", "Test index"),
    );
    assert!(s.table().problems().is_empty());
    s.dispatch(UiEvent::change(
        "filters/environment",
        Value::Text("interior".into()),
    ));
    let asked: Vec<String> = s
        .take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Fetch { url, .. } => Some(url),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].ends_with("&environment=interior"), "{}", asked[0]);
    assert_eq!(
        s.model().link(),
        vec![("env".to_string(), "interior".to_string())]
    );
}
