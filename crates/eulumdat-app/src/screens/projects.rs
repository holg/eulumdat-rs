//! All projects (the native apps; the web has its own overview still): the
//! user's projects and the Demo in a table, the one in use picked (its
//! luminaire and sensors come back), a new one, a project file opened, and
//! for the one in use: edit, duplicate, save as a project file, delete.

use crate::app::CandelabraExt;
use crate::project::{export_json, ProjectMeta, DEMO_ID, FILE_SUFFIX};
use crate::ui::{fill, Column, Cx, Effect, Env, LinkPairs, Resource, Row, Screen, Tone, Ui};

/// The resource of the project file.
const PROJECT_FILE: &str = "project_file";

/// `YYYY-MM-DD` of a time in ms since 1970 (UTC).
pub fn date_of(ms: f64) -> String {
    if ms <= 0.0 {
        return "–".to_string();
    }
    // civil from days (H. Hinnant)
    let days = (ms / 86_400_000.0).floor() as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The screen's state.
#[derive(Clone, Default)]
pub struct ProjectsScreen {
    /// A project file being read: its name and token.
    reading: Option<(String, String)>,
    error: String,
}

impl ProjectsScreen {
    fn contents(meta: &ProjectMeta, env: &Env) -> String {
        fill(
            &env.locale.dashboard.projects_overview.contents,
            &[
                ("{l}", meta.luminaires.to_string()),
                ("{s}", meta.sensors.to_string()),
                ("{c}", meta.scenes.to_string()),
                ("{f}", meta.floors.to_string()),
            ],
        )
    }
}

impl Screen for ProjectsScreen {
    const ROUTE: &'static str = "projects";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some((file, token)) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        let opened = if bytes.is_empty() {
            Err(cx.env.locale.ui.messages.no_file.clone())
        } else {
            let text = crate::app::text_of(&bytes);
            if crate::projects::is_project_file(&file, &text) {
                cx.env.app.open_file(&file, &bytes).map(|_| ())
            } else {
                Err(fill(
                    &cx.env.locale.dashboard.projects.import_error,
                    &[("{name}", file.clone())],
                ))
            }
        };
        match opened {
            Ok(()) => self.error.clear(),
            Err(why) => self.error = why,
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let po = &t.dashboard.projects_overview;
        let pm = &t.dashboard.projects;
        let (metas, current, demo, error) = env.app.read(|s| {
            (
                s.projects.metas(),
                s.projects.current_id().to_string(),
                s.projects.is_demo(),
                s.projects.error.clone(),
            )
        });
        ui.screen()
            .title(&t.ui.app_bar.projects_title)
            .accept(&[".json"])
            .on_file(|m, file, cx| {
                m.reading = Some((file.name.to_string(), file.token.to_string()));
                cx.effect(Effect::ReadFile {
                    token: file.token.to_string(),
                });
            });
        ui.hint(&t.ui.app_bar.projects_note).id("note");
        ui.row(|ui| {
            ui.button("new", &po.new).primary().on_press(|_, cx| {
                let id = cx.env.app.update(|s| {
                    let untitled = s.projects.untitled.clone();
                    s.projects.create(&untitled)
                });
                cx.env.app.choose_project(&id);
            });
            ui.file_pick("import", &po.import)
                .accept(&[".json"])
                .on_file(|m, file, cx| {
                    m.reading = Some((file.name.to_string(), file.token.to_string()));
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
        })
        .wrap()
        .id("actions");
        if !self.error.is_empty() {
            ui.notice("error", &self.error).tone(Tone::Error);
        }
        if let Some(why) = error {
            ui.notice("kept", why).tone(Tone::Warning);
        }

        // ---- the projects: the Demo, then the user's
        let columns = vec![
            Column::new("name", &po.col_name).editable(),
            Column::new("contents", &po.col_contents),
            Column::new("changed", &po.col_changed).end(),
        ];
        // the Demo: the app's samples and the demo sensors
        let demo_contents = fill(
            &po.contents,
            &[
                ("{l}", crate::demo::samples().len().to_string()),
                ("{s}", crate::sensors::demo_sensors().len().to_string()),
                ("{c}", "0".into()),
                ("{f}", "0".into()),
            ],
        );
        let mut rows = vec![Row::new(
            DEMO_ID,
            vec![pm.demo.clone(), demo_contents, "–".into()],
        )];
        rows.extend(metas.iter().map(|m| {
            Row::new(
                &m.id,
                vec![
                    m.name.clone(),
                    Self::contents(m, env),
                    date_of(m.modified_at),
                ],
            )
        }));
        let count = metas.len();
        ui.table("list", columns, rows)
            .selection(vec![current.clone()])
            .on_select(|_, keys, cx| {
                if let Some(id) = keys.first() {
                    cx.env.app.choose_project(id);
                }
            })
            .on_cell(|_, row, column, value, cx| {
                if column == "name" && row != DEMO_ID {
                    if let Some(name) = value.as_str() {
                        cx.env.app.update(|s| s.projects.rename(row, name));
                    }
                }
            })
            .empty(&po.none)
            .fact("projects", count)
            .fact("current", &current);

        // ---- the one in use
        if demo {
            ui.hint(&pm.demo_note).id("demo");
            return;
        }
        let Some(meta) = metas.iter().find(|m| m.id == current).cloned() else {
            return;
        };
        let name = meta.name.clone();
        ui.group("current", |ui| {
            ui.heading(format!("📁 {name}")).id("name");
            ui.hint(Self::contents(&meta, env)).id("contents");
            ui.row(|ui| {
                ui.button("edit", &t.ui.app_bar.edit_project)
                    .primary()
                    .on_press(|_, cx| {
                        cx.effect(Effect::Navigate {
                            route: "project-editor".into(),
                            link: Vec::new(),
                        })
                    });
                let copy = format!("{name} ({})", pm.copy_suffix);
                ui.button("duplicate", &po.duplicate)
                    .on_press(move |_, cx| {
                        let id = cx.env.app.read(|s| s.projects.current_id().to_string());
                        let new = cx.env.app.update(|s| s.projects.duplicate(&id, &copy));
                        if let Some(new) = new {
                            cx.env.app.choose_project(&new);
                        }
                    });
                let file = format!("{}{FILE_SUFFIX}", name.trim());
                ui.button("export", &po.export).on_press(move |_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: file.clone(),
                        mime: "application/json".into(),
                        resource: PROJECT_FILE.into(),
                    })
                });
                // to someone else: the file through the system's share
                // sheet, or a link that carries the whole project
                let shared = format!("{}{FILE_SUFFIX}", name.trim());
                ui.button("share", &po.share_file).on_press(move |_, cx| {
                    cx.effect(Effect::Share {
                        name: shared.clone(),
                        mime: "application/json".into(),
                        resource: PROJECT_FILE.into(),
                    })
                });
                let linked = name.clone();
                ui.button("link", &po.share_link).on_press(move |_, cx| {
                    let payload = cx
                        .env
                        .app
                        .read(|s| s.projects.current().map(crate::project::share_payload));
                    let Some(payload) = payload else {
                        return;
                    };
                    let po = &cx.env.locale.dashboard.projects_overview;
                    if payload.len() > crate::project::SHARE_LINK_MAX_CHARS {
                        let kb = payload.len().div_ceil(1024).to_string();
                        cx.toast(fill(
                            &po.link_too_big,
                            &[("{name}", linked.clone()), ("{kb}", kb)],
                        ));
                        return;
                    }
                    cx.effect(Effect::CopyText {
                        text: format!(
                            "https://candelabra.eu/app/#{}={payload}",
                            crate::project::SHARE_LINK_KEY
                        ),
                    });
                    cx.toast(fill(&po.link_copied, &[("{name}", linked.clone())]));
                });
                ui.button("delete", &po.delete)
                    .danger()
                    .confirm(fill(&po.confirm_delete, &[("{name}", name.clone())]))
                    .on_press(|_, cx| {
                        let id = cx.env.app.read(|s| s.projects.current_id().to_string());
                        cx.env.app.update(|s| s.projects.delete(&id));
                        cx.env.app.choose_project(DEMO_ID);
                    });
            })
            .wrap()
            .id("actions");
        });
        let key = crate::ui::key_of(&(&current, meta.modified_at.to_bits()));
        ui.resource(PROJECT_FILE, key, |_, env| {
            Resource::text(
                env.app
                    .read(|s| s.projects.current().map(export_json).unwrap_or_default()),
            )
        });
    }
}

#[cfg(test)]
mod tests;
