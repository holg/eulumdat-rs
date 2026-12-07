//! A project's contents, to edit (the native apps; the web has its own
//! editor still): its name, files added (luminaires, sensors, datasheets
//! and chart pictures), and per item: rename, open, a spectrum attached or
//! taken off (luminaires), remove. Link `project=<id>`; without one the
//! project in use.

use crate::app::CandelabraExt;
use crate::project::{ItemKind, ProjectItem, DEMO_ID};
use crate::projects::{item_of, kind_of};
use crate::ui::{fill, key_of, Cx, Effect, Env, LinkPairs, Opt, Resource, Screen, Tone, Ui};

/// The menu key of "a new project" (copy / link into one).
const NEW_PROJECT: &str = "+new";

/// What the editor adds: luminaires, sensors, documents.
pub const ADDS: [&str; 9] = [
    ".ldt", ".ies", ".xml", ".json", ".pdf", ".png", ".jpg", ".jpeg", ".webp",
];
/// What is attached to a luminaire.
pub const SPECTRA: [&str; 3] = [".spd", ".spdx", ".csv"];

/// A file being read and what it is for.
#[derive(Clone, Debug)]
enum Reading {
    /// Added to the project.
    Add { name: String, token: String },
    /// Attached to a luminaire of the project as its spectrum.
    Spectrum {
        item: String,
        name: String,
        token: String,
    },
}

/// The editor's state.
#[derive(Clone, Default)]
pub struct ProjectEditor {
    /// The project edited (empty: the one in use).
    pub project: String,
    reading: Vec<Reading>,
    notes: Vec<(String, Tone)>,
}

impl ProjectEditor {
    /// The project edited.
    fn id(&self, env: &Env) -> String {
        if self.project.is_empty() {
            env.app.read(|s| s.projects.current_id().to_string())
        } else {
            self.project.clone()
        }
    }

    fn note(&mut self, text: String, tone: Tone) {
        self.notes.push((text, tone));
        if self.notes.len() > 4 {
            self.notes.remove(0);
        }
    }
}

impl Screen for ProjectEditor {
    const ROUTE: &'static str = "project-editor";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        Self {
            project: link
                .iter()
                .find(|(k, _)| k == "project")
                .map(|(_, v)| v.clone())
                .unwrap_or_default(),
            ..Self::default()
        }
    }

    fn link(&self) -> LinkPairs {
        if self.project.is_empty() {
            Vec::new()
        } else {
            vec![("project".into(), self.project.clone())]
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some(i) = self.reading.iter().position(|r| match r {
            Reading::Add { token, .. } | Reading::Spectrum { token, .. } => {
                name == format!("file:{token}")
            }
        }) else {
            return;
        };
        let reading = self.reading.remove(i);
        let project = self.id(cx.env);
        let t = &cx.env.locale;
        match reading {
            Reading::Add { name, .. } => {
                if bytes.is_empty() {
                    let text = fill(
                        &t.ui.app_bar.open_failed,
                        &[("{name}", name), ("{error}", t.ui.messages.no_file.clone())],
                    );
                    self.note(text, Tone::Error);
                    return;
                }
                // (a spectrum file is kept as an item of its own, a
                // luminaire that is only a spectrum: attach it from there)
                let kind = kind_of(&name, &bytes)
                    .or_else(|| crate::projects::is_spectrum(&name).then_some(ItemKind::Luminaire));
                let Some(kind) = kind else {
                    let text = fill(
                        &t.ui.app_bar.open_failed,
                        &[
                            ("{name}", name),
                            ("{error}", t.ui.messages.invalid_file.clone()),
                        ],
                    );
                    self.note(text, Tone::Error);
                    return;
                };
                let item = item_of(&name, &bytes, kind);
                cx.env.app.update(|s| s.projects.add_to(&project, item));
                let added = fill(&t.dashboard.project_editor.added, &[("{names}", name)]);
                self.note(added, Tone::Good);
            }
            Reading::Spectrum { item, name, .. } => {
                let text = crate::app::text_of(&bytes);
                // a spectrum the app can read, or none
                match crate::spectral::spectrum_from_file(&name, &text) {
                    Ok(_) => {
                        cx.env
                            .app
                            .update(|s| s.projects.attach_spectrum(&project, &item, &name, &text));
                    }
                    Err(why) => {
                        let text = fill(
                            &t.ui.app_bar.open_failed,
                            &[("{name}", name), ("{error}", why)],
                        );
                        self.note(text, Tone::Error);
                    }
                }
            }
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let pe = &t.dashboard.project_editor;
        let pm = &t.dashboard.projects;
        let id = self.id(env);
        let project = env.app.read(|s| s.projects.get(&id).cloned());
        ui.screen().title(&t.ui.app_bar.edit_project);
        ui.button("back", &pe.back).on_press(|_, cx| {
            cx.effect(Effect::Navigate {
                route: "projects".into(),
                link: Vec::new(),
            })
        });
        let Some(project) = project.filter(|p| p.id != DEMO_ID) else {
            ui.hint(&pm.demo_note).id("demo");
            return;
        };
        ui.text("name", &pm.name_hint, &project.name)
            .on_change(move |m, name, cx| {
                let id = m.id(cx.env);
                cx.env.app.update(|s| s.projects.rename(&id, name));
            });
        // the whole project as files (one zip)
        let (pid, zip_name) = (project.id.clone(), crate::project_files::zip_name(&project));
        let zip = ui.resource(
            "all_files",
            key_of(&(
                &project.id,
                project.modified_at.to_bits(),
                project.items.len(),
            )),
            move |_, env| {
                let zip = env.app.read(|s| {
                    s.projects
                        .get(&pid)
                        .map(crate::project_files::project_zip)
                        .unwrap_or_default()
                });
                Resource::bytes("application/zip", zip)
            },
        );
        ui.button("export_all", &pe.export_all)
            .help(&pe.export_all_hint)
            .hook("project-export-all")
            .on_press(move |_, cx| {
                cx.effect(Effect::SaveFile {
                    name: zip_name.clone(),
                    mime: "application/zip".into(),
                    resource: zip.id.clone(),
                })
            });
        for (i, (text, tone)) in self.notes.iter().enumerate() {
            ui.notice(&format!("note{i}"), text).tone(*tone);
        }

        // ---- files added
        ui.section("add", &pe.add_title, |ui| {
            ui.hint(&pe.add_hint).id("hint");
            ui.file_pick("files", &pe.add_button)
                .accept(&ADDS)
                .multiple()
                .on_file(|m, file, cx| {
                    m.reading.push(Reading::Add {
                        name: file.name.to_string(),
                        token: file.token.to_string(),
                    });
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
        });

        let of = |kind: ItemKind| -> Vec<ProjectItem> {
            project
                .items
                .iter()
                .filter(|i| i.kind == kind)
                .cloned()
                .collect()
        };

        // the other projects of the user's, to copy or link into
        let others: Vec<Opt> = env.app.read(|s| {
            s.projects
                .list()
                .iter()
                .filter(|p| p.id != project.id)
                .map(|p| Opt::new(p.id.clone(), p.name.clone()))
                .collect()
        });
        let mut targets = others;
        targets.push(Opt::new(NEW_PROJECT, &pe.to_new_project));

        // ---- luminaires
        let luminaires = of(ItemKind::Luminaire);
        // the luminaires a spectrum file can be attached to
        let lamps: Vec<Opt> = luminaires
            .iter()
            .filter(|i| !i.is_spectrum())
            .map(|i| Opt::new(i.id.clone(), i.name.clone()))
            .collect();
        // the project's documents: what a spectrum can be digitized from
        let documents: Vec<Opt> = of(ItemKind::Document)
            .iter()
            .map(|d| Opt::new(d.id.clone(), d.name.clone()))
            .collect();
        let document_name = |id: &str| {
            documents
                .iter()
                .find(|o| o.key == id)
                .map(|o| o.label.clone())
        };
        ui.section("luminaires", &pe.luminaires, |ui| {
            if luminaires.is_empty() {
                ui.hint(&pe.empty).id("empty");
            }
            ui.list("items", |ui| {
                for item in &luminaires {
                    let item_id = item.id.clone();
                    ui.item(&item.id, |ui| {
                        let rename = item_id.clone();
                        ui.text("name", &pe.col_name, &item.name)
                            .on_change(move |m, name, cx| {
                                let project = m.id(cx.env);
                                cx.env
                                    .app
                                    .update(|s| s.projects.rename_item(&project, &rename, name));
                            });
                        let spectrum = item
                            .spectrum
                            .as_ref()
                            .map_or_else(|| pe.no_spectrum.clone(), |s| s.name.clone());
                        ui.value("spectrum", &pe.col_spectrum, spectrum);
                        // digitized from a document of the project: said, and
                        // it can be done again
                        let recorded = item
                            .spectrum
                            .as_ref()
                            .map(|s| s.text.as_str())
                            .or_else(|| item.is_spectrum().then_some(item.content.as_str()))
                            .and_then(crate::chart::provenance)
                            .and_then(|(doc, _)| doc)
                            .and_then(|doc| document_name(&doc));
                        if let Some(doc) = &recorded {
                            ui.hint(fill(&pe.digitized_from, &[("{doc}", doc.clone())]))
                                .id("digitized_from");
                        }
                        let linked = env
                            .app
                            .read(|s| s.projects.linked_in(&project.id, &item.id));
                        if !linked.is_empty() {
                            ui.hint(fill(&pe.linked_with, &[("{projects}", linked.join(", "))]))
                                .id("linked")
                                .fact("projects", linked.len());
                        }
                        // the luminaire as a GLDF container (made when saved)
                        #[cfg(feature = "gldf")]
                        let gldf = {
                            let file =
                                crate::project_files::luminaire_name(&item.name, &item.content);
                            let (name, content) =
                                (crate::gldf_export::gldf_name(&file), item.content.clone());
                            let res = ui.resource(
                                "gldf",
                                key_of(&(&item.id, item.content.len())),
                                move |_, _| {
                                    let bytes = crate::gldf_export::luminaire_gldf(
                                        &file,
                                        content.as_bytes(),
                                    )
                                    .unwrap_or_default();
                                    Resource::bytes("application/zip", bytes)
                                },
                            );
                            (name, res.id)
                        };
                        ui.row(|ui| {
                            let open = item_id.clone();
                            ui.button("open", &pe.open)
                                .primary()
                                .on_press(move |m, cx| {
                                    let project = m.id(cx.env);
                                    let in_use =
                                        cx.env.app.read(|s| s.projects.current_id() == project);
                                    if !in_use {
                                        cx.env.app.choose_project(&project);
                                    }
                                    match cx.env.app.open_item(&open) {
                                        // the luminaire in work: shown
                                        Ok(_) => cx.effect(Effect::Navigate {
                                            route: "luminaire".into(),
                                            link: vec![("item".into(), open.clone())],
                                        }),
                                        Err(why) => m.note(why, Tone::Error),
                                    }
                                });
                            let attach = item_id.clone();
                            ui.file_pick("attach", &pe.attach_file)
                                .accept(&SPECTRA)
                                .on_file(move |m, file, cx| {
                                    m.reading.push(Reading::Spectrum {
                                        item: attach.clone(),
                                        name: file.name.to_string(),
                                        token: file.token.to_string(),
                                    });
                                    cx.effect(Effect::ReadFile {
                                        token: file.token.to_string(),
                                    });
                                });
                            // a spectrum for it from a document of the project
                            if !documents.is_empty() {
                                let luminaire = item_id.clone();
                                ui.button("digitize", &pe.from_document)
                                    .menu(documents.clone())
                                    .on_item(move |m, doc, cx| {
                                        let project = m.id(cx.env);
                                        cx.effect(Effect::Navigate {
                                            route: "chart-digitizer".into(),
                                            link: vec![
                                                ("project".into(), project),
                                                ("luminaire".into(), luminaire.clone()),
                                                ("doc".into(), doc.to_string()),
                                            ],
                                        });
                                    });
                            }
                            if recorded.is_some() {
                                let again = item_id.clone();
                                ui.button("again", &pe.digitize_again)
                                    .on_press(move |m, cx| {
                                        let project = m.id(cx.env);
                                        cx.effect(Effect::Navigate {
                                            route: "chart-digitizer".into(),
                                            link: vec![
                                                ("project".into(), project),
                                                ("luminaire".into(), again.clone()),
                                                ("again".into(), again.clone()),
                                            ],
                                        });
                                    });
                            }
                            // the spectrum as IES TM-27
                            let spectrum = item
                                .spectrum
                                .as_ref()
                                .map(|s| (s.name.clone(), s.text.clone()))
                                .or_else(|| {
                                    item.is_spectrum()
                                        .then(|| (item.name.clone(), item.content.clone()))
                                });
                            if let Some((name, text)) = spectrum {
                                let today = env.today.clone();
                                let (spdx_text, file) =
                                    (spdx_of(&name, &text, &today), spdx_name(&name));
                                if let Some(spdx_text) = spdx_text {
                                    let res = ui.resource(
                                        "spdx_file",
                                        key_of(&(&item.id, spdx_text.len())),
                                        move |_, _| Resource::Text {
                                            mime: "application/xml".into(),
                                            text: spdx_text.clone(),
                                        },
                                    );
                                    ui.button("spdx", &pe.download_spdx).on_press(move |_, cx| {
                                        cx.effect(Effect::SaveFile {
                                            name: file.clone(),
                                            mime: "application/xml".into(),
                                            resource: res.id.clone(),
                                        })
                                    });
                                }
                            }
                            // a spectrum file: onto a luminaire of the project
                            if item.is_spectrum() && !lamps.is_empty() {
                                let (name, text) = (item.name.clone(), item.content.clone());
                                ui.button("attach_to", &pe.attach_to)
                                    .menu(lamps.clone())
                                    .on_item(move |m, to, cx| {
                                        let project = m.id(cx.env);
                                        let done = cx.env.app.update(|s| {
                                            s.projects.attach_spectrum(&project, to, &name, &text)
                                        });
                                        if done {
                                            let lamp = cx.env.app.read(|s| {
                                                s.projects.get(&project).and_then(|p| {
                                                    p.items
                                                        .iter()
                                                        .find(|i| i.id == to)
                                                        .map(|i| i.name.clone())
                                                })
                                            });
                                            let said = fill(
                                                &cx.env.locale.ui.spectrum_attach.attached,
                                                &[
                                                    ("{file}", name.clone()),
                                                    ("{luminaire}", lamp.unwrap_or_default()),
                                                ],
                                            );
                                            m.note(said, Tone::Good);
                                        }
                                    });
                            }
                            if item.spectrum.is_some() {
                                let detach = item_id.clone();
                                ui.button("detach", &pe.remove_spectrum)
                                    .on_press(move |m, cx| {
                                        let project = m.id(cx.env);
                                        cx.env.app.update(|s| {
                                            s.projects.detach_spectrum(&project, &detach)
                                        });
                                    });
                            }
                            #[cfg(feature = "gldf")]
                            ui.button("gldf", &pe.gldf).on_press(move |_, cx| {
                                cx.effect(Effect::SaveFile {
                                    name: gldf.0.clone(),
                                    mime: "application/zip".into(),
                                    resource: gldf.1.clone(),
                                })
                            });
                            // into another project: a copy, or linked (shared)
                            for (key, label, link) in
                                [("copy", &pe.copy_to, false), ("link", &pe.link_into, true)]
                            {
                                let shared = item_id.clone();
                                ui.button(key, label).menu(targets.clone()).on_item(
                                    move |m, to, cx| {
                                        let from = m.id(cx.env);
                                        let to = if to == NEW_PROJECT { "" } else { to };
                                        let went = cx.env.app.update(|s| {
                                            s.projects.share_item(&from, &shared, to, link)
                                        });
                                        let Some(went) = went else {
                                            return;
                                        };
                                        let name = cx.env.app.read(|s| {
                                            s.projects.get(&went).map(|p| p.name.clone())
                                        });
                                        let pe = &cx.env.locale.dashboard.project_editor;
                                        let said = if link { &pe.linked } else { &pe.copied };
                                        let text =
                                            fill(said, &[("{project}", name.unwrap_or_default())]);
                                        m.note(text, Tone::Good);
                                    },
                                );
                            }
                            let remove = item_id.clone();
                            ui.button("remove", &pe.remove)
                                .danger()
                                .help(&pe.remove_title)
                                .confirm(fill(&pe.confirm_remove, &[("{name}", item.name.clone())]))
                                .on_press(move |m, cx| {
                                    let project = m.id(cx.env);
                                    cx.env
                                        .app
                                        .update(|s| s.projects.remove_item(&project, &remove));
                                });
                        })
                        .wrap()
                        .id("actions");
                    });
                }
            });
        });

        // ---- sensors, documents, scenes, floors: rename and remove
        let groups = [
            ("sensors", &pe.sensors, ItemKind::Sensor),
            ("documents", &pe.documents, ItemKind::Document),
            ("scenes", &pe.scenes, ItemKind::Scene),
            ("floors", &pe.floors, ItemKind::Floor),
        ];
        for (section, title, kind) in groups {
            let items = of(kind);
            if items.is_empty() && kind != ItemKind::Sensor {
                continue;
            }
            ui.section(section, title, |ui| {
                if items.is_empty() {
                    ui.hint(&pe.empty).id("empty");
                }
                ui.list("items", |ui| {
                    for item in &items {
                        let item_id = item.id.clone();
                        ui.item(&item.id, |ui| {
                            ui.row(|ui| {
                                let rename = item_id.clone();
                                ui.text("name", "", &item.name)
                                    .on_change(move |m, name, cx| {
                                        let project = m.id(cx.env);
                                        cx.env.app.update(|s| {
                                            s.projects.rename_item(&project, &rename, name)
                                        });
                                    });
                                if kind == ItemKind::Document {
                                    let kb = item.document_size() / 1024;
                                    ui.hint(format!("{kb} kB")).id("size");
                                    // the file itself
                                    if let Some(bytes) = item.document_bytes() {
                                        let mime = if item.name.to_lowercase().ends_with(".pdf") {
                                            "application/pdf"
                                        } else {
                                            "application/octet-stream"
                                        };
                                        let res = ui.resource(
                                            "file",
                                            key_of(&(&item.id, bytes.len())),
                                            move |_, _| Resource::bytes(mime, bytes.clone()),
                                        );
                                        let name = item.name.clone();
                                        ui.button("download", &pe.download).on_press(
                                            move |_, cx| {
                                                cx.effect(Effect::SaveFile {
                                                    name: name.clone(),
                                                    mime: mime.into(),
                                                    resource: res.id.clone(),
                                                })
                                            },
                                        );
                                    }
                                    // a spectrum or a light distribution read
                                    // from its charts
                                    for (key, label, chart) in [
                                        ("spectrum", &pe.digitize, None),
                                        ("light", &pe.digitize_ldc, Some("light")),
                                    ] {
                                        let doc = item_id.clone();
                                        ui.button(key, label).on_press(move |m, cx| {
                                            let mut link = vec![
                                                ("project".into(), m.id(cx.env)),
                                                ("doc".into(), doc.clone()),
                                            ];
                                            if let Some(kind) = chart {
                                                link.push(("kind".into(), kind.into()));
                                            }
                                            cx.effect(Effect::Navigate {
                                                route: "chart-digitizer".into(),
                                                link,
                                            });
                                        });
                                    }
                                }
                                if kind == ItemKind::Floor {
                                    let floor = item_id
                                        .strip_prefix("floor-")
                                        .unwrap_or(&item_id)
                                        .to_string();
                                    ui.button("open", &pe.open).on_press(move |m, cx| {
                                        let project = m.id(cx.env);
                                        let in_use =
                                            cx.env.app.read(|s| s.projects.current_id() == project);
                                        if !in_use {
                                            cx.env.app.choose_project(&project);
                                        }
                                        cx.effect(Effect::Navigate {
                                            route: "interior".into(),
                                            link: vec![("floor".into(), floor.clone())],
                                        });
                                    });
                                }
                                if kind == ItemKind::Sensor {
                                    let name = item.name.clone();
                                    let open = item_id.clone();
                                    ui.button("open", &pe.open).on_press(move |m, cx| {
                                        let project = m.id(cx.env);
                                        let in_use =
                                            cx.env.app.read(|s| s.projects.current_id() == project);
                                        if !in_use {
                                            cx.env.app.choose_project(&project);
                                        }
                                        let _ = cx.env.app.open_item(&open);
                                        cx.effect(Effect::Navigate {
                                            route: "sensors".into(),
                                            link: vec![("pick".into(), name.clone())],
                                        });
                                    });
                                }
                                let remove = item_id.clone();
                                ui.button("remove", &pe.remove)
                                    .danger()
                                    .help(&pe.remove_title)
                                    .confirm(fill(
                                        &pe.confirm_remove,
                                        &[("{name}", item.name.clone())],
                                    ))
                                    .on_press(move |m, cx| {
                                        let project = m.id(cx.env);
                                        cx.env
                                            .app
                                            .update(|s| s.projects.remove_item(&project, &remove));
                                    });
                            })
                            .wrap()
                            .id("row");
                        });
                    }
                });
            });
        }
    }
}

/// A spectrum file (`.spd`, `.csv`, `.spdx`) as an IES TM-27 `.spdx`.
fn spdx_of(name: &str, text: &str, today: &str) -> Option<String> {
    if text.contains("<IESTM2714") {
        return Some(text.to_string());
    }
    let loaded = eulumdat::parse_spd(text).ok()?;
    let mut doc = eulumdat::atla::LuminaireOpticalData::default();
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    doc.header.description = Some(stem.to_string());
    doc.header.document_creator = Some("Candelabra (candelabra.eu)".into());
    doc.emitters.push(eulumdat::atla::Emitter {
        spectral_distribution: Some(loaded.spd),
        ..Default::default()
    });
    let today = (!today.is_empty()).then(|| today.to_string());
    eulumdat::atla::spdx::write(&doc, 0, &eulumdat::atla::spdx::WriteOptions { today })
}

/// `name.spdx` for a spectrum file's name.
fn spdx_name(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    format!("{stem}.spdx")
}

#[cfg(test)]
mod tests;
