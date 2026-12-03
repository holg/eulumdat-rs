//! The editor's pages: each field is one reducer action. Texts in several
//! languages are edited in the language chosen above the pages; optional
//! numbers are text fields (empty = not given).

use gldf_rs::gldf::general_definitions::lightsources::FixedLightSource;
use gldf_rs_editor::{GldfAction, Scope};

use super::{attributes, g, key_part, number_text, text_elsewhere, text_in, with_text, GldfEditor};
use crate::ui::{fill, parse_number, Effect, Env, Opt, Resource, Tone, Ui};

/// A file's size for people: "12.3 kB".
fn size_text(n: usize) -> String {
    match n {
        n if n < 1_000 => format!("{n} B"),
        n if n < 1_000_000 => format!("{:.1} kB", n as f64 / 1e3),
        n => format!("{:.1} MB", n as f64 / 1e6),
    }
}

/// A text field whose change is one action (`make` gets the new text).
fn text_field(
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
fn option_field(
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
fn number_field(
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

/// A text in the chosen language: what other languages say is the hint.
fn locale_field(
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
            .map(|f| doc.state.embedded_files.get(&f.id).map(Vec::len))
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
                                    let bytes = m.doc().state.embedded_files.get(&id).cloned();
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
                                        let bytes = m.doc().state.embedded_files.get(&id).cloned();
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
                        let id = s.id.clone();
                        number_field(
                            ui,
                            "cct",
                            t.cct.clone(),
                            colour.correlated_color_temperature.map(f64::from),
                            move |v| GldfAction::SetLightSourceCct {
                                light_source_id: id.clone(),
                                value: v.map(|v| v.round() as i32),
                            },
                        );
                        let id = s.id.clone();
                        number_field(
                            ui,
                            "cri",
                            t.cri.clone(),
                            colour.color_rendering_index.map(f64::from),
                            move |v| GldfAction::SetLightSourceCri {
                                light_source_id: id.clone(),
                                value: v.map(|v| v.round() as i32),
                            },
                        );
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
                        locale_field(
                            ui,
                            "name",
                            g("gldf.identity.product_name", lang),
                            Some(&s.name),
                            &text_lang,
                            false,
                            move |texts| GldfAction::SetChangeableLightSourceName(i, texts),
                        );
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
                    ui.label(&e.id).id("id");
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
                            })
                            .id("fields");
                        });
                    }
                    for c in &e.changeable_light_emitter {
                        ui.hint(format!(
                            "{} · {}",
                            g("gldf.emitters.kind_changeable", lang),
                            c.photometry_reference.photometry_id
                        ));
                    }
                    for s in &e.sensor_emitter {
                        ui.hint(format!(
                            "{} · {}",
                            g("gldf.emitters.kind_sensor", lang),
                            s.sensor_reference.sensor_id
                        ));
                    }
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
                                    let bytes = m.doc().state.embedded_files.get(&fid).cloned();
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
    fn scope_choice(&self, ui: &mut Ui<'_, Self>, env: &Env) -> Scope {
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

    fn scope_index(scope: &Scope) -> Option<usize> {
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
            let s = scope;
            option_field(
                ui,
                "safety_class",
                g("gldf.electrical.safety_class", lang),
                e.electrical_safety_class.as_ref(),
                move |v| GldfAction::SetElectricalSafetyClass(s, v),
            );
            let s = scope;
            option_field(
                ui,
                "ip_code",
                g("gldf.electrical.ip_code", lang),
                e.ingress_protection_ip_code.as_ref(),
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
            let s = scope;
            option_field(ui, "ik", "IK".into(), mech.ik_rating.as_ref(), move |v| {
                GldfAction::SetMechanicalIKRating(s, v)
            });
            let s = scope;
            option_field(
                ui,
                "form",
                g("gldf.common.type", lang),
                mech.product_form.as_ref(),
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
}
