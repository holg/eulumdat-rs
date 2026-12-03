//! The Skyglow demo in the native apps (capability [`CAP_SKYGLOW`]): the
//! shell runs the demo (eulumdat-bevy's `SkyglowPlugin`) in a view of its
//! own and hosts this panel beside it: the scene (from the files the shell
//! found), the keys, and the credits of the Burg Vischering scene (its
//! façades are CC BY-SA photographs: the credits go with the scene).
//!
//! A scene chosen here is the intent [`intent::SCENE`] `{scene}`: the
//! shell starts the demo again with it.

use crate::ui::node::{Column, Row};
use crate::ui::{fill, Cx, Env, LinkPairs, Opt, Screen, Tone, Ui};

/// A shell that runs the Skyglow demo.
pub const CAP_SKYGLOW: &str = "skyglow";

/// The scenes, in the demo's order (its keys 1–4 count from Sponza).
pub const SCENES: [&str; 4] = ["urban", "sponza", "bistro", "vischering"];

/// The files a scene needs besides the demo itself (in the scene folder).
pub fn scene_files(scene: &str) -> &'static [&'static str] {
    match scene {
        "sponza" => &["Sponza_gpu.glb"],
        "bistro" => &["BistroExterior_gpu.glb", "BistroExteriorFakeGI.gltf"],
        "vischering" => &["Vischering.glb"],
        _ => &[],
    }
}

/// The intents of the panel.
pub mod intent {
    /// Start the demo with `{scene}`.
    pub const SCENE: &str = "skyglow_scene";
}

/// The credits of the Burg Vischering scene (the web's credits page as data,
/// `crates/eulumdat-wasm/landing/src/gen_credits.py`).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub struct Credits {
    pub about: Vec<String>,
    pub photos: Vec<Photo>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub struct Photo {
    pub photo: String,
    pub url: String,
    pub author: String,
    pub licence: String,
}

/// The credits, read once.
pub fn credits() -> &'static Credits {
    static CREDITS: std::sync::OnceLock<Credits> = std::sync::OnceLock::new();
    CREDITS.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/vischering_credits.json")).unwrap_or_default()
    })
}

/// The panel's state.
#[derive(Clone, Debug, PartialEq)]
pub struct SkyglowPanel {
    /// The scene shown (one of [`SCENES`]).
    pub scene: String,
    /// The scenes whose files the shell found (the urban street needs none).
    pub available: Vec<String>,
    /// The credits are open (a link to them).
    pub credits_open: bool,
}

impl Default for SkyglowPanel {
    fn default() -> Self {
        Self {
            scene: "urban".into(),
            available: vec!["urban".into()],
            credits_open: false,
        }
    }
}

impl SkyglowPanel {
    /// A scene's name in the user's language.
    pub fn scene_name(env: &Env, scene: &str) -> String {
        let t = &env.locale.ui.skyglow;
        match scene {
            "sponza" => &t.sponza,
            "bistro" => &t.bistro,
            "vischering" => &t.vischering,
            _ => &t.urban,
        }
        .clone()
    }
}

impl Screen for SkyglowPanel {
    const ROUTE: &'static str = "skyglow-panel";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let mut m = Self::default();
        for (key, value) in link {
            match key.as_str() {
                "scene" if SCENES.contains(&value.as_str()) => m.scene = value.clone(),
                "credits" => m.credits_open = value == "1",
                _ => {}
            }
        }
        m
    }

    fn link(&self) -> LinkPairs {
        vec![("scene".to_string(), self.scene.clone())]
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.skyglow;
        let words = crate::screens::welcome::Words::of(&env.lang);
        ui.screen().title(format!("🌌 {}", words.get("a3_4")));
        ui.hint(words.get("a3_4s")).id("about");
        let options: Vec<Opt> = SCENES
            .iter()
            .map(|s| {
                let o = Opt::new(*s, Self::scene_name(env, s));
                if self.available.iter().any(|a| a == s) {
                    o
                } else {
                    o.disabled()
                }
            })
            .collect();
        ui.choice("scene", &t.scene, &self.scene, options)
            .segmented()
            .hook("skyglow-scene")
            .on_change(|m, key, cx| {
                m.scene = key.to_string();
                cx.intent_with(intent::SCENE, serde_json::json!({ "scene": key }));
            });
        let missing: Vec<String> = SCENES
            .iter()
            .filter(|s| !self.available.iter().any(|a| a == *s))
            .map(|s| Self::scene_name(env, s))
            .collect();
        if !missing.is_empty() {
            ui.hint(fill(&t.missing, &[("{scenes}", missing.join(", "))]))
                .id("missing")
                .tone(Tone::Muted);
        }
        if self.scene == "vischering" {
            ui.label(words.get("sky_sub")).id("vischering");
        }
        ui.section("keys", &t.keys_title, |ui| {
            ui.label(&t.keys).id("list");
        })
        .collapsible()
        .closed();
        let c = credits();
        ui.section("credits", &t.credits, |ui| {
            for (i, p) in c.about.iter().enumerate() {
                ui.hint(p).id(&format!("about{i}"));
            }
            let rows = c
                .photos
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    Row::new(
                        format!("p{i}"),
                        vec![p.photo.clone(), p.author.clone(), p.licence.clone()],
                    )
                })
                .collect();
            ui.table(
                "photos",
                vec![
                    Column::new("photo", &t.photo),
                    Column::new("author", &t.author),
                    Column::new("licence", &t.licence),
                ],
                rows,
            )
            .fact("photos", c.photos.len());
        })
        .collapsible()
        .open(self.credits_open || self.scene == "vischering")
        .on_open(|m, open, _| m.credits_open = open);
    }

    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {
        if !SCENES.contains(&self.scene.as_str()) {
            self.scene = "urban".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::node::Kind;
    use crate::ui::{Effect, Session, UiEvent, Value};

    #[test]
    fn scenes_credits_and_every_language() {
        // the credits are the web page's
        let c = credits();
        assert_eq!(c.photos.len(), 67);
        let page = include_str!("../../../eulumdat-wasm/landing/vischering-credits.html");
        for p in &c.photos {
            assert!(
                page.contains(&p.author.replace('\'', "&#x27;")) || page.contains(&p.author),
                "{}",
                p.author
            );
        }
        assert!(c.about[0].contains("Geobasis NRW"));
        for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
            let s = Session::<SkyglowPanel>::open(
                Env::new(lang),
                &vec![("scene".into(), "vischering".into())],
            );
            assert!(
                s.table().problems().is_empty(),
                "{lang}: {:?}",
                s.table().problems()
            );
            // the castle's credits go with it
            assert!(s.table().get("credits/photos").is_some(), "{lang}");
        }
        let mut s = Session::<SkyglowPanel>::open(Env::new("en"), &Vec::new());
        s.update(|m, _| m.available = vec!["urban".into(), "vischering".into()]);
        match &s.table().get("missing").unwrap().kind {
            Kind::Label(l) => assert!(l.text.contains("Sponza"), "{}", l.text),
            other => panic!("{other:?}"),
        }
        s.dispatch(UiEvent::change("scene", Value::Text("vischering".into())));
        assert_eq!(
            s.take_effects(),
            vec![Effect::Intent {
                name: intent::SCENE.into(),
                arg: serde_json::json!({ "scene": "vischering" }),
            }]
        );
        // a scene without its files cannot be chosen
        s.dispatch(UiEvent::change("scene", Value::Text("sponza".into())));
        assert_eq!(s.model().scene, "vischering");
        assert_eq!(scene_files("vischering"), ["Vischering.glb"]);
    }
}
