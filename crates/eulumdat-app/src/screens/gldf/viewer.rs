//! The GLDF editor's File Viewer (gldf.icu's): an embedded file shown by
//! what it is: an L3D model as a picture that turns when dragged, a
//! photometry as its polar diagram, a picture as itself, a spectrum's chart,
//! a sensor's detection plan, anything else as text. The Geometries page
//! shows its 3D models with the same picture.

use std::sync::{Arc, Mutex};

use super::{embedded, g, GldfEditor};
use crate::l3d_render::{self, Colours, Model, View};
use crate::ui::node::Claims;
use crate::ui::{key_of, Effect, Env, Opt, PointerPhase, Resource, Tone, Ui};

/// The 3D model last read (its file, the document's revision).
#[derive(Default)]
pub struct L3dCache {
    key: Option<(String, u64)>,
    model: Option<Arc<Model>>,
}

pub type SharedL3d = Arc<Mutex<L3dCache>>;

/// The size the 3D pictures are drawn at (world units = pixels).
const PICTURE: (u32, u32) = (900, 600);

/// What a file is, for the viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Model,
    Photometry,
    Picture,
    Spectrum,
    Sensor,
    Text,
}

fn kind_of(content_type: &str, name: &str) -> Kind {
    let ct = content_type.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    if ct.starts_with("geo/") || name.ends_with(".l3d") {
        Kind::Model
    } else if ct.starts_with("ldc/") || name.ends_with(".ldt") || name.ends_with(".ies") {
        Kind::Photometry
    } else if ct.starts_with("image/") {
        Kind::Picture
    } else if ct.starts_with("spectrum/") || name.ends_with(".spd") || name.ends_with(".spdx") {
        Kind::Spectrum
    } else if ct.starts_with("sensor/") {
        Kind::Sensor
    } else {
        Kind::Text
    }
}

impl GldfEditor {
    /// The model of an embedded L3D file (read once per file and revision).
    pub(super) fn l3d_model(&self, file_id: &str) -> Option<Arc<Model>> {
        let rev = self.doc().rev;
        let mut cache = self.l3d.lock().unwrap_or_else(|e| e.into_inner());
        if cache
            .key
            .as_ref()
            .is_some_and(|(f, r)| f == file_id && *r == rev)
        {
            return cache.model.clone();
        }
        let model = {
            let doc = self.doc();
            embedded(&doc.state, file_id)
                .and_then(|b| l3d_render::model(b))
                .map(Arc::new)
        };
        cache.key = Some((file_id.to_string(), rev));
        cache.model = model.clone();
        model
    }

    /// The housing colour of `variant` (else of the first variant whose
    /// geometry is the model in `file_id`), else the product's: its first
    /// RAL colour, as sRGB.
    pub(super) fn housing_colour(&self, file_id: &str, variant: Option<usize>) -> Option<[f32; 3]> {
        let doc = self.doc();
        let p = &doc.state.product;
        let ral = |scope: Option<usize>| {
            super::attributes(p, scope)
                .and_then(|a| a.marketing.as_ref())
                .and_then(|m| m.housing_colors.as_ref())
                .and_then(|h| h.housing_color.iter().find_map(|c| c.ral))
        };
        // the model geometries made of this file
        let models: Vec<String> = p
            .general_definitions
            .geometries
            .as_ref()
            .map(|g| {
                g.model_geometry
                    .iter()
                    .filter(|m| {
                        m.geometry_file_reference
                            .iter()
                            .any(|r| r.file_id == file_id)
                    })
                    .map(|m| m.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let variants = p
            .product_definitions
            .variants
            .as_ref()
            .map(|v| v.variant.as_slice())
            .unwrap_or_default();
        let asked = variant.and_then(|i| ral(Some(i)));
        let of_variant = asked.or_else(|| {
            variants.iter().enumerate().find_map(|(i, v)| {
                let uses = v
                    .geometry
                    .as_ref()
                    .and_then(|g| g.model_geometry_reference.as_ref())
                    .is_some_and(|r| models.contains(&r.geometry_id));
                if uses {
                    ral(Some(i))
                } else {
                    None
                }
            })
        });
        let code = of_variant.or_else(|| ral(None))?;
        gldf_rs::ral::by_number(code).map(|e| e.rgb_f32())
    }

    /// The picture of an L3D model, turned by dragging it (the view is the
    /// editor's, the same on both pages).
    pub(super) fn l3d_picture(&self, ui: &mut Ui<'_, Self>, id: &str, file_id: &str, env: &Env) {
        self.l3d_picture_of(ui, id, file_id, None, env);
    }

    /// The same for one variant (in its housing colour).
    pub(super) fn l3d_picture_of(
        &self,
        ui: &mut Ui<'_, Self>,
        id: &str,
        file_id: &str,
        variant: Option<usize>,
        env: &Env,
    ) {
        let lang = env.lang.as_str();
        let Some(model) = self.l3d_model(file_id) else {
            ui.hint(g("gldf.bevy.no_l3d", lang))
                .id(&format!("{id}_none"));
            return;
        };
        let view = self.l3d_view;
        let rev = self.doc().rev;
        let colours = Colours {
            housing: self
                .housing_colour(file_id, variant)
                .unwrap_or(Colours::default().housing),
            ..Colours::default()
        };
        let key = key_of(&(
            file_id,
            rev,
            (view.azimuth * 10.0) as i32,
            (view.elevation * 10.0) as i32,
            (view.zoom * 100.0) as i32,
        ));
        let drawn = model.clone();
        let picture = ui.resource(id, key, move |_, _| {
            Resource::bytes("image/png", l3d_render::png(&drawn, view, PICTURE, colours))
        });
        ui.graphic(id, [0.0, 0.0, PICTURE.0 as f64, PICTURE.1 as f64])
            .image(picture)
            .claims(Claims::Drag)
            .cursor("grab")
            .height(420.0)
            .alt(&env.locale.ui.gldf.model_3d)
            .on_pointer(|m, p, _| match p.phase {
                PointerPhase::Down => m.l3d_grab = Some(([p.x, p.y], m.l3d_view)),
                PointerPhase::Move | PointerPhase::Up => {
                    if let Some((from, start)) = m.l3d_grab {
                        m.l3d_view = start.dragged((p.x - from[0]) as f32, (p.y - from[1]) as f32);
                        if p.phase == PointerPhase::Up {
                            m.l3d_grab = None;
                        }
                    }
                }
                PointerPhase::Cancel => m.l3d_grab = None,
                _ => {}
            })
            .hook("gldf-l3d")
            .fact("triangles", model.tris.len())
            .fact("leos", model.leos);
        let s = model.size_mm();
        ui.row(|ui| {
            ui.hint(format!(
                "{:.0} × {:.0} × {:.0} mm · {} △ · {} LEO",
                s[0],
                s[1],
                s[2],
                model.tris.len(),
                model.leos
            ))
            .id(&format!("{id}_about"));
            ui.hint(&env.locale.ui.gldf.drag_turn)
                .id(&format!("{id}_hint"));
            // the usual views
            let t = &env.locale.ui.gldf;
            for (key, label, az, el) in [
                ("below", &t.view_below, 35.0, -20.0),
                ("front", &t.view_front, 0.0, 0.0),
                ("side", &t.view_side, 90.0, 0.0),
                ("top", &t.view_top, 0.0, 89.0),
            ] {
                ui.button(&format!("{id}_{key}"), label)
                    .on_press(move |m, _| {
                        m.l3d_view = View {
                            azimuth: az,
                            elevation: el,
                            zoom: 1.0,
                        }
                    });
            }
        })
        .wrap()
        .id(&format!("{id}_views"));
    }

    pub(super) fn viewer_page(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let lang = env.lang.as_str();
        let t = &env.locale.ui.gldf;
        let files: Vec<(String, String, String, Option<usize>)> = {
            let doc = self.doc();
            doc.state
                .product
                .general_definitions
                .files
                .file
                .iter()
                .map(|f| {
                    (
                        f.id.clone(),
                        f.file_name.clone(),
                        f.content_type.clone(),
                        embedded(&doc.state, &f.id).map(Vec::len),
                    )
                })
                .collect()
        };
        if files.is_empty() {
            ui.hint(&t.none_yet).id("empty");
            return;
        }
        let shown = files
            .iter()
            .find(|f| f.0 == self.viewer_file)
            .or_else(|| files.iter().find(|f| f.3.is_some()))
            .unwrap_or(&files[0])
            .clone();
        let options: Vec<Opt> = files
            .iter()
            .map(|(id, name, ct, _)| {
                Opt::new(id, format!("{name} ({id})")).group(ct.split('/').next().unwrap_or(""))
            })
            .collect();
        ui.choice("file", g("gldf.common.file_name", lang), &shown.0, options)
            .hook("gldf-viewer-file")
            .on_change(|m, key, _| m.viewer_file = key.to_string());
        let (id, name, ct, size) = shown;
        ui.hint(format!(
            "{ct} · {}",
            size.map_or_else(|| g("gldf.common.unset", lang), |n| format!("{n} B"))
        ))
        .id("about");
        let Some(bytes) = embedded(&self.doc().state, &id).cloned() else {
            ui.notice("missing", &t.not_embedded).tone(Tone::Warning);
            return;
        };
        let rev = self.doc().rev;
        let kind = kind_of(&ct, &name);
        match kind {
            Kind::Model => self.l3d_picture(ui, "model", &id, env),
            Kind::Photometry => match crate::app::Luminaire::from_file(&name, &bytes) {
                Ok(l) => {
                    let theme = super::super::svg_theme(env);
                    let svg = eulumdat::diagram::PolarDiagram::from_eulumdat(&l.ldt)
                        .to_svg(500.0, 500.0, &theme);
                    ui.svg(
                        "polar",
                        (500.0, 500.0),
                        key_of(&(&id, rev, env.dark)),
                        move |_, _| Resource::svg(svg.clone()),
                    )
                    .height(420.0);
                    ui.hint(format!(
                        "{} · {:.0} lm · LOR {:.1} %",
                        l.ldt.luminaire_name,
                        l.ldt.luminous_flux(),
                        l.ldt.light_output_ratio
                    ))
                    .id("values");
                    let (file, data) = (name.clone(), bytes.clone());
                    ui.button("open_in_app", &t.open_in_app)
                        .on_press(move |m, cx| match cx.env.app.open_file(&file, &data) {
                            Ok(_) => cx.effect(Effect::Navigate {
                                route: "diagrams".into(),
                                link: Vec::new(),
                            }),
                            Err(e) => m.notice = Some((Tone::Error, e)),
                        });
                }
                Err(e) => {
                    ui.notice("error", e).tone(Tone::Error);
                }
            },
            Kind::Picture => {
                let mime = if ct.contains("png") || name.to_lowercase().ends_with(".png") {
                    "image/png"
                } else {
                    "image/jpeg"
                };
                let picture = ui.resource("picture", key_of(&(&id, rev)), move |_, _| {
                    Resource::bytes(mime, bytes.clone())
                });
                ui.graphic("picture", [0.0, 0.0, 900.0, 600.0])
                    .image(picture)
                    .height(420.0);
            }
            Kind::Spectrum => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                match crate::spectral::spectrum_from_file(&name, &text) {
                    Ok(spd) => {
                        let theme = if env.dark {
                            eulumdat::atla::spectral::SpectralTheme::dark()
                        } else {
                            eulumdat::atla::spectral::SpectralTheme::light()
                        };
                        let svg = eulumdat::atla::spectral::SpectralDiagram::from_spectral(&spd)
                            .to_svg(700.0, 400.0, &theme);
                        ui.svg(
                            "spectrum",
                            (700.0, 400.0),
                            key_of(&(&id, rev, env.dark)),
                            move |_, _| Resource::svg(svg.clone()),
                        );
                    }
                    Err(e) => {
                        ui.notice("error", e).tone(Tone::Error);
                    }
                }
            }
            Kind::Sensor => match eulumdat::sensor::SensorFile::from_bytes(&bytes, &ct) {
                Ok(sensor) => {
                    let theme = super::super::svg_theme(env);
                    let svg = sensor.plan_svg(sensor.default_height(), false, 500.0, &theme);
                    ui.svg(
                        "sensor",
                        (500.0, 500.0),
                        key_of(&(&id, rev, env.dark)),
                        move |_, _| Resource::svg(svg.clone()),
                    )
                    .height(420.0);
                }
                Err(e) => {
                    ui.notice("error", e).tone(Tone::Error);
                }
            },
            Kind::Text => {
                let text = String::from_utf8_lossy(&bytes);
                let shown: String = text.chars().take(6000).collect();
                ui.mono(shown).id("text");
            }
        }
    }
}
