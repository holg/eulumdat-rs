//! The editor's pages: each field is one reducer action. Texts in several
//! languages are edited in the language chosen above the pages; optional
//! numbers are text fields (empty = not given).

use gldf_rs::gldf::general_definitions::lightsources::FixedLightSource;
use gldf_rs_editor::{GldfAction, Scope};

use super::{attributes, g, key_part, number_text, text_elsewhere, text_in, with_text, GldfEditor};
use crate::ui::{fill, key_of, parse_number, Effect, Env, Opt, Resource, Tone, Ui};

/// A file's size for people: "12.3 kB".
pub(super) fn size_text(n: usize) -> String {
    match n {
        n if n < 1_000 => format!("{n} B"),
        n if n < 1_000_000 => format!("{:.1} kB", n as f64 / 1e3),
        n => format!("{:.1} MB", n as f64 / 1e6),
    }
}

/// A text field whose change is one action (`make` gets the new text).
pub(super) fn text_field(
    ui: &mut Ui<'_, GldfEditor>,
    id: &str,
    label: String,
    value: &str,
    make: impl Fn(String) -> GldfAction + Send + 'static,
) {
    ui.text(id, label, value)
        .on_change(move |m, text, _| m.apply(make(text.trim().to_string())));
}

/// An optional text: empty = not given.
pub(super) fn option_field(
    ui: &mut Ui<'_, GldfEditor>,
    id: &str,
    label: String,
    value: Option<&String>,
    make: impl Fn(Option<String>) -> GldfAction + Send + 'static,
) {
    ui.text(id, label, value.map_or("", |v| v.as_str()))
        .on_change(move |m, text, _| {
            let text = text.trim();
            m.apply(make((!text.is_empty()).then(|| text.to_string())));
        });
}

/// An optional number (a point or a comma; empty = not given; what is no
/// number is not taken).
pub(super) fn number_field(
    ui: &mut Ui<'_, GldfEditor>,
    id: &str,
    label: String,
    value: Option<f64>,
    make: impl Fn(Option<f64>) -> GldfAction + Send + 'static,
) {
    ui.text(id, label, &number_text(value))
        .on_change(move |m, text, _| {
            let text = text.trim();
            if text.is_empty() {
                m.apply(make(None));
            } else if let Some(v) = parse_number(text) {
                m.apply(make(Some(v)));
            }
        });
}

/// One of the schema's values (or none): a choice, so what is saved is
/// valid; a value the file had that is not in the list is offered too.
pub(super) fn listed_field(
    ui: &mut Ui<'_, GldfEditor>,
    id: &str,
    label: String,
    value: Option<&String>,
    values: &[&str],
    none: &str,
    make: impl Fn(Option<String>) -> GldfAction + Send + 'static,
) {
    let mut options = vec![Opt::new("", none)];
    options.extend(values.iter().map(|v| Opt::new(*v, *v)));
    if let Some(v) = value.filter(|v| !v.is_empty() && !values.contains(&v.as_str())) {
        options.push(Opt::new(v, format!("{v} ⚠")));
    }
    ui.choice(id, label, value.map_or("", |v| v.as_str()), options)
        .on_change(move |m, key, _| m.apply(make((!key.is_empty()).then(|| key.to_string()))));
}

/// A text in the chosen language: what other languages say is the hint.
pub(super) fn locale_field(
    ui: &mut Ui<'_, GldfEditor>,
    id: &str,
    label: String,
    texts: Option<&gldf_rs::gldf::LocaleFoo>,
    lang: &str,
    area: bool,
    make: impl Fn(gldf_rs::gldf::LocaleFoo) -> GldfAction + Send + 'static,
) {
    let value = text_in(texts, lang);
    let other = text_elsewhere(texts, lang);
    let base = texts.cloned();
    let lang = lang.to_string();
    let apply = move |m: &mut GldfEditor, text: &str| {
        let text = text.trim();
        if text == text_in(base.as_ref(), &lang) {
            return;
        }
        m.apply(make(with_text(base.as_ref(), &lang, text)));
    };
    if area {
        ui.text_area(id, label, &value)
            .rows(3)
            .placeholder(other)
            .on_change(move |m, text, _| apply(m, text));
    } else {
        ui.text(id, label, &value)
            .placeholder(other)
            .on_change(move |m, text, _| apply(m, text));
    }
}

impl GldfEditor {
    pub(super) fn header_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let h = self.doc().state.product.header.clone();
        ui.hint(g("gldf.header.description", lang)).id("about");
        ui.grid(220.0, |ui| {
            text_field(
                ui,
                "author",
                g("gldf.header.author", lang),
                &h.author,
                GldfAction::SetAuthor,
            );
            text_field(
                ui,
                "manufacturer",
                g("gldf.header.manufacturer", lang),
                &h.manufacturer,
                GldfAction::SetManufacturer,
            );
            text_field(
                ui,
                "created_with",
                g("gldf.header.created_with", lang),
                &h.created_with_application,
                GldfAction::SetCreatedWithApplication,
            );
            text_field(
                ui,
                "created_at",
                g("gldf.header.created_at", lang),
                &h.creation_time_code,
                GldfAction::SetCreationTimeCode,
            );
            option_field(
                ui,
                "default_language",
                env.locale.ui.gldf.language.clone(),
                h.default_language.as_ref(),
                GldfAction::SetDefaultLanguage,
            );
            ui.value(
                "unique_id",
                g("gldf.header.unique_id", lang),
                h.unique_gldf_id.clone().unwrap_or_default(),
            );
        })
        .id("fields")
        .hook("gldf-header");
    }

    pub(super) fn identity_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let doc = self.doc();
        let text_lang = doc.state.active_language.clone();
        let meta = doc
            .state
            .product
            .product_definitions
            .product_meta_data
            .clone();
        drop(doc);
        let meta = meta.as_ref();
        ui.hint(g("gldf.identity.description", lang)).id("about");
        locale_field(
            ui,
            "name",
            g("gldf.identity.product_name", lang),
            meta.and_then(|m| m.name.as_ref()),
            &text_lang,
            false,
            GldfAction::SetProductMetaName,
        );
        locale_field(
            ui,
            "number",
            g("gldf.identity.product_number", lang),
            meta.and_then(|m| m.product_number.as_ref()),
            &text_lang,
            false,
            GldfAction::SetProductMetaProductNumber,
        );
        locale_field(
            ui,
            "description",
            g("gldf.identity.description_field", lang),
            meta.and_then(|m| m.description.as_ref()),
            &text_lang,
            true,
            GldfAction::SetProductMetaDescription,
        );
        locale_field(
            ui,
            "tender_text",
            g("gldf.identity.tender_text", lang),
            meta.and_then(|m| m.tender_text.as_ref()),
            &text_lang,
            true,
            GldfAction::SetProductMetaTenderText,
        );
    }

    pub(super) fn variants_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        self.variant_model(ui, env);
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let doc = self.doc();
        let text_lang = doc.state.active_language.clone();
        let variants = doc
            .state
            .product
            .product_definitions
            .variants
            .as_ref()
            .map(|v| v.variant.clone())
            .unwrap_or_default();
        let emitters: Vec<String> = doc
            .state
            .product
            .general_definitions
            .emitters
            .as_ref()
            .map(|e| e.emitter.iter().map(|e| e.id.clone()).collect())
            .unwrap_or_default();
        drop(doc);
        ui.hint(g("gldf.variants.description", lang)).id("about");
        if variants.is_empty() {
            ui.hint(g("gldf.variants.empty", lang)).id("empty");
        }
        let n = variants.len();
        ui.list("list", |ui| {
            for (i, v) in variants.iter().enumerate() {
                ui.item(&format!("v_{}", key_part(&v.id)), |ui| {
                    let name = text_in(v.name.as_ref(), &text_lang);
                    let shown = if name.is_empty() { v.id.clone() } else { name };
                    ui.heading(format!("{} · {shown}", i + 1)).id("title");
                    ui.grid(220.0, |ui| {
                        locale_field(
                            ui,
                            "name",
                            g("gldf.identity.product_name", lang),
                            v.name.as_ref(),
                            &text_lang,
                            false,
                            move |texts| GldfAction::SetVariantName(i, texts),
                        );
                        locale_field(
                            ui,
                            "number",
                            g("gldf.identity.product_number", lang),
                            v.product_number.as_ref(),
                            &text_lang,
                            false,
                            move |texts| GldfAction::SetVariantProductNumber(i, texts),
                        );
                        option_field(ui, "gtin", "GTIN".into(), v.gtin.as_ref(), move |gtin| {
                            GldfAction::SetVariantGTIN { index: i, gtin }
                        });
                        // the product series (one; its id made from the name)
                        let serie = v
                            .product_series
                            .as_ref()
                            .and_then(|p| p.product_serie.first())
                            .cloned();
                        let shown = serie.as_ref().map_or(String::new(), |p| {
                            let name = text_in(p.name.as_ref(), &text_lang);
                            if name.is_empty() {
                                p.id.clone()
                            } else {
                                name
                            }
                        });
                        let lang_now = text_lang.clone();
                        ui.text("series", &t.series, &shown)
                            .on_change(move |m, text, _| {
                                let text = text.trim();
                                let payload = if text.is_empty() {
                                    Vec::new()
                                } else {
                                    let id = serie.as_ref().map_or_else(
                                        || {
                                            text.chars()
                                                .map(|c| {
                                                    if c.is_alphanumeric() {
                                                        c.to_ascii_lowercase()
                                                    } else {
                                                        '-'
                                                    }
                                                })
                                                .collect::<String>()
                                        },
                                        |p| p.id.clone(),
                                    );
                                    vec![gldf_rs::gldf::general_definitions::ProductSerie {
                                        id,
                                        name: Some(with_text(
                                            serie.as_ref().and_then(|p| p.name.as_ref()),
                                            &lang_now,
                                            text,
                                        )),
                                        ..serie.clone().unwrap_or_default()
                                    }]
                                };
                                m.apply(GldfAction::SetVariantProductSeries { index: i, payload });
                            });
                    })
                    .id("fields");
                    locale_field(
                        ui,
                        "description",
                        g("gldf.identity.description_field", lang),
                        v.description.as_ref(),
                        &text_lang,
                        true,
                        move |texts| GldfAction::SetVariantDescription(i, texts),
                    );
                    // the emitters it shows; a 3D model binds its own
                    let model = v
                        .geometry
                        .as_ref()
                        .and_then(|g| g.model_geometry_reference.as_ref())
                        .map(|m| m.geometry_id.clone());
                    match model {
                        Some(id) => {
                            ui.hint(fill(&t.model, &[("{id}", id)])).id("model");
                        }
                        None if !emitters.is_empty() => {
                            let bound: Vec<String> = v
                                .geometry
                                .as_ref()
                                .map(|g| {
                                    let mut ids: Vec<String> = g
                                        .emitter_reference
                                        .iter()
                                        .map(|e| e.emitter_id.clone())
                                        .collect();
                                    if let Some(s) = &g.simple_geometry_reference {
                                        ids.push(s.emitter_id.clone());
                                    }
                                    ids
                                })
                                .unwrap_or_default();
                            let options: Vec<Opt> =
                                emitters.iter().map(|e| Opt::new(e, e)).collect();
                            ui.choice_multi(
                                "emitters",
                                g("gldf.nav.emitters", lang),
                                bound,
                                options,
                            )
                            .on_change_multi(move |m, keys, _| {
                                m.apply(GldfAction::SetVariantGeometryEmitterRefs {
                                    variant_idx: i,
                                    emitter_ids: keys.to_vec(),
                                })
                            });
                        }
                        None => {}
                    }
                    let id = v.id.clone();
                    ui.row(|ui| {
                        ui.button("up", g("gldf.variants.move_up", lang))
                            .enabled(i > 0)
                            .on_press(move |m, _| {
                                m.apply(GldfAction::MoveVariant {
                                    index: i,
                                    delta: -1,
                                })
                            });
                        ui.button("down", g("gldf.variants.move_down", lang))
                            .enabled(i + 1 < n)
                            .on_press(move |m, _| {
                                m.apply(GldfAction::MoveVariant { index: i, delta: 1 })
                            });
                        // the variant in gldf.icu's 3D viewer (where the shell hosts it)
                        if env
                            .caps
                            .iter()
                            .any(|c| c == crate::screens::catalog::CAP_GLDF_3D)
                        {
                            ui.button("in_3d", g("gldf.bevy.title", lang)).on_press(
                                move |_, cx| {
                                    cx.effect(Effect::Navigate {
                                        route: crate::screens::catalog::GLDF_3D.into(),
                                        link: vec![("variant".into(), i.to_string())],
                                    })
                                },
                            );
                        }
                        // the variant in the Light scene: its photometry, its 3D body
                        let no_photometry = g("gldf.bevy.no_l3d", lang);
                        ui.button("in_scene", &t.in_light_scene)
                            .on_press(move |m, cx| {
                                let luminaire = super::variant_luminaire(&m.doc().state, i);
                                match luminaire {
                                    Some(l) => {
                                        cx.env.app.set_luminaire(l);
                                        cx.effect(Effect::Navigate {
                                            route: "light-scene".into(),
                                            link: Vec::new(),
                                        });
                                    }
                                    None => m.notice = Some((Tone::Warning, no_photometry.clone())),
                                }
                            });
                        ui.button("duplicate", g("gldf.variants.duplicate", lang))
                            .on_press(move |m, _| {
                                m.apply(GldfAction::DuplicateVariant { src_idx: i })
                            });
                        ui.button("remove", g("gldf.variants.delete", lang))
                            .confirm(g("gldf.common.confirm_remove", lang))
                            .on_press(move |m, _| {
                                m.apply(GldfAction::RemoveVariant { id: id.clone() });
                                m.scope = None;
                            });
                    })
                    .wrap()
                    .id("actions");
                })
                .vertical()
                .fact("id", &v.id);
            }
        })
        .hook("gldf-variants")
        .fact("variants", n);
        ui.row(|ui| {
            ui.text("new_name", &t.new_variant, &self.new_variant)
                .on_change(|m, text, _| m.new_variant = text.to_string());
            ui.button("add", g("gldf.variants.add", lang))
                .enabled(!self.new_variant.trim().is_empty())
                .on_press(|m, _| {
                    let name = m.new_variant.trim().to_string();
                    m.apply(GldfAction::AddVariantSimple { name });
                    m.new_variant.clear();
                });
        })
        .wrap()
        .id("add_row");
    }

    pub(super) fn files_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let doc = self.doc();
        let files = doc.state.product.general_definitions.files.file.clone();
        let sizes: Vec<Option<usize>> = files
            .iter()
            .map(|f| super::embedded(&doc.state, &f.id).map(Vec::len))
            .collect();
        let rev = doc.rev;
        drop(doc);
        ui.row(|ui| {
            ui.file_pick("add", &t.add_files)
                .accept(&super::FILES[1..])
                .multiple()
                .on_file(|m, file, cx| m.picked(file.name, file.token, cx));
        })
        .id("add_row");
        ui.hint(&t.files_hint).id("hint");
        if files.is_empty() {
            ui.hint(&t.none_yet).id("empty");
        }
        ui.list("list", |ui| {
            for (f, size) in files.iter().zip(&sizes) {
                let key = key_part(&f.id);
                ui.item(&format!("f_{key}"), |ui| {
                    ui.label(&f.id).id("id");
                    let size_text = size.map_or_else(|| f.type_attr.clone(), size_text);
                    ui.mono(format!(
                        "{} · {} · {size_text}",
                        f.file_name, f.content_type
                    ))
                    .id("about");
                    let id = f.id.clone();
                    let photometry = f.content_type.starts_with("ldc/");
                    let sensor = f.content_type.starts_with("sensor/");
                    ui.row(|ui| {
                        if size.is_some() {
                            let resource = format!("file_{key}");
                            ui.resource(&resource, crate::ui::key_of(&(rev, &id)), {
                                let id = id.clone();
                                move |m: &GldfEditor, _| {
                                    let bytes = super::embedded(&m.doc().state, &id).cloned();
                                    Resource::bytes(
                                        "application/octet-stream",
                                        bytes.unwrap_or_default(),
                                    )
                                }
                            });
                            let name = f.file_name.clone();
                            ui.button("save", g("gldf.common.save", lang)).on_press(
                                move |_, cx| {
                                    cx.effect(Effect::SaveFile {
                                        name: name.clone(),
                                        mime: "application/octet-stream".into(),
                                        resource: resource.clone(),
                                    });
                                },
                            );
                            if photometry || sensor {
                                let (id, name) = (id.clone(), f.file_name.clone());
                                ui.button("open_in_app", &t.open_in_app)
                                    .on_press(move |m, cx| {
                                        let bytes = super::embedded(&m.doc().state, &id).cloned();
                                        if let Some(bytes) = bytes {
                                            match cx.env.app.open_file(&name, &bytes) {
                                                Ok(opened) => {
                                                    let route = match opened {
                                                        crate::app::Opened::Sensor => "sensors",
                                                        _ => "diagrams",
                                                    };
                                                    cx.effect(Effect::Navigate {
                                                        route: route.into(),
                                                        link: Vec::new(),
                                                    });
                                                }
                                                Err(e) => m.notice = Some((Tone::Error, e)),
                                            }
                                        }
                                    });
                            }
                        }
                        ui.button("remove", g("gldf.common.remove", lang))
                            .confirm(fill(
                                &g("gldf.files.remove_confirm", lang),
                                &[("{id}", id.clone())],
                            ))
                            .on_press(move |m, _| m.apply(GldfAction::RemoveFile(id.clone())));
                    })
                    .wrap()
                    .id("actions");
                })
                .vertical()
                .fact("type", &f.content_type);
            }
        })
        .hook("gldf-files")
        .fact("files", files.len());
    }

    pub(super) fn sources_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let doc = self.doc();
        let rev = doc.rev;
        let text_lang = doc.state.active_language.clone();
        let sources = doc
            .state
            .product
            .general_definitions
            .light_sources
            .clone()
            .unwrap_or_default();
        drop(doc);
        ui.hint(g("gldf.light_sources.description", lang))
            .id("about");
        if sources.fixed_light_source.is_empty() && sources.changeable_light_source.is_empty() {
            ui.hint(g("gldf.light_sources.empty", lang)).id("empty");
        }
        ui.list("fixed", |ui| {
            for (i, s) in sources.fixed_light_source.iter().enumerate() {
                ui.item(&format!("s_{}", key_part(&s.id)), |ui| {
                    ui.label(&s.id).id("id");
                    let colour = s.color_information.clone().unwrap_or_default();
                    ui.grid(200.0, |ui| {
                        locale_field(
                            ui,
                            "name",
                            g("gldf.identity.product_name", lang),
                            Some(&s.name),
                            &text_lang,
                            false,
                            move |texts| GldfAction::SetFixedLightSourceName(i, texts),
                        );
                        colour_fields(ui, &s.id, &colour, env);
                    })
                    .id("fields");
                    source_exports(ui, &s.id, &s.name, rev, env);
                    let id = s.id.clone();
                    ui.button("remove", g("gldf.common.remove", lang))
                        .confirm(g("gldf.common.confirm_remove", lang))
                        .on_press(move |m, _| {
                            m.apply(GldfAction::RemoveLightSource { id: id.clone() })
                        });
                })
                .vertical();
            }
        })
        .hook("gldf-sources")
        .fact("fixed", sources.fixed_light_source.len());
        if !sources.changeable_light_source.is_empty() {
            ui.heading(g("gldf.light_sources.changeable_title", lang))
                .id("changeable_title");
            ui.list("changeable", |ui| {
                for (i, s) in sources.changeable_light_source.iter().enumerate() {
                    ui.item(&format!("c_{}", key_part(&s.id)), |ui| {
                        ui.label(&s.id).id("id");
                        let colour = s.color_information.clone().unwrap_or_default();
                        ui.grid(200.0, |ui| {
                            locale_field(
                                ui,
                                "name",
                                g("gldf.identity.product_name", lang),
                                Some(&s.name),
                                &text_lang,
                                false,
                                move |texts| GldfAction::SetChangeableLightSourceName(i, texts),
                            );
                            colour_fields(ui, &s.id, &colour, env);
                        })
                        .id("fields");
                        let id = s.id.clone();
                        ui.button("remove", g("gldf.common.remove", lang))
                            .confirm(g("gldf.common.confirm_remove", lang))
                            .on_press(move |m, _| {
                                m.apply(GldfAction::RemoveLightSource { id: id.clone() })
                            });
                    })
                    .vertical();
                }
            });
        }
        ui.row(|ui| {
            ui.text("new_name", &t.new_source, &self.new_source)
                .on_change(|m, text, _| m.new_source = text.to_string());
            ui.button("add", g("gldf.light_sources.add_fixed", lang))
                .enabled(!self.new_source.trim().is_empty())
                .on_press(|m, _| {
                    let (id, lang) = {
                        let doc = m.doc();
                        (
                            doc.state.product.generate_unique_id("lightSource"),
                            doc.state.active_language.clone(),
                        )
                    };
                    let name = with_text(None, &lang, m.new_source.trim());
                    m.apply(GldfAction::AddFixedLightSource {
                        payload: Box::new(FixedLightSource {
                            id,
                            name,
                            ..Default::default()
                        }),
                    });
                    m.new_source.clear();
                });
            ui.button(
                "add_changeable",
                g("gldf.light_sources.add_changeable", lang),
            )
            .enabled(!self.new_source.trim().is_empty())
            .on_press(|m, _| {
                let (id, lang) = {
                    let doc = m.doc();
                    (
                        doc.state.product.generate_unique_id("lightSource"),
                        doc.state.active_language.clone(),
                    )
                };
                let name = with_text(None, &lang, m.new_source.trim());
                m.apply(GldfAction::AddChangeableLightSource {
                    payload: Box::new(
                        gldf_rs::gldf::general_definitions::lightsources::ChangeableLightSource {
                            id,
                            name,
                            ..Default::default()
                        },
                    ),
                });
                m.new_source.clear();
            });
        })
        .wrap()
        .id("add_row");
    }

    pub(super) fn emitters_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let doc = self.doc();
        let gd = &doc.state.product.general_definitions;
        let emitters = gd
            .emitters
            .as_ref()
            .map(|e| e.emitter.clone())
            .unwrap_or_default();
        let photometries: Vec<String> = gd
            .photometries
            .as_ref()
            .map(|p| p.photometry.iter().map(|p| p.id.clone()).collect())
            .unwrap_or_default();
        let sources: Vec<String> = gd
            .light_sources
            .as_ref()
            .map(|l| l.fixed_light_source.iter().map(|s| s.id.clone()).collect())
            .unwrap_or_default();
        let gears: Vec<String> = gd
            .control_gears
            .as_ref()
            .map(|c| c.control_gear.iter().map(|c| c.id.clone()).collect())
            .unwrap_or_default();
        let sensors: Vec<String> = gd
            .sensors
            .as_ref()
            .map(|s| s.sensor.iter().map(|s| s.id.clone()).collect())
            .unwrap_or_default();
        drop(doc);
        let photometry_opts: Vec<Opt> = photometries.iter().map(|p| Opt::new(p, p)).collect();
        let none = g("gldf.common.none", lang);
        let source_opts: Vec<Opt> = std::iter::once(Opt::new("", &none))
            .chain(sources.iter().map(|s| Opt::new(s, s)))
            .collect();
        ui.hint(g("gldf.emitters.description", lang)).id("about");
        if emitters.is_empty() {
            ui.hint(g("gldf.emitters.empty", lang)).id("empty");
        }
        ui.list("list", |ui| {
            for e in &emitters {
                ui.item(&format!("e_{}", key_part(&e.id)), |ui| {
                    let old = e.id.clone();
                    ui.text("id", g("gldf.common.id", lang), &e.id)
                        .on_change(move |m, text, _| {
                            let new = text.trim();
                            if !new.is_empty() && new != old {
                                m.apply(GldfAction::RenameEmitter {
                                    old_id: old.clone(),
                                    new_id: new.to_string(),
                                });
                            }
                        });
                    let total = e.fixed_light_emitter.len()
                        + e.changeable_light_emitter.len()
                        + e.sensor_emitter.len();
                    for (k, f) in e.fixed_light_emitter.iter().enumerate() {
                        let eid = e.id.clone();
                        ui.group(&format!("fixed{k}"), |ui| {
                            ui.grid(200.0, |ui| {
                                let id = eid.clone();
                                ui.choice(
                                    "photometry",
                                    &t.photometry,
                                    &f.photometry_reference.photometry_id,
                                    photometry_opts.clone(),
                                )
                                .on_change(move |m, key, _| {
                                    m.apply(GldfAction::SetFixedLightEmitterPhotometry {
                                        emitter_id: id.clone(),
                                        index: k,
                                        photometry_id: key.to_string(),
                                    })
                                });
                                let id = eid.clone();
                                ui.choice(
                                    "light_source",
                                    &t.light_source,
                                    f.light_source_reference
                                        .fixed_light_source_id
                                        .as_deref()
                                        .unwrap_or(""),
                                    source_opts.clone(),
                                )
                                .on_change(move |m, key, _| {
                                    m.apply(GldfAction::SetFixedLightEmitterLightSource {
                                        emitter_id: id.clone(),
                                        index: k,
                                        light_source_id: (!key.is_empty()).then(|| key.to_string()),
                                    })
                                });
                                let id = eid.clone();
                                number_field(
                                    ui,
                                    "flux",
                                    g("gldf.emitters.flux_label", lang),
                                    f.rated_luminous_flux.map(f64::from),
                                    move |v| GldfAction::SetFixedLightEmitterFlux {
                                        emitter_id: id.clone(),
                                        index: k,
                                        rated_luminous_flux: v.map_or(0, |v| v.round() as i32),
                                    },
                                );
                                use gldf_rs::validation::xsd_enums::EMERGENCY_BEHAVIOURS;
                                let id = eid.clone();
                                listed_field(
                                    ui,
                                    "emergency",
                                    g("gldf.emitters.emergency_label", lang),
                                    f.emergency_behaviour.as_ref(),
                                    EMERGENCY_BEHAVIOURS,
                                    &g("gldf.common.none", lang),
                                    move |behaviour| {
                                        GldfAction::SetFixedLightEmitterEmergencyBehaviour {
                                            emitter_id: id.clone(),
                                            index: k,
                                            behaviour,
                                        }
                                    },
                                );
                                if !gears.is_empty() {
                                    let mut opts = vec![Opt::new("", g("gldf.common.none", lang))];
                                    opts.extend(gears.iter().map(|c| Opt::new(c, c)));
                                    let id = eid.clone();
                                    ui.choice(
                                        "gear",
                                        g("gldf.overview.control_gear", lang),
                                        f.control_gear_reference
                                            .as_ref()
                                            .map_or("", |r| r.control_gear_id.as_str()),
                                        opts,
                                    )
                                    .on_change(
                                        move |m, key, _| {
                                            m.apply(GldfAction::SetEmitterControlGearReference {
                                                emitter_id: id.clone(),
                                                kind: gldf_rs_editor::LightEmitterKind::Fixed,
                                                light_emitter_index: k,
                                                control_gear_id: (!key.is_empty())
                                                    .then(|| key.to_string()),
                                            })
                                        },
                                    );
                                }
                            })
                            .id("fields");
                            if total > 1 {
                                let id = eid.clone();
                                ui.button("remove_child", "✕").on_press(move |m, _| {
                                    m.apply(GldfAction::RemoveLightEmitter {
                                        emitter_id: id.clone(),
                                        kind: gldf_rs_editor::LightEmitterKind::Fixed,
                                        index: k,
                                    })
                                });
                            }
                        });
                    }
                    for (k, c) in e.changeable_light_emitter.iter().enumerate() {
                        let eid = e.id.clone();
                        ui.row(|ui| {
                            ui.label(g("gldf.emitters.kind_changeable", lang))
                                .id(&format!("changeable{k}_kind"));
                            let id = eid.clone();
                            ui.choice(
                                &format!("changeable{k}_photometry"),
                                &t.photometry,
                                &c.photometry_reference.photometry_id,
                                photometry_opts.clone(),
                            )
                            .on_change(move |m, key, _| {
                                m.apply(GldfAction::SetChangeableLightEmitterPhotometry {
                                    emitter_id: id.clone(),
                                    index: k,
                                    photometry_id: key.to_string(),
                                })
                            });
                            let id = eid.clone();
                            ui.button(&format!("changeable{k}_remove"), "✕").on_press(
                                move |m, _| {
                                    m.apply(GldfAction::RemoveLightEmitter {
                                        emitter_id: id.clone(),
                                        kind: gldf_rs_editor::LightEmitterKind::Changeable,
                                        index: k,
                                    })
                                },
                            );
                        })
                        .wrap()
                        .id(&format!("changeable{k}"));
                    }
                    for (k, s) in e.sensor_emitter.iter().enumerate() {
                        let eid = e.id.clone();
                        ui.row(|ui| {
                            ui.label(format!(
                                "{} · {}",
                                g("gldf.emitters.kind_sensor", lang),
                                s.sensor_reference.sensor_id
                            ))
                            .id(&format!("sensor{k}"));
                            ui.button(&format!("sensor{k}_remove"), "✕")
                                .on_press(move |m, _| {
                                    m.apply(GldfAction::RemoveLightEmitter {
                                        emitter_id: eid.clone(),
                                        kind: gldf_rs_editor::LightEmitterKind::Sensor,
                                        index: k,
                                    })
                                });
                        })
                        .id(&format!("sensor{k}_row"));
                    }
                    // another light emitter in this emitter
                    let first_photometry = photometries.first().cloned().unwrap_or_default();
                    let first_source = sources.first().cloned().unwrap_or_default();
                    let first_sensor = sensors.first().cloned().unwrap_or_default();
                    ui.row(|ui| {
                        let (id, p, s) =
                            (e.id.clone(), first_photometry.clone(), first_source.clone());
                        ui.button(
                            "add_fixed",
                            format!("+ {}", g("gldf.emitters.kind_fixed", lang)),
                        )
                        .enabled(!p.is_empty() && !s.is_empty())
                        .on_press(move |m, _| {
                            m.apply(GldfAction::AddFixedLightEmitter {
                                emitter_id: id.clone(),
                                photometry_id: p.clone(),
                                light_source_id: s.clone(),
                            })
                        });
                        let (id, p) = (e.id.clone(), first_photometry.clone());
                        ui.button(
                            "add_changeable",
                            format!("+ {}", g("gldf.emitters.kind_changeable", lang)),
                        )
                        .enabled(!p.is_empty())
                        .on_press(move |m, _| {
                            m.apply(GldfAction::AddChangeableLightEmitter {
                                emitter_id: id.clone(),
                                photometry_id: p.clone(),
                            })
                        });
                        let (id, s) = (e.id.clone(), first_sensor.clone());
                        ui.button(
                            "add_sensor",
                            format!("+ {}", g("gldf.emitters.kind_sensor", lang)),
                        )
                        .enabled(!s.is_empty())
                        .on_press(move |m, _| {
                            m.apply(GldfAction::AddSensorEmitter {
                                emitter_id: id.clone(),
                                sensor_id: s.clone(),
                            })
                        });
                    })
                    .wrap()
                    .id("add_child");
                    let id = e.id.clone();
                    ui.button("remove", g("gldf.common.remove", lang))
                        .confirm(g("gldf.common.confirm_remove", lang))
                        .on_press(move |m, _| {
                            m.apply(GldfAction::RemoveEmitter { id: id.clone() })
                        });
                })
                .vertical()
                .fact("fixed", e.fixed_light_emitter.len());
            }
        })
        .hook("gldf-emitters")
        .fact("emitters", emitters.len());
        // a new emitter of a changeable or a sensor kind
        ui.row(|ui| {
            let p = photometries.first().cloned().unwrap_or_default();
            ui.button(
                "new_changeable",
                format!(
                    "{} ({})",
                    g("gldf.emitters.new_slot", lang),
                    g("gldf.emitters.kind_changeable", lang)
                ),
            )
            .enabled(!p.is_empty())
            .on_press(move |m, _| {
                m.apply(GldfAction::AddEmitterWithChild {
                    child_name: None,
                    kind: gldf_rs_editor::LightEmitterKind::Changeable,
                    photometry_id: p.clone(),
                    fixed_light_source_id: String::new(),
                    multi_channel_light_source_id: String::new(),
                    sensor_id: String::new(),
                })
            });
            let s = sensors.first().cloned().unwrap_or_default();
            ui.button(
                "new_sensor",
                format!(
                    "{} ({})",
                    g("gldf.emitters.new_slot", lang),
                    g("gldf.emitters.kind_sensor", lang)
                ),
            )
            .enabled(!s.is_empty())
            .on_press(move |m, _| {
                m.apply(GldfAction::AddEmitterWithChild {
                    child_name: None,
                    kind: gldf_rs_editor::LightEmitterKind::Sensor,
                    photometry_id: String::new(),
                    fixed_light_source_id: String::new(),
                    multi_channel_light_source_id: String::new(),
                    sensor_id: s.clone(),
                })
            });
        })
        .wrap()
        .id("new_kinds");
        // a new emitter: a photometry, a light source, its flux
        if !photometries.is_empty() {
            let (p, s, flux) = &self.new_emitter;
            let p = if photometries.contains(p) {
                p.clone()
            } else {
                photometries[0].clone()
            };
            ui.heading(&t.new_emitter).id("new_title");
            if sources.is_empty() {
                ui.hint(g("gldf.light_sources.empty", lang))
                    .id("new_needs_source");
                return;
            }
            let s = if sources.contains(s) {
                s.clone()
            } else {
                sources[0].clone()
            };
            let only_sources: Vec<Opt> = sources.iter().map(|s| Opt::new(s, s)).collect();
            ui.grid(200.0, |ui| {
                ui.choice("new_photometry", &t.photometry, &p, photometry_opts.clone())
                    .on_change(|m, key, _| m.new_emitter.0 = key.to_string());
                ui.choice("new_source", &t.light_source, &s, only_sources)
                    .on_change(|m, key, _| m.new_emitter.1 = key.to_string());
                ui.text("new_flux", g("gldf.emitters.flux_label", lang), flux)
                    .on_change(|m, text, _| m.new_emitter.2 = text.trim().to_string());
            })
            .id("new_fields");
            ui.button("add", g("gldf.emitters.add", lang))
                .on_press(move |m, _| {
                    let flux = parse_number(&m.new_emitter.2).unwrap_or(0.0).round() as i32;
                    let emitter_id = m.doc().state.product.generate_unique_id("emitter");
                    m.apply(GldfAction::AddFixedEmitter {
                        emitter_id,
                        child_name: None,
                        photometry_id: p.clone(),
                        light_source_id: s.clone(),
                        rated_luminous_flux: flux,
                    });
                });
        }
    }

    pub(super) fn photometry_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let doc = self.doc();
        let gd = &doc.state.product.general_definitions;
        let list = gd
            .photometries
            .as_ref()
            .map(|p| p.photometry.clone())
            .unwrap_or_default();
        let files: Vec<(String, String)> = gd
            .files
            .file
            .iter()
            .map(|f| (f.id.clone(), f.file_name.clone()))
            .collect();
        drop(doc);
        if list.is_empty() {
            ui.hint(&t.none_yet).id("empty");
        }
        ui.list("list", |ui| {
            for (i, p) in list.iter().enumerate() {
                ui.item(&format!("p_{}", key_part(&p.id)), |ui| {
                    let file_id = p
                        .photometry_file_reference
                        .as_ref()
                        .map(|r| r.file_id.clone())
                        .unwrap_or_default();
                    let file_name = files
                        .iter()
                        .find(|(id, _)| *id == file_id)
                        .map(|(_, n)| n.clone())
                        .unwrap_or_default();
                    ui.label(format!("{} · {file_name}", p.id)).id("id");
                    let d = p.descriptive_photometry.clone().unwrap_or_default();
                    ui.grid(200.0, |ui| {
                        number_field(
                            ui,
                            "lor",
                            "LOR (%)".into(),
                            d.light_output_ratio,
                            move |value| GldfAction::SetPhotometryLightOutputRatio {
                                index: i,
                                value,
                            },
                        );
                        number_field(
                            ui,
                            "efficacy",
                            "lm/W".into(),
                            d.luminous_efficacy,
                            move |value| GldfAction::SetPhotometryLuminousEfficacy {
                                index: i,
                                value,
                            },
                        );
                        number_field(
                            ui,
                            "dff",
                            "DFF (%)".into(),
                            d.downward_flux_fraction,
                            move |value| GldfAction::SetPhotometryDownwardFluxFraction {
                                index: i,
                                value,
                            },
                        );
                        number_field(
                            ui,
                            "dlor",
                            "DLOR (%)".into(),
                            d.downward_light_output_ratio,
                            move |value| GldfAction::SetPhotometryDownwardLOR { index: i, value },
                        );
                        number_field(
                            ui,
                            "ulor",
                            "ULOR (%)".into(),
                            d.upward_light_output_ratio,
                            move |value| GldfAction::SetPhotometryUpwardLOR { index: i, value },
                        );
                        number_field(
                            ui,
                            "cutoff",
                            "Cut-off (°)".into(),
                            d.cut_off_angle,
                            move |value| GldfAction::SetPhotometryCutOffAngle { index: i, value },
                        );
                        number_field(
                            ui,
                            "luminance",
                            "cd/m²".into(),
                            d.luminaire_luminance.map(f64::from),
                            move |v| GldfAction::SetPhotometryLuminaireLuminance {
                                index: i,
                                value: v.map(|v| v.round() as i32),
                            },
                        );
                        option_field(
                            ui,
                            "cie",
                            "CIE flux code".into(),
                            d.cie_flux_code.as_ref(),
                            move |value| GldfAction::SetPhotometryCieFluxCode { index: i, value },
                        );
                        option_field(
                            ui,
                            "code",
                            "Photometric code".into(),
                            d.photometric_code.as_ref(),
                            move |value| GldfAction::SetPhotometryPhotometricCode {
                                index: i,
                                value,
                            },
                        );
                        option_field(
                            ui,
                            "bug",
                            "BUG".into(),
                            d.light_distribution_bug_rating.as_ref(),
                            move |value| GldfAction::SetPhotometryBugRating { index: i, value },
                        );
                    })
                    .id("fields");
                    let id = p.id.clone();
                    ui.row(|ui| {
                        if !file_id.is_empty() {
                            let (fid, name) = (file_id.clone(), file_name.clone());
                            ui.button("open_in_app", &t.open_in_app)
                                .on_press(move |m, cx| {
                                    let bytes = super::embedded(&m.doc().state, &fid).cloned();
                                    if let Some(bytes) = bytes {
                                        match cx.env.app.open_file(&name, &bytes) {
                                            Ok(_) => cx.effect(Effect::Navigate {
                                                route: "diagrams".into(),
                                                link: Vec::new(),
                                            }),
                                            Err(e) => m.notice = Some((Tone::Error, e)),
                                        }
                                    }
                                });
                        }
                        ui.button("remove", g("gldf.photometry.remove", lang))
                            .confirm(fill(
                                &g("gldf.photometry.remove_confirm", lang),
                                &[("{id}", id.clone())],
                            ))
                            .on_press(move |m, _| {
                                m.apply(GldfAction::RemovePhotometry { id: id.clone() })
                            });
                    })
                    .wrap()
                    .id("actions");
                })
                .vertical();
            }
        })
        .hook("gldf-photometries")
        .fact("photometries", list.len());
    }

    /// The scope of the properties' pages: the product or one variant.
    pub(super) fn scope_choice(&self, ui: &mut Ui<'_, Self>, env: &Env) -> Scope {
        let lang = env.lang.as_str();
        let doc = self.doc();
        let text_lang = doc.state.active_language.clone();
        let variants: Vec<(String, String)> = doc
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
                        (
                            v.id.clone(),
                            if name.is_empty() { v.id.clone() } else { name },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        drop(doc);
        let mut options = vec![Opt::new("product", g("gldf.scope.product", lang))];
        for (i, (id, name)) in variants.iter().enumerate() {
            options.push(Opt::new(
                format!("v{i}"),
                fill(
                    &g("gldf.scope.variant", lang),
                    &[("{id}", format!("{name} ({id})"))],
                ),
            ));
        }
        let scope = self.scope.filter(|i| *i < variants.len());
        let value = scope.map_or("product".to_string(), |i| format!("v{i}"));
        ui.choice("scope", &env.locale.ui.gldf.scope, &value, options)
            .on_change(|m, key, _| {
                m.scope = key.strip_prefix('v').and_then(|i| i.parse().ok());
            });
        match scope {
            Some(i) => Scope::Variant(i),
            None => Scope::Product,
        }
    }

    pub(super) fn scope_index(scope: &Scope) -> Option<usize> {
        match scope {
            Scope::Variant(i) => Some(*i),
            _ => None,
        }
    }

    pub(super) fn electrical_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let scope = self.scope_choice(ui, env);
        let e = {
            let doc = self.doc();
            attributes(&doc.state.product, Self::scope_index(&scope))
                .and_then(|a| a.electrical.clone())
                .unwrap_or_default()
        };
        ui.hint(g("gldf.electrical.description", lang)).id("about");
        ui.grid(220.0, |ui| {
            use gldf_rs::validation::xsd_enums::{ELECTRICAL_SAFETY_CLASSES, IP_CODES};
            let none = g("gldf.common.none", lang);
            let s = scope;
            listed_field(
                ui,
                "safety_class",
                g("gldf.electrical.safety_class", lang),
                e.electrical_safety_class.as_ref(),
                ELECTRICAL_SAFETY_CLASSES,
                &none,
                move |v| GldfAction::SetElectricalSafetyClass(s, v),
            );
            let s = scope;
            listed_field(
                ui,
                "ip_code",
                g("gldf.electrical.ip_code", lang),
                e.ingress_protection_ip_code.as_ref(),
                IP_CODES,
                &none,
                move |v| GldfAction::SetIngressProtectionIPCode(s, v),
            );
            let s = scope;
            number_field(
                ui,
                "power_factor",
                g("gldf.electrical.power_factor", lang),
                e.power_factor,
                move |v| GldfAction::SetPowerFactor(s, v),
            );
            let s = scope;
            option_field(
                ui,
                "light_distribution",
                g("gldf.electrical.light_distribution", lang),
                e.light_distribution.as_ref(),
                move |v| GldfAction::SetLightDistribution(s, v),
            );
            let s = scope;
            option_field(
                ui,
                "switching_capacity",
                g("gldf.electrical.switching_capacity", lang),
                e.switching_capacity.as_ref(),
                move |v| GldfAction::SetSwitchingCapacity(s, v),
            );
        })
        .id("fields")
        .hook("gldf-electrical");
        let s = scope;
        ui.toggle(
            "clo",
            g("gldf.electrical.clo", lang),
            e.constant_light_output.unwrap_or(false),
        )
        .help(g("gldf.electrical.clo_help", lang))
        .on_change(move |m, on, _| m.apply(GldfAction::SetConstantLightOutput(s, Some(on))));
    }

    pub(super) fn mechanical_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let scope = self.scope_choice(ui, env);
        let mech = {
            let doc = self.doc();
            attributes(&doc.state.product, Self::scope_index(&scope))
                .and_then(|a| a.mechanical.clone())
                .unwrap_or_default()
        };
        let size = mech.product_size.clone();
        ui.hint(g("gldf.mechanical.description", lang)).id("about");
        ui.grid(200.0, |ui| {
            use gldf_rs::validation::xsd_enums::{IK_RATINGS, PRODUCT_FORMS};
            let none = g("gldf.common.none", lang);
            let s = scope;
            listed_field(
                ui,
                "ik",
                "IK".into(),
                mech.ik_rating.as_ref(),
                IK_RATINGS,
                &none,
                move |v| GldfAction::SetMechanicalIKRating(s, v),
            );
            let s = scope;
            listed_field(
                ui,
                "form",
                g("gldf.common.type", lang),
                mech.product_form.as_ref(),
                PRODUCT_FORMS,
                &none,
                move |v| GldfAction::SetMechanicalProductForm(s, v),
            );
            let s = scope;
            number_field(ui, "weight", "kg".into(), mech.weight, move |v| {
                GldfAction::SetMechanicalWeight(s, v)
            });
            for (id, label, value) in [
                ("length", "L (mm)", size.as_ref().map(|s| s.length)),
                ("width", "W (mm)", size.as_ref().map(|s| s.width)),
                ("height", "H (mm)", size.as_ref().map(|s| s.height)),
            ] {
                let s = scope;
                number_field(ui, id, label.into(), value.map(f64::from), move |v| {
                    let v = v.map(|v| v.round() as i32);
                    match id {
                        "length" => GldfAction::SetMechanicalLength(s, v),
                        "width" => GldfAction::SetMechanicalWidth(s, v),
                        _ => GldfAction::SetMechanicalHeight(s, v),
                    }
                });
            }
        })
        .id("fields")
        .hook("gldf-mechanical");
    }

    pub(super) fn applications_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let scope = self.scope_choice(ui, env);
        let marketing = {
            let doc = self.doc();
            attributes(&doc.state.product, Self::scope_index(&scope))
                .and_then(|a| a.marketing.clone())
                .unwrap_or_default()
        };
        let applications = marketing
            .applications
            .map(|a| a.application)
            .unwrap_or_default();
        let labels = marketing.labels.map(|l| l.label).unwrap_or_default();
        ui.hint(g("gldf.applications.description", lang))
            .id("about");
        for (part, title, items) in [
            (
                "applications",
                g("gldf.applications.title", lang),
                &applications,
            ),
            ("labels", g("gldf.labels.title", lang), &labels),
        ] {
            ui.section(part, title, |ui| {
                if items.is_empty() {
                    ui.hint(g("gldf.common.empty", lang)).id("empty");
                }
                ui.list("list", |ui| {
                    for (i, item) in items.iter().enumerate() {
                        ui.item(&format!("i{i}"), |ui| {
                            ui.row(|ui| {
                                ui.label(item).id("name");
                                let s = scope;
                                ui.button("remove", g("gldf.common.remove", lang)).on_press(
                                    move |m, _| {
                                        m.apply(if part == "applications" {
                                            GldfAction::RemoveApplication(s, i)
                                        } else {
                                            GldfAction::RemoveLabel(s, i)
                                        })
                                    },
                                );
                            })
                            .id("line");
                        });
                    }
                });
                let draft = if part == "applications" {
                    &self.new_application
                } else {
                    &self.new_label
                };
                if part == "labels" {
                    use gldf_rs::validation::xsd_enums::LABELS;
                    let s = scope;
                    let mut options = vec![Opt::new("", g("gldf.labels.add_canonical", lang))];
                    options.extend(
                        LABELS
                            .iter()
                            .filter(|l| !items.iter().any(|i| i == *l))
                            .map(|l| Opt::new(*l, *l)),
                    );
                    ui.choice("new", g("gldf.common.add", lang), "", options)
                        .on_change(move |m, key, _| {
                            if !key.is_empty() {
                                m.apply(GldfAction::AddLabel(s, key.to_string()));
                            }
                        });
                    return;
                }
                ui.row(|ui| {
                    ui.text("new", g("gldf.common.value", lang), draft)
                        .on_change(move |m, text, _| {
                            if part == "applications" {
                                m.new_application = text.to_string();
                            } else {
                                m.new_label = text.to_string();
                            }
                        });
                    let s = scope;
                    ui.button("add", g("gldf.common.add", lang))
                        .enabled(!draft.trim().is_empty())
                        .on_press(move |m, _| {
                            if part == "applications" {
                                let v = std::mem::take(&mut m.new_application);
                                m.apply(GldfAction::AddApplication(s, v.trim().to_string()));
                            } else {
                                let v = std::mem::take(&mut m.new_label);
                                m.apply(GldfAction::AddLabel(s, v.trim().to_string()));
                            }
                        });
                })
                .wrap()
                .id("add_row");
            })
            .fact("n", items.len());
        }
    }

    pub(super) fn validation_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        ui.choice(
            "schema",
            g("gldf.validation.schema", lang),
            if self.rc3 { "rc3" } else { "rc4" },
            vec![Opt::new("rc4", "rc-4"), Opt::new("rc3", "rc-3")],
        )
        .segmented()
        .on_change(|m, key, _| m.rc3 = key == "rc3");
        let Some((_, _, report)) = &self.report else {
            return;
        };
        if let Some(e) = &report.xsd_error {
            ui.notice("xsd_error", e).tone(Tone::Warning);
        }
        if report.is_clean() {
            ui.notice("clean", g("gldf.validation.clean", lang))
                .tone(Tone::Good)
                .fact("errors", 0)
                .hook("gldf-validation");
            return;
        }
        ui.grid(150.0, |ui| {
            for (id, key, n, tone) in [
                (
                    "errors",
                    "gldf.validation.errors",
                    report.errors.len(),
                    Tone::Error,
                ),
                ("xsd", "gldf.validation.xsd", report.xsd.len(), Tone::Error),
                (
                    "warnings",
                    "gldf.validation.warnings",
                    report.warnings.len(),
                    Tone::Warning,
                ),
                (
                    "notes",
                    "gldf.validation.notes",
                    report.info.len(),
                    Tone::Normal,
                ),
            ] {
                ui.value(id, g(key, lang), n.to_string())
                    .card()
                    .tone(if n > 0 { tone } else { Tone::Normal })
                    .fact("n", n);
            }
        })
        .id("counts")
        .hook("gldf-validation");
        let columns = || {
            vec![
                crate::ui::Column::new("where", "XPath"),
                crate::ui::Column::new("what", g("gldf.common.value", lang)),
            ]
        };
        for (id, key, rows, tone) in [
            (
                "error_rows",
                "gldf.validation.errors",
                &report.errors,
                Tone::Error,
            ),
            ("xsd_rows", "gldf.validation.xsd", &report.xsd, Tone::Error),
            (
                "warning_rows",
                "gldf.validation.warnings",
                &report.warnings,
                Tone::Warning,
            ),
            (
                "note_rows",
                "gldf.validation.notes",
                &report.info,
                Tone::Normal,
            ),
        ] {
            if rows.is_empty() {
                continue;
            }
            ui.heading(g(key, lang)).id(&format!("{id}_title"));
            let rows = rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    crate::ui::Row::new(
                        format!("r{i}"),
                        vec![r.location.clone(), r.message.clone()],
                    )
                    .tone(tone)
                })
                .collect();
            ui.table(id, columns(), rows);
        }
    }

    pub(super) fn marketing_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let scope = self.scope_choice(ui, env);
        let (marketing, text_lang) = {
            let doc = self.doc();
            (
                attributes(&doc.state.product, Self::scope_index(&scope))
                    .and_then(|a| a.marketing.clone())
                    .unwrap_or_default(),
                doc.state.active_language.clone(),
            )
        };
        ui.hint(g("gldf.marketing.description", lang)).id("about");
        let remove = g("gldf.common.remove", lang);

        // housing colours: a RAL number and a name in the texts' language
        let colours = marketing
            .housing_colors
            .map(|h| h.housing_color)
            .unwrap_or_default();
        ui.section(
            "colours",
            g("gldf.marketing.housing_colors.title", lang),
            |ui| {
                for (i, c) in colours.iter().enumerate() {
                    ui.item(&format!("c{i}"), |ui| {
                        let (name, ral) = (text_in(Some(&c.locale), &text_lang), c.ral);
                        let l = text_lang.clone();
                        let name_now = name.clone();
                        ui.text(
                            "ral",
                            "RAL",
                            &ral.map(|r| r.to_string()).unwrap_or_default(),
                        )
                        .on_change(move |m, text, _| {
                            let ral = text.trim().parse::<i32>().ok();
                            m.apply(GldfAction::UpdateHousingColor {
                                scope,
                                index: i,
                                ral,
                                language: l.clone(),
                                value: name_now.clone(),
                            })
                        });
                        let l = text_lang.clone();
                        ui.text("name", g("gldf.common.name", lang), &name)
                            .placeholder(g("gldf.marketing.housing_colors.name_placeholder", lang))
                            .on_change(move |m, text, _| {
                                m.apply(GldfAction::UpdateHousingColor {
                                    scope,
                                    index: i,
                                    ral,
                                    language: l.clone(),
                                    value: text.trim().to_string(),
                                })
                            });
                        ui.button("remove", &remove).on_press(move |m, _| {
                            m.apply(GldfAction::RemoveHousingColor { scope, index: i })
                        });
                    });
                }
                ui.button("add", g("gldf.marketing.housing_colors.add", lang))
                    .on_press(move |m, _| m.apply(GldfAction::AddHousingColor(scope)));
            },
        )
        .fact("n", colours.len());

        // markets: a region in the texts' language
        let markets = marketing.markets.map(|m| m.region).unwrap_or_default();
        ui.section("markets", g("gldf.marketing.markets.title", lang), |ui| {
            for (i, r) in markets.iter().enumerate() {
                ui.item(&format!("m{i}"), |ui| {
                    let l = text_lang.clone();
                    ui.text(
                        "region",
                        g("gldf.common.region", lang),
                        &text_in(Some(r), &text_lang),
                    )
                    .placeholder(g("gldf.marketing.markets.region_placeholder", lang))
                    .on_change(move |m, text, _| {
                        m.apply(GldfAction::UpdateMarketRegion {
                            scope,
                            index: i,
                            language: l.clone(),
                            value: text.trim().to_string(),
                        })
                    });
                    ui.button("remove", &remove).on_press(move |m, _| {
                        m.apply(GldfAction::RemoveMarketRegion { scope, index: i })
                    });
                });
            }
            ui.button("add", g("gldf.marketing.markets.add", lang))
                .on_press(move |m, _| m.apply(GldfAction::AddMarketRegion(scope)));
        })
        .fact("n", markets.len());

        // hyperlinks: an address and its text
        let links = marketing
            .hyperlinks
            .map(|h| h.hyperlink)
            .unwrap_or_default();
        ui.section("links", g("gldf.hyperlinks.title", lang), |ui| {
            for (i, h) in links.iter().enumerate() {
                ui.item(&format!("h{i}"), |ui| {
                    let (value, l) = (h.value.clone(), text_lang.clone());
                    ui.text("href", "URL", &h.href)
                        .on_change(move |m, text, _| {
                            m.apply(GldfAction::UpdateHyperlink {
                                scope,
                                index: i,
                                href: text.trim().to_string(),
                                language: Some(l.clone()),
                                region: None,
                                country_code: None,
                                value: value.clone(),
                            })
                        });
                    let (href, l) = (h.href.clone(), text_lang.clone());
                    ui.text("text", g("gldf.common.value", lang), &h.value)
                        .on_change(move |m, text, _| {
                            m.apply(GldfAction::UpdateHyperlink {
                                scope,
                                index: i,
                                href: href.clone(),
                                language: Some(l.clone()),
                                region: None,
                                country_code: None,
                                value: text.trim().to_string(),
                            })
                        });
                    ui.button("remove", &remove).on_press(move |m, _| {
                        m.apply(GldfAction::RemoveHyperlink { scope, index: i })
                    });
                });
            }
            ui.button("add", g("gldf.common.add", lang))
                .on_press(move |m, _| m.apply(GldfAction::AddHyperlink(scope)));
        })
        .fact("n", links.len());

        // approval marks and design awards: free texts
        let marks = marketing
            .approval_marks
            .map(|a| a.approval_mark)
            .unwrap_or_default();
        let awards = marketing
            .design_awards
            .map(|a| a.design_award)
            .unwrap_or_default();
        for (part, title, add, items) in [
            (
                "marks",
                g("gldf.approval_marks.title", lang),
                g("gldf.approval_marks.add", lang),
                &marks,
            ),
            (
                "awards",
                g("gldf.marketing.design_awards.title", lang),
                g("gldf.marketing.design_awards.add", lang),
                &awards,
            ),
        ] {
            ui.section(part, title, |ui| {
                for (i, item) in items.iter().enumerate() {
                    ui.item(&format!("i{i}"), |ui| {
                        ui.text("value", g("gldf.common.value", lang), item)
                            .on_change(move |m, text, _| {
                                let value = text.trim().to_string();
                                m.apply(if part == "marks" {
                                    GldfAction::UpdateApprovalMark {
                                        scope,
                                        index: i,
                                        value,
                                    }
                                } else {
                                    GldfAction::UpdateDesignAward {
                                        scope,
                                        index: i,
                                        value,
                                    }
                                })
                            });
                        ui.button("remove", &remove).on_press(move |m, _| {
                            m.apply(if part == "marks" {
                                GldfAction::RemoveApprovalMark { scope, index: i }
                            } else {
                                GldfAction::RemoveDesignAward { scope, index: i }
                            })
                        });
                    });
                }
                ui.button("add", add).on_press(move |m, _| {
                    m.apply(if part == "marks" {
                        GldfAction::AddApprovalMark(scope)
                    } else {
                        GldfAction::AddDesignAward(scope)
                    })
                });
            })
            .fact("n", items.len());
        }
    }

    pub(super) fn geometry_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let doc = self.doc();
        let p = &doc.state.product;
        let text_lang = doc.state.active_language.clone();
        let simple = p
            .general_definitions
            .geometries
            .as_ref()
            .map(|g| g.simple_geometry.clone())
            .unwrap_or_default();
        let variants = p
            .product_definitions
            .variants
            .as_ref()
            .map(|v| v.variant.clone())
            .unwrap_or_default();
        let emitters: Vec<String> = p
            .general_definitions
            .emitters
            .as_ref()
            .map(|e| e.emitter.iter().map(|e| e.id.clone()).collect())
            .unwrap_or_default();
        drop(doc);
        let models = self.leos.1.clone();
        ui.hint(g("gldf.geometries.description", lang)).id("about");

        // the simple shapes
        ui.section("simple", g("gldf.geometries.title", lang), |ui| {
            if simple.is_empty() && models.is_empty() {
                ui.hint(g("gldf.geometries.empty", lang)).id("empty");
            }
            for s in &simple {
                ui.item(&format!("s_{}", key_part(&s.id)), |ui| {
                    let shape = if let Some(c) = s.cuboid.first() {
                        format!(
                            "▭ {} × {} × {} mm",
                            c.width.first().copied().unwrap_or(0),
                            c.length.first().copied().unwrap_or(0),
                            c.height.first().copied().unwrap_or(0)
                        )
                    } else if let Some(c) = s.cylinder.first() {
                        format!(
                            "◯ Ø {} × {} mm",
                            c.diameter.first().copied().unwrap_or(0),
                            c.height.first().cloned().unwrap_or_default()
                        )
                    } else {
                        String::new()
                    };
                    ui.label(format!("{} · {shape}", s.id)).id("about");
                    let id = s.id.clone();
                    ui.button("remove", g("gldf.common.remove", lang))
                        .on_press(move |m, _| {
                            m.apply(GldfAction::RemoveSimpleGeometry { id: id.clone() })
                        });
                });
            }
            let mm = |t: &str| parse_number(t).map(|v| v.round() as i32).filter(|v| *v > 0);
            ui.row(|ui| {
                let (w, l, h) = &self.cuboid;
                ui.text("cuboid_w", "W (mm)", w)
                    .on_change(|m, t, _| m.cuboid.0 = t.trim().into());
                ui.text("cuboid_l", "L (mm)", l)
                    .on_change(|m, t, _| m.cuboid.1 = t.trim().into());
                ui.text("cuboid_h", "H (mm)", h)
                    .on_change(|m, t, _| m.cuboid.2 = t.trim().into());
                ui.button("add_cuboid", "+ ▭")
                    .enabled(mm(w).is_some() && mm(l).is_some() && mm(h).is_some())
                    .on_press(move |m, _| {
                        let (w, l, h) = m.cuboid.clone();
                        if let (Some(w), Some(l), Some(h)) = (mm(&w), mm(&l), mm(&h)) {
                            m.apply(GldfAction::AddSimpleGeometryCuboid {
                                width_mm: w,
                                length_mm: l,
                                height_mm: h,
                            });
                        }
                    });
            })
            .wrap()
            .id("cuboid_row");
            ui.row(|ui| {
                let (d, h) = &self.cylinder;
                ui.text("cylinder_d", "Ø (mm)", d)
                    .on_change(|m, t, _| m.cylinder.0 = t.trim().into());
                ui.text("cylinder_h", "H (mm)", h)
                    .on_change(|m, t, _| m.cylinder.1 = t.trim().into());
                ui.button("add_cylinder", "+ ◯")
                    .enabled(mm(d).is_some() && mm(h).is_some())
                    .on_press(move |m, _| {
                        let (d, h) = m.cylinder.clone();
                        if let (Some(d), Some(h)) = (mm(&d), mm(&h)) {
                            m.apply(GldfAction::AddSimpleGeometryCylinder {
                                plane: None,
                                diameter_mm: d,
                                height_mm: h,
                            });
                        }
                    });
            })
            .wrap()
            .id("cylinder_row");
        })
        .fact("simple", simple.len())
        .fact("models", models.len());

        // the 3D models: a picture that turns when dragged
        let model_files: Vec<(String, String)> = {
            let doc = self.doc();
            doc.state
                .product
                .general_definitions
                .geometries
                .as_ref()
                .map(|g| {
                    g.model_geometry
                        .iter()
                        .filter_map(|m| {
                            m.geometry_file_reference
                                .first()
                                .map(|r| (m.id.clone(), r.file_id.clone()))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        if let Some(first) = model_files.first() {
            let t = &env.locale.ui.gldf;
            let shown = model_files
                .iter()
                .find(|(id, _)| *id == self.model_shown)
                .unwrap_or(first)
                .clone();
            ui.section("models", &t.model_3d, |ui| {
                if model_files.len() > 1 {
                    let opts = model_files
                        .iter()
                        .map(|(id, _)| Opt::new(id, format!("🧊 {id}")))
                        .collect();
                    ui.choice("model", &t.model_3d, &shown.0, opts)
                        .on_change(|m, key, _| m.model_shown = key.to_string());
                }
                self.l3d_picture(ui, "picture", &shown.1, env);
            });
        }

        // each variant: which geometry, its light-emitting objects' emitters
        if variants.is_empty() {
            return;
        }
        let mut options = vec![Opt::new("", g("gldf.common.none", lang))];
        options.extend(
            simple
                .iter()
                .map(|s| Opt::new(format!("s:{}", s.id), format!("▭ {}", s.id))),
        );
        options.extend(
            models
                .iter()
                .map(|(id, _)| Opt::new(format!("m:{id}"), format!("🧊 {id}"))),
        );
        let emitter_opts: Vec<Opt> = emitters.iter().map(|e| Opt::new(e, e)).collect();
        let first_emitter = emitters.first().cloned().unwrap_or_default();
        ui.section("variants", g("gldf.nav.variants", lang), |ui| {
            for (i, v) in variants.iter().enumerate() {
                let geometry = v.geometry.clone().unwrap_or_default();
                let chosen = match (
                    &geometry.simple_geometry_reference,
                    &geometry.model_geometry_reference,
                ) {
                    (Some(s), _) => format!("s:{}", s.geometry_id),
                    (_, Some(m)) => format!("m:{}", m.geometry_id),
                    _ => String::new(),
                };
                let name = text_in(v.name.as_ref(), &text_lang);
                let title = if name.is_empty() { v.id.clone() } else { name };
                ui.item(&format!("v_{}", key_part(&v.id)), |ui| {
                    let known = models.clone();
                    let first = first_emitter.clone();
                    ui.choice("geometry", &title, &chosen, options.clone())
                        .on_change(move |m, key, _| {
                            let action = if let Some(id) = key.strip_prefix("s:") {
                                GldfAction::SetVariantGeometrySimple {
                                    variant_idx: i,
                                    geometry_id: id.to_string(),
                                    emitter_id: first.clone(),
                                }
                            } else if let Some(id) = key.strip_prefix("m:") {
                                let parts = known
                                    .iter()
                                    .find(|(g, _)| g == id)
                                    .map(|(_, p)| p.clone())
                                    .unwrap_or_default();
                                GldfAction::SetVariantGeometryModel {
                                    variant_idx: i,
                                    geometry_id: id.to_string(),
                                    bindings: parts
                                        .into_iter()
                                        .map(|part| gldf_rs_editor::ModelEmitterBinding {
                                            emitter_id: first.clone(),
                                            external_name: part,
                                            target_model_type: None,
                                        })
                                        .collect(),
                                }
                            } else {
                                GldfAction::ClearVariantGeometry { variant_idx: i }
                            };
                            m.apply(action);
                        });
                    // a simple shape: the emitter it carries
                    if let Some(s) = &geometry.simple_geometry_reference {
                        let geometry_id = s.geometry_id.clone();
                        ui.choice(
                            "emitter",
                            g("gldf.nav.emitters", lang),
                            &s.emitter_id,
                            emitter_opts.clone(),
                        )
                        .on_change(move |m, key, _| {
                            m.apply(GldfAction::SetVariantGeometrySimple {
                                variant_idx: i,
                                geometry_id: geometry_id.clone(),
                                emitter_id: key.to_string(),
                            })
                        });
                    }
                    // a 3D model: an emitter for each light-emitting object
                    if let Some(model) = &geometry.model_geometry_reference {
                        let bound: Vec<(String, String)> = model
                            .emitter_reference
                            .iter()
                            .map(|r| (r.emitter_object_external_name.clone(), r.emitter_id.clone()))
                            .collect();
                        let parts = models
                            .iter()
                            .find(|(g, _)| *g == model.geometry_id)
                            .map(|(_, p)| p.clone())
                            .unwrap_or_default();
                        for (k, part) in parts.iter().enumerate() {
                            let now = bound
                                .iter()
                                .find(|(p, _)| p == part)
                                .map(|(_, e)| e.clone())
                                .unwrap_or_default();
                            let (geometry_id, parts, bound) =
                                (model.geometry_id.clone(), parts.clone(), bound.clone());
                            ui.choice(&format!("leo{k}"), part, &now, emitter_opts.clone())
                                .on_change(move |m, key, _| {
                                    let bindings = parts
                                        .iter()
                                        .map(|p| gldf_rs_editor::ModelEmitterBinding {
                                            emitter_id: if p == &parts[k] {
                                                key.to_string()
                                            } else {
                                                bound
                                                    .iter()
                                                    .find(|(b, _)| b == p)
                                                    .map(|(_, e)| e.clone())
                                                    .unwrap_or_else(|| key.to_string())
                                            },
                                            external_name: p.clone(),
                                            target_model_type: None,
                                        })
                                        .collect();
                                    m.apply(GldfAction::SetVariantGeometryModel {
                                        variant_idx: i,
                                        geometry_id: geometry_id.clone(),
                                        bindings,
                                    })
                                });
                        }
                    }
                })
                .vertical()
                .fact("geometry", &chosen);
            }
        });
    }

    pub(super) fn pictures_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        const TYPES: [&str; 4] = [
            "Product Picture",
            "Application Picture",
            "Technical Sketch",
            "Other",
        ];
        let lang = env.lang.as_str();
        let scope = self.scope_choice(ui, env);
        let (pictures, files) = {
            let doc = self.doc();
            let p = &doc.state.product;
            let pictures = match Self::scope_index(&scope) {
                None => p
                    .product_definitions
                    .product_meta_data
                    .as_ref()
                    .and_then(|m| m.pictures.clone()),
                Some(i) => p
                    .product_definitions
                    .variants
                    .as_ref()
                    .and_then(|v| v.variant.get(i))
                    .and_then(|v| v.pictures.clone()),
            }
            .map(|p| p.image)
            .unwrap_or_default();
            let files: Vec<(String, String)> = p
                .general_definitions
                .files
                .file
                .iter()
                .filter(|f| f.content_type.starts_with("image/"))
                .map(|f| (f.id.clone(), f.file_name.clone()))
                .collect();
            (pictures, files)
        };
        ui.hint(g("gldf.pictures.description", lang)).id("about");
        if pictures.is_empty() {
            ui.hint(g("gldf.pictures.empty", lang)).id("empty");
        }
        let file_opts: Vec<Opt> = files
            .iter()
            .map(|(id, name)| Opt::new(id, format!("{name} ({id})")))
            .collect();
        let type_opts: Vec<Opt> = TYPES.iter().map(|t| Opt::new(*t, *t)).collect();
        ui.list("list", |ui| {
            for (i, pic) in pictures.iter().enumerate() {
                ui.item(&format!("p{i}"), |ui| {
                    let kind = pic.image_type.clone();
                    ui.choice(
                        "file",
                        g("gldf.common.file_name", lang),
                        &pic.file_id,
                        file_opts.clone(),
                    )
                    .on_change(move |m, key, _| {
                        m.apply(GldfAction::UpdateProductMetaPicture {
                            scope,
                            index: i,
                            file_id: key.to_string(),
                            image_type: kind.clone(),
                        })
                    });
                    let file = pic.file_id.clone();
                    ui.choice(
                        "type",
                        g("gldf.common.type", lang),
                        &pic.image_type,
                        type_opts.clone(),
                    )
                    .on_change(move |m, key, _| {
                        m.apply(GldfAction::UpdateProductMetaPicture {
                            scope,
                            index: i,
                            file_id: file.clone(),
                            image_type: key.to_string(),
                        })
                    });
                    ui.button("remove", g("gldf.common.remove", lang))
                        .on_press(move |m, _| {
                            m.apply(GldfAction::RemoveProductMetaPicture { scope, index: i })
                        });
                })
                .wrap();
            }
        })
        .fact("pictures", pictures.len())
        .hook("gldf-pictures");
        match files.first() {
            Some((first, _)) => {
                let first = first.clone();
                ui.button("add", g("gldf.common.add", lang))
                    .on_press(move |m, _| {
                        m.apply(GldfAction::AddProductMetaPicture {
                            scope,
                            file_id: first.clone(),
                            image_type: TYPES[0].into(),
                        })
                    });
            }
            None => {
                ui.hint(&env.locale.ui.gldf.files_hint).id("no_images");
            }
        }
    }

    pub(super) fn mountings_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        use gldf_rs::gldf::{
            FreeStanding, Mountings, Pendant, PoleIntegrated, PoleTop, Recessed, SurfaceMounted,
            Wall, WorkingPlane,
        };
        let lang = env.lang.as_str();
        let scope = self.scope_choice(ui, env);
        let Some(i) = Self::scope_index(&scope) else {
            ui.hint(g("gldf.mountings.description", lang)).id("about");
            return;
        };
        let m = {
            let doc = self.doc();
            doc.state
                .product
                .product_definitions
                .variants
                .as_ref()
                .and_then(|v| v.variant.get(i))
                .and_then(|v| v.mountings.clone())
                .unwrap_or_default()
        };
        ui.hint(g("gldf.mountings.description", lang)).id("about");
        // every change replaces the variant's mountings (none left: none)
        fn set(m: &mut GldfEditor, i: usize, mountings: Mountings) {
            let empty = mountings.ceiling.is_none()
                && mountings.wall.is_none()
                && mountings.working_plane.is_none()
                && mountings.ground.is_none();
            m.apply(GldfAction::SetVariantMountings {
                index: i,
                payload: (!empty).then(|| Box::new(mountings)),
            });
        }
        let recessed = |depth: i32| Recessed {
            recessed_depth: depth,
            rectangular_cutout: None,
            circular_cutout: None,
        };
        let mm = |v: Option<i32>| number_text(v.map(f64::from));
        let ceiling = m.ceiling.clone().unwrap_or_default();
        let wall = m.wall.clone();
        let ground = m.ground.clone().unwrap_or_default();

        ui.section("ceiling", g("gldf.mountings.ceiling", lang), |ui| {
            let base = m.clone();
            ui.toggle(
                "recessed",
                g("gldf.mountings.recessed", lang),
                ceiling.recessed.is_some(),
            )
            .on_change(move |e, on, _| {
                let mut n = base.clone();
                let mut c = n.ceiling.clone().unwrap_or_default();
                c.recessed = on.then(|| recessed(100));
                n.ceiling = Some(c);
                tidy(&mut n);
                set(e, i, n);
            });
            if let Some(r) = &ceiling.recessed {
                let base = m.clone();
                ui.text(
                    "recessed_depth",
                    g("gldf.mountings.depth_mm", lang),
                    &mm(Some(r.recessed_depth)),
                )
                .on_change(move |e, t, _| {
                    if let Some(v) = parse_number(t) {
                        let mut n = base.clone();
                        if let Some(r) = n.ceiling.as_mut().and_then(|c| c.recessed.as_mut()) {
                            r.recessed_depth = v.round() as i32;
                        }
                        set(e, i, n);
                    }
                });
            }
            let base = m.clone();
            ui.toggle(
                "surface",
                g("gldf.mountings.surface_mounted", lang),
                ceiling.surface_mounted.is_some(),
            )
            .on_change(move |e, on, _| {
                let mut n = base.clone();
                let mut c = n.ceiling.clone().unwrap_or_default();
                c.surface_mounted = on.then_some(SurfaceMounted {});
                n.ceiling = Some(c);
                tidy(&mut n);
                set(e, i, n);
            });
            let base = m.clone();
            ui.toggle(
                "pendant",
                g("gldf.mountings.pendant", lang),
                ceiling.pendant.is_some(),
            )
            .on_change(move |e, on, _| {
                let mut n = base.clone();
                let mut c = n.ceiling.clone().unwrap_or_default();
                c.pendant = on.then_some(Pendant {
                    pendant_length: 1000,
                });
                n.ceiling = Some(c);
                tidy(&mut n);
                set(e, i, n);
            });
            if let Some(p) = &ceiling.pendant {
                let base = m.clone();
                ui.text(
                    "pendant_length",
                    g("gldf.mountings.length_mm", lang),
                    &mm(Some(p.pendant_length)),
                )
                .on_change(move |e, t, _| {
                    if let Some(v) = parse_number(t) {
                        let mut n = base.clone();
                        if let Some(p) = n.ceiling.as_mut().and_then(|c| c.pendant.as_mut()) {
                            p.pendant_length = v.round() as i32;
                        }
                        set(e, i, n);
                    }
                });
            }
        });

        ui.section("wall", g("gldf.mountings.wall", lang), |ui| {
            let base = m.clone();
            ui.toggle("on", g("gldf.mountings.wall", lang), wall.is_some())
                .on_change(move |e, on, _| {
                    let mut n = base.clone();
                    n.wall = on.then_some(Wall {
                        mounting_height: 2500,
                        recessed: None,
                        surface_mounted: Some(SurfaceMounted {}),
                    });
                    set(e, i, n);
                });
            if let Some(w) = &wall {
                let base = m.clone();
                ui.text(
                    "height",
                    g("gldf.mountings.mounting_height_mm", lang),
                    &mm(Some(w.mounting_height)),
                )
                .on_change(move |e, t, _| {
                    if let Some(v) = parse_number(t) {
                        let mut n = base.clone();
                        if let Some(w) = n.wall.as_mut() {
                            w.mounting_height = v.round() as i32;
                        }
                        set(e, i, n);
                    }
                });
                let base = m.clone();
                ui.toggle(
                    "recessed",
                    g("gldf.mountings.recessed", lang),
                    w.recessed.is_some(),
                )
                .on_change(move |e, on, _| {
                    let mut n = base.clone();
                    if let Some(w) = n.wall.as_mut() {
                        w.recessed = on.then(|| recessed(100));
                        w.surface_mounted = (!on).then_some(SurfaceMounted {});
                    }
                    set(e, i, n);
                });
            }
        });

        ui.section("ground", g("gldf.mountings.ground", lang), |ui| {
            let base = m.clone();
            ui.toggle(
                "pole_top",
                g("gldf.mountings.pole_top", lang),
                ground.pole_top.is_some(),
            )
            .on_change(move |e, on, _| {
                let mut n = base.clone();
                let mut gr = n.ground.clone().unwrap_or_default();
                gr.pole_top = on.then_some(PoleTop {
                    pole_height: Some(6000),
                    pole_height_element: None,
                });
                n.ground = Some(gr);
                tidy(&mut n);
                set(e, i, n);
            });
            if let Some(p) = &ground.pole_top {
                let base = m.clone();
                ui.text(
                    "pole_height",
                    g("gldf.mountings.pole_height_mm", lang),
                    &mm(p.pole_height),
                )
                .on_change(move |e, t, _| {
                    let mut n = base.clone();
                    if let Some(p) = n.ground.as_mut().and_then(|g| g.pole_top.as_mut()) {
                        p.pole_height = parse_number(t).map(|v| v.round() as i32);
                    }
                    set(e, i, n);
                });
            }
            let base = m.clone();
            ui.toggle(
                "pole_integrated",
                g("gldf.mountings.pole_integrated", lang),
                ground.pole_integrated.is_some(),
            )
            .on_change(move |e, on, _| {
                let mut n = base.clone();
                let mut gr = n.ground.clone().unwrap_or_default();
                gr.pole_integrated = on.then_some(PoleIntegrated {
                    pole_height: Some(1000),
                    pole_height_element: None,
                });
                n.ground = Some(gr);
                tidy(&mut n);
                set(e, i, n);
            });
            let base = m.clone();
            ui.toggle(
                "free_standing",
                g("gldf.mountings.free_standing", lang),
                ground.free_standing.is_some(),
            )
            .on_change(move |e, on, _| {
                let mut n = base.clone();
                let mut gr = n.ground.clone().unwrap_or_default();
                gr.free_standing = on.then_some(FreeStanding {});
                n.ground = Some(gr);
                tidy(&mut n);
                set(e, i, n);
            });
            let base = m.clone();
            ui.toggle(
                "recessed",
                g("gldf.mountings.recessed", lang),
                ground.recessed.is_some(),
            )
            .on_change(move |e, on, _| {
                let mut n = base.clone();
                let mut gr = n.ground.clone().unwrap_or_default();
                gr.recessed = on.then(|| recessed(100));
                n.ground = Some(gr);
                tidy(&mut n);
                set(e, i, n);
            });
        });

        let base = m.clone();
        ui.toggle(
            "working_plane",
            g("gldf.mountings.working_plane", lang),
            m.working_plane.is_some(),
        )
        .help(g("gldf.mountings.working_plane_hint", lang))
        .on_change(move |e, on, _| {
            let mut n = base.clone();
            n.working_plane = on.then_some(WorkingPlane {
                free_standing: Some(FreeStanding {}),
            });
            set(e, i, n);
        });
    }

    pub(super) fn emergency_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        use gldf_rs::validation::xsd_enums::EMERGENCY_LIGHTING_TYPES;
        let lang = env.lang.as_str();
        let scope = self.scope_choice(ui, env);
        let emergency = {
            let doc = self.doc();
            attributes(&doc.state.product, Self::scope_index(&scope))
                .and_then(|a| a.emergency.clone())
                .unwrap_or_default()
        };
        ui.hint(g("gldf.emergency.description", lang)).id("about");
        let none = g("gldf.common.none", lang);
        let mut types = vec![Opt::new("", &none)];
        types.extend(EMERGENCY_LIGHTING_TYPES.iter().map(|t| Opt::new(*t, *t)));
        ui.choice(
            "type",
            g("gldf.emergency.title", lang),
            emergency
                .dedicated_emergency_lighting_type
                .as_deref()
                .unwrap_or(""),
            types,
        )
        .on_change(move |m, key, _| {
            m.apply(GldfAction::SetDedicatedEmergencyLightingType(
                scope,
                (!key.is_empty()).then(|| key.to_string()),
            ))
        });
        // the rated flux after so many hours in emergency mode
        let rows = emergency
            .duration_time_and_flux
            .map(|d| d.flux)
            .unwrap_or_default();
        ui.list("flux", |ui| {
            for (i, f) in rows.iter().enumerate() {
                ui.item(&format!("f{i}"), |ui| {
                    let (hours, flux) = (f.hours, f.value);
                    ui.text("hours", "h", &hours.to_string())
                        .on_change(move |m, t, _| {
                            if let Some(h) = parse_number(t) {
                                m.apply(GldfAction::UpdateEmergencyFlux {
                                    scope,
                                    index: i,
                                    hours: h.round() as i32,
                                    flux,
                                })
                            }
                        });
                    ui.text("lm", "lm", &flux.to_string())
                        .on_change(move |m, t, _| {
                            if let Some(v) = parse_number(t) {
                                m.apply(GldfAction::UpdateEmergencyFlux {
                                    scope,
                                    index: i,
                                    hours,
                                    flux: v.round() as i32,
                                })
                            }
                        });
                    ui.button("remove", g("gldf.common.remove", lang))
                        .on_press(move |m, _| {
                            m.apply(GldfAction::RemoveEmergencyFlux { scope, index: i })
                        });
                })
                .wrap();
            }
        })
        .fact("rows", rows.len());
        ui.button("add", g("gldf.common.add", lang))
            .on_press(move |m, _| m.apply(GldfAction::AddEmergencyFlux(scope)));
    }

    pub(super) fn sensors_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        use gldf_rs::validation::xsd_enums::{
            DETECTION_METHODS, DETECTOR_CHARACTERISTICS, DETECTOR_TYPES,
        };
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let (sensors, files) = {
            let doc = self.doc();
            let gd = &doc.state.product.general_definitions;
            (
                gd.sensors
                    .as_ref()
                    .map(|s| s.sensor.clone())
                    .unwrap_or_default(),
                gd.files
                    .file
                    .iter()
                    .filter(|f| f.content_type.starts_with("sensor/"))
                    .map(|f| (f.id.clone(), f.file_name.clone()))
                    .collect::<Vec<_>>(),
            )
        };
        ui.hint(g("gldf.sensors.description", lang)).id("about");
        if sensors.is_empty() {
            ui.hint(g("gldf.sensors.empty", lang)).id("empty");
        }
        let none = g("gldf.sensors.sensor_file_none", lang);
        let mut file_opts = vec![Opt::new("", &none)];
        file_opts.extend(
            files
                .iter()
                .map(|(id, name)| Opt::new(id, format!("{name} ({id})"))),
        );
        let opts = |list: &[&str]| list.iter().map(|v| Opt::new(*v, *v)).collect::<Vec<_>>();
        ui.list("list", |ui| {
            for (i, s) in sensors.iter().enumerate() {
                ui.item(&format!("s_{}", key_part(&s.id)), |ui| {
                    ui.label(&s.id).id("id");
                    let file = s
                        .sensor_file_reference
                        .as_ref()
                        .map(|r| r.file_id.clone())
                        .unwrap_or_default();
                    ui.choice(
                        "file",
                        g("gldf.sensors.sensor_file_label", lang),
                        &file,
                        file_opts.clone(),
                    )
                    .on_change(move |m, key, _| {
                        m.apply(GldfAction::SetSensorFileId {
                            index: i,
                            file_id: (!key.is_empty()).then(|| key.to_string()),
                        })
                    });
                    let types = s
                        .detector_types
                        .as_ref()
                        .map(|d| d.detector_type.clone())
                        .unwrap_or_default();
                    ui.choice_multi(
                        "types",
                        g("gldf.sensors.detector_type", lang),
                        types,
                        opts(DETECTOR_TYPES),
                    )
                    .on_change_multi(move |m, keys, _| {
                        m.apply(GldfAction::SetSensorDetectorTypes {
                            index: i,
                            values: keys.to_vec(),
                        })
                    });
                    let methods = s
                        .detection_methods
                        .as_ref()
                        .map(|d| d.detection_method.clone())
                        .unwrap_or_default();
                    ui.choice_multi(
                        "methods",
                        g("gldf.sensors.detection_method", lang),
                        methods,
                        opts(DETECTION_METHODS),
                    )
                    .on_change_multi(move |m, keys, _| {
                        m.apply(GldfAction::SetSensorDetectionMethods {
                            index: i,
                            values: keys.to_vec(),
                        })
                    });
                    let shapes = s
                        .detector_characteristics
                        .as_ref()
                        .map(|d| d.detector_characteristic.clone())
                        .unwrap_or_default();
                    ui.choice_multi(
                        "characteristics",
                        g("gldf.sensors.detector_characteristic", lang),
                        shapes,
                        opts(DETECTOR_CHARACTERISTICS),
                    )
                    .on_change_multi(move |m, keys, _| {
                        m.apply(GldfAction::SetSensorDetectorCharacteristics {
                            index: i,
                            values: keys.to_vec(),
                        })
                    });
                    ui.row(|ui| {
                        if !file.is_empty() {
                            let name = files
                                .iter()
                                .find(|(id, _)| *id == file)
                                .map(|(_, n)| n.clone())
                                .unwrap_or_default();
                            let fid = file.clone();
                            // the sensor in Candelabra's sensor tool
                            ui.button("open_in_app", &t.open_in_app)
                                .on_press(move |m, cx| {
                                    let bytes = super::embedded(&m.doc().state, &fid).cloned();
                                    if let Some(bytes) = bytes {
                                        match cx.env.app.open_file(&name, &bytes) {
                                            Ok(_) => cx.effect(Effect::Navigate {
                                                route: "sensors".into(),
                                                link: Vec::new(),
                                            }),
                                            Err(e) => m.notice = Some((Tone::Error, e)),
                                        }
                                    }
                                });
                        }
                        ui.button("remove", g("gldf.common.remove", lang))
                            .confirm(g("gldf.sensors.remove_confirm", lang))
                            .on_press(move |m, _| m.apply(GldfAction::RemoveSensor { index: i }));
                    })
                    .wrap()
                    .id("actions");
                })
                .vertical();
            }
        })
        .fact("sensors", sensors.len())
        .hook("gldf-sensors");
        ui.button("add", g("gldf.sensors.add", lang))
            .on_press(|m, _| m.apply(GldfAction::AddSensor));
    }

    pub(super) fn spectra_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let (spectra, sources, files, text_lang) = {
            let doc = self.doc();
            let gd = &doc.state.product.general_definitions;
            (
                gd.spectrums
                    .as_ref()
                    .map(|s| s.spectrum.clone())
                    .unwrap_or_default(),
                gd.light_sources.clone().unwrap_or_default(),
                gd.files
                    .file
                    .iter()
                    .map(|f| (f.id.clone(), f.file_name.clone()))
                    .collect::<Vec<_>>(),
                doc.state.active_language.clone(),
            )
        };
        ui.hint(g("gldf.spectra.description", lang)).id("about");
        if spectra.is_empty() {
            ui.hint(g("gldf.spectra.empty", lang)).id("empty");
        }
        ui.list("list", |ui| {
            for s in &spectra {
                ui.item(&format!("s_{}", key_part(&s.id)), |ui| {
                    let file = s
                        .spectrum_file_reference
                        .as_ref()
                        .map(|r| r.file_id.clone());
                    let name = file
                        .as_ref()
                        .and_then(|id| files.iter().find(|(f, _)| f == id))
                        .map(|(_, n)| n.clone())
                        .unwrap_or_default();
                    let points = if s.intensity.is_empty() {
                        name.clone()
                    } else {
                        format!("{} nm", s.intensity.len())
                    };
                    ui.label(format!("{} · {points}", s.id)).id("id");
                    if let Some(fid) = file {
                        // the spectrum on the luminaire in work (Spectral, Spectrum Lab …)
                        ui.button("attach", &t.open_in_app).on_press(move |m, cx| {
                            let bytes = super::embedded(&m.doc().state, &fid).cloned();
                            if let Some(bytes) = bytes {
                                let text = String::from_utf8_lossy(&bytes).into_owned();
                                match cx.env.app.attach_spectrum(&name, &text) {
                                    Ok(()) => cx.effect(Effect::Navigate {
                                        route: "spectral".into(),
                                        link: Vec::new(),
                                    }),
                                    Err(e) => m.notice = Some((Tone::Error, e)),
                                }
                            }
                        });
                    }
                })
                .wrap();
            }
        })
        .fact("spectra", spectra.len())
        .hook("gldf-spectra");
        // which spectrum each light source has
        if spectra.is_empty()
            || sources.fixed_light_source.is_empty() && sources.changeable_light_source.is_empty()
        {
            return;
        }
        let none = g("gldf.common.none", lang);
        let mut opts = vec![Opt::new("", &none)];
        opts.extend(spectra.iter().map(|s| Opt::new(&s.id, &s.id)));
        let rows: Vec<(String, String, String)> = sources
            .fixed_light_source
            .iter()
            .map(|s| {
                (
                    s.id.clone(),
                    text_in(Some(&s.name), &text_lang),
                    s.spectrum_reference
                        .as_ref()
                        .map(|r| r.spectrum_id.clone())
                        .unwrap_or_default(),
                )
            })
            .chain(sources.changeable_light_source.iter().map(|s| {
                (
                    s.id.clone(),
                    text_in(Some(&s.name), &text_lang),
                    s.spectrum_reference
                        .as_ref()
                        .map(|r| r.spectrum_id.clone())
                        .unwrap_or_default(),
                )
            }))
            .collect();
        ui.section("sources", g("gldf.nav.light_sources", lang), |ui| {
            for (k, (id, name, chosen)) in rows.iter().enumerate() {
                let label = if name.is_empty() {
                    id.clone()
                } else {
                    format!("{name} ({id})")
                };
                let id = id.clone();
                ui.choice(&format!("ls{k}"), label, chosen, opts.clone())
                    .on_change(move |m, key, _| {
                        m.apply(GldfAction::SetLightSourceSpectrum {
                            light_source_id: id.clone(),
                            spectrum_id: (!key.is_empty()).then(|| key.to_string()),
                        })
                    });
            }
        });
    }
}

/// A ceiling or ground mounting without any kind is none.
fn tidy(m: &mut gldf_rs::gldf::Mountings) {
    if m.ceiling
        .as_ref()
        .is_some_and(|c| c.recessed.is_none() && c.surface_mounted.is_none() && c.pendant.is_none())
    {
        m.ceiling = None;
    }
    if m.ground.as_ref().is_some_and(|g| {
        g.pole_top.is_none()
            && g.pole_integrated.is_none()
            && g.free_standing.is_none()
            && g.surface_mounted.is_none()
            && g.recessed.is_none()
    }) {
        m.ground = None;
    }
}

/// A light source's colour information (CCT, CRI, CCT range, colour
/// tolerances, TLCI, melanopic factor), each its own reducer action.
fn colour_fields(
    ui: &mut Ui<'_, GldfEditor>,
    source: &str,
    colour: &gldf_rs::gldf::general_definitions::lightsources::ColorInformation,
    env: &Env,
) {
    use gldf_rs::validation::xsd_enums::COLOR_TOLERANCES;
    let lang = env.lang.as_str();
    let t = &env.locale.ui.gldf;
    let whole = |v: Option<f64>| v.map(|v| v.round() as i32);
    let id = source.to_string();
    number_field(
        ui,
        "cct",
        t.cct.clone(),
        colour.correlated_color_temperature.map(f64::from),
        move |v| GldfAction::SetLightSourceCct {
            light_source_id: id.clone(),
            value: whole(v),
        },
    );
    let id = source.to_string();
    number_field(
        ui,
        "cri",
        t.cri.clone(),
        colour.color_rendering_index.map(f64::from),
        move |v| GldfAction::SetLightSourceCri {
            light_source_id: id.clone(),
            value: whole(v),
        },
    );
    let range = colour
        .color_temperature_adjusting_range
        .clone()
        .unwrap_or_default();
    let (lower, upper) = (range.lower, range.upper);
    let id = source.to_string();
    number_field(
        ui,
        "cct_from",
        t.cct_from.clone(),
        lower.map(f64::from),
        move |v| GldfAction::SetLightSourceCctRange {
            light_source_id: id.clone(),
            lower: whole(v),
            upper,
        },
    );
    let id = source.to_string();
    number_field(
        ui,
        "cct_to",
        t.cct_to.clone(),
        upper.map(f64::from),
        move |v| GldfAction::SetLightSourceCctRange {
            light_source_id: id.clone(),
            lower,
            upper: whole(v),
        },
    );
    let none = g("gldf.common.none", lang);
    let id = source.to_string();
    listed_field(
        ui,
        "tolerance_initial",
        t.tolerance_initial.clone(),
        colour.initial_color_tolerance.as_ref(),
        COLOR_TOLERANCES,
        &none,
        move |v| GldfAction::SetLightSourceInitialColorTolerance {
            light_source_id: id.clone(),
            value: v,
        },
    );
    let id = source.to_string();
    listed_field(
        ui,
        "tolerance_maintained",
        t.tolerance_maintained.clone(),
        colour.maintained_color_tolerance.as_ref(),
        COLOR_TOLERANCES,
        &none,
        move |v| GldfAction::SetLightSourceMaintainedColorTolerance {
            light_source_id: id.clone(),
            value: v,
        },
    );
    let id = source.to_string();
    number_field(
        ui,
        "tlci",
        t.tlci.clone(),
        colour.tlci.map(f64::from),
        move |v| GldfAction::SetLightSourceTlci {
            light_source_id: id.clone(),
            value: whole(v),
        },
    );
    let id = source.to_string();
    number_field(
        ui,
        "melanopic",
        t.melanopic.clone(),
        colour.melanopic_factor,
        move |v| GldfAction::SetLightSourceMelanopicFactor {
            light_source_id: id.clone(),
            value: v,
        },
    );
}

/// A light source's photometry (with its own values laid over) as LDT, IES
/// or TM-33, as gldf.icu exports it.
fn source_exports(
    ui: &mut Ui<'_, GldfEditor>,
    source: &str,
    name: &gldf_rs::gldf::LocaleFoo,
    rev: u64,
    env: &Env,
) {
    use gldf_rs::export::lightsource::{export_ies, export_ldt, export_tm33_xml};
    let base = {
        let text = text_in(Some(name), &env.lang);
        let text = if text.is_empty() {
            source.to_string()
        } else {
            text
        };
        text.chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    let formats: [(&str, &str, &str); 3] = [
        ("ldt", "LDT", "ldt"),
        ("ies", "IES", "ies"),
        ("tm33", "TM-33", "xml"),
    ];
    ui.row(|ui| {
        for (key, label, ending) in formats {
            let id = source.to_string();
            let file = ui.resource(&format!("{key}_file"), key_of(&(rev, key)), move |m, _| {
                let doc = m.doc();
                let (p, files) = (&doc.state.product, &doc.state.embedded_files);
                let made = match key {
                    "ldt" => export_ldt(p, files, &id),
                    "ies" => export_ies(p, files, &id),
                    _ => export_tm33_xml(p, files, &id),
                };
                let text = made.unwrap_or_else(|e| format!("error: {e}"));
                Resource::bytes("text/plain", text.into_bytes())
            });
            let file_name = format!("{base}.{ending}");
            ui.button(&format!("export_{key}"), format!("⬇ {label}"))
                .on_press(move |_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: file_name.clone(),
                        mime: "text/plain".into(),
                        resource: file.id.clone(),
                    })
                });
        }
    })
    .wrap()
    .id("exports");
}

impl GldfEditor {
    /// The variants that have a 3D model, the one chosen drawn in its own
    /// housing colour (gldf.icu's 3D variant view, as a picture).
    fn variant_model(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let t = &env.locale.ui.gldf;
        let with_model: Vec<(usize, String, String)> = {
            let doc = self.doc();
            let p = &doc.state.product;
            let lang = doc.state.active_language.clone();
            let file_of = |geometry: &str| {
                p.general_definitions
                    .geometries
                    .as_ref()?
                    .model_geometry
                    .iter()
                    .find(|m| m.id == geometry)?
                    .geometry_file_reference
                    .first()
                    .map(|r| r.file_id.clone())
            };
            p.product_definitions
                .variants
                .as_ref()
                .map(|v| v.variant.as_slice())
                .unwrap_or_default()
                .iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    let geometry = v.geometry.as_ref()?.model_geometry_reference.as_ref()?;
                    let file = file_of(&geometry.geometry_id)?;
                    let name = text_in(v.name.as_ref(), &lang);
                    Some((i, if name.is_empty() { v.id.clone() } else { name }, file))
                })
                .collect()
        };
        let Some(first) = with_model.first() else {
            return;
        };
        let shown = self
            .variant_3d
            .and_then(|i| with_model.iter().find(|(k, _, _)| *k == i))
            .unwrap_or(first)
            .clone();
        ui.section("model", &t.model_3d, |ui| {
            if with_model.len() > 1 {
                let options = with_model
                    .iter()
                    .map(|(i, name, _)| Opt::new(i.to_string(), name))
                    .collect();
                ui.choice(
                    "variant",
                    g("gldf.bevy.variant_picker_label", &env.lang),
                    &shown.0.to_string(),
                    options,
                )
                .on_change(|m, key, _| m.variant_3d = key.parse().ok());
            }
            self.l3d_picture_of(ui, "picture", &shown.2, Some(shown.0), env);
        })
        .collapsible();
    }
}
