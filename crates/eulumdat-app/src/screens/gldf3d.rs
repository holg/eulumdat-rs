//! gldf.icu's 3D variant viewer (gldf-bevy: the L3D model, its emitters
//! lit with the product's photometry) as a tool of the shells that host it
//! in a window of its own, like the TM-25 viewer. This panel chooses which
//! variant of the app's GLDF document (the GLDF editor's) it shows.

use crate::ui::{Effect, Env, LinkPairs, Opt, Screen, Ui};

use super::gldf::{doc_of, g, text_in};

/// A shell that hosts gldf-bevy says so.
pub const CAP_GLDF_3D: &str = "gldf_3d";

/// The panel: the variant shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gldf3dPanel {
    pub variant: usize,
}

impl Screen for Gldf3dPanel {
    const ROUTE: &'static str = "gldf-3d-panel";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let variant = link
            .iter()
            .find(|(k, _)| k == "variant")
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(0);
        Self { variant }
    }

    fn link(&self) -> LinkPairs {
        vec![("variant".into(), self.variant.to_string())]
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let lang = env.lang.as_str();
        let title = g("gldf.bevy_viewer.title", lang);
        ui.screen().title(&title);
        ui.hint(g("gldf.bevy_viewer.description", lang)).id("about");
        let (open, name, variants) = {
            let doc = doc_of(env);
            let doc = doc.lock().unwrap_or_else(|e| e.into_inner());
            let text_lang = doc.state.active_language.clone();
            let variants: Vec<String> = doc
                .state
                .product
                .product_definitions
                .variants
                .as_ref()
                .map(|v| {
                    v.variant
                        .iter()
                        .map(|v| {
                            let name = text_in(v.name.as_ref(), &text_lang);
                            if name.is_empty() {
                                v.id.clone()
                            } else {
                                name
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            (doc.open, doc.name.clone(), variants)
        };
        if !open {
            ui.hint(g("gldf.overview.no_file", lang)).id("no_file");
        } else if variants.is_empty() {
            ui.hint(g("gldf.bevy_viewer.no_variants", lang))
                .id("no_variants");
        } else {
            ui.value("file", "GLDF", &name);
            let options: Vec<Opt> = variants
                .iter()
                .enumerate()
                .map(|(i, v)| Opt::new(i.to_string(), v))
                .collect();
            ui.choice(
                "variant",
                g("gldf.bevy_viewer.variant_label", lang).trim_end_matches(':'),
                &self.variant.min(variants.len() - 1).to_string(),
                options,
            )
            .hook("gldf-3d-variant")
            .on_change(|m, key, _| {
                if let Ok(i) = key.parse() {
                    m.variant = i;
                }
            });
            ui.hint(&env.locale.ui.tm25.window_note).id("window_note");
        }
        // back to (or into) the editor of the document
        ui.button("editor", &env.locale.ui.gldf.title)
            .on_press(|_, cx| {
                cx.effect(Effect::Navigate {
                    route: super::gldf::GldfEditor::ROUTE.into(),
                    link: Vec::new(),
                })
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppCtx;
    use crate::ui::{Session, UiEvent, Value};

    #[test]
    fn the_variant_of_the_apps_gldf() {
        let app = AppCtx::new();
        let env = Env::new("en").in_app(&app);
        let s = Session::<Gldf3dPanel>::open(env.clone(), &Vec::new());
        assert!(s.table().get("no_file").is_some());
        // the GLDF of the road luminaire, opened by the app
        let road = include_bytes!("../../../eulumdat-scene/samples/road_luminaire.ldt");
        let bytes = crate::gldf_export::luminaire_gldf("road_luminaire.ldt", road).unwrap();
        app.open_file("road.gldf", &bytes).unwrap();
        let mut s = Session::<Gldf3dPanel>::open(env, &vec![("variant".into(), "0".into())]);
        assert!(s.table().get("variant").is_some());
        s.dispatch(UiEvent::change("variant", Value::Text("0".into())));
        assert_eq!(s.model().variant, 0);
        assert_eq!(
            s.model().link(),
            vec![("variant".to_string(), "0".to_string())]
        );
        assert!(
            s.table().problems().is_empty(),
            "{:?}",
            s.table().problems()
        );
    }
}
