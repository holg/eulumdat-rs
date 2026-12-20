//! The site's settings, edited in the app: every key of
//! `candelabra.config.json` (`docs/theming.md`) as a control: the name and
//! addresses, what a first visit starts with, which tools and menus are
//! offered, which parts of the page stand round the tools, and the
//! overview's list with its layouts (the built-in ones and any number of
//! the site's own: columns and diagrams, in an order of one's choice).
//!
//! Every change is checked as the file would be read and then tried out at
//! once ([`crate::config::try_out`], intent [`intent::APPLY`] for what the
//! shell itself carries); the draft is kept on the device
//! ([`key::DRAFT`]) and the shell wears it at its next start, until "Back
//! to the site's own settings". The file is written below, to save under
//! the name the page reads ([`crate::config::file_name`]).
//!
//! It is no tool of the catalogue: the File menu opens it, and a link to it
//! opens it whatever the settings hide.

use super::CAP_CSS_VARIABLES;
use crate::config::{
    self, Config, ListLayout, SiteLook, FILE_MENU, LAYOUT_PARTS, LIST_COLUMNS, LIST_LAYOUTS,
    OVERVIEW_PARTS, PROJECT_MENU,
};
use crate::screens::diagrams::View;
use crate::ui::fmt::fill;
use crate::ui::node::{Opt, Tone};
use crate::ui::{key_of, Cx, Effect, Env, LinkPairs, Resource, Screen, Ui};

/// What the screen asks of its shell.
pub mod intent {
    /// The settings in use changed ([`crate::config::get`]): show the page
    /// by them (hidden tabs and parts).
    pub const APPLY: &str = "apply_config";
}

/// The values the screen keeps between visits.
pub mod key {
    /// The settings tried out (the file's JSON); none = the site's own.
    pub const DRAFT: &str = "admin_draft";
}

/// The tool's route, for menus and `tools.hide`.
pub const ROUTE: &str = "admin";
const THEME_EDITOR: &str = "theme-editor";

/// The screen's state.
#[derive(Clone, Default)]
pub struct Admin {
    pub draft: Config,
    /// The name the file is saved under.
    pub file: String,
    /// A settings file being read: (its name, the token of its pick).
    reading: Option<(String, String)>,
    /// What the last opened file gave.
    opened: Option<(String, Result<(), String>)>,
    /// Why the last change was not applied.
    problem: String,
    copied: bool,
}

/// `old` with what `now` no longer has taken out and what it has new at the
/// end: a choice of several keeps the order things were chosen in.
fn in_order(old: &[String], now: &[String]) -> Vec<String> {
    let mut out: Vec<String> = old.iter().filter(|k| now.contains(k)).cloned().collect();
    out.extend(now.iter().filter(|k| !old.contains(k)).cloned());
    out
}

/// The keys of `all` that `hidden` does not name.
fn shown(all: &[&str], hidden: &[String]) -> Vec<String> {
    all.iter()
        .filter(|k| !hidden.iter().any(|h| h == *k))
        .map(|k| k.to_string())
        .collect()
}

impl Admin {
    /// The draft as the file's text.
    pub fn text(&self) -> String {
        let mut s = serde_json::to_string_pretty(&self.draft).unwrap_or_default();
        s.push('\n');
        s
    }

    /// The draft changed: checked as a file would be, tried out, kept.
    fn changed(&mut self, cx: &mut Cx<'_, Self>) {
        self.copied = false;
        match Config::parse(&self.text()) {
            Ok(checked) => {
                self.problem.clear();
                if checked == *config::site() {
                    cx.store(key::DRAFT, None);
                } else {
                    cx.store(key::DRAFT, Some(&self.text()));
                }
                config::try_out(checked);
                cx.intent(intent::APPLY);
            }
            Err(problem) => self.problem = problem,
        }
    }

    /// A settings file's text becomes the draft.
    pub fn open_text(&mut self, name: &str, text: &str, cx: &mut Cx<'_, Self>) {
        match Config::parse(text) {
            Ok(mut c) => {
                // (`tools.only` is the same said the other way round: the
                // admin keeps one list, the tools left out)
                if !c.tools.only.is_empty() {
                    let only = std::mem::take(&mut c.tools.only);
                    for tool in super::catalog::catalog_all(cx.env, false) {
                        let route = tool.route.to_string();
                        if !only.contains(&route) && !c.tools.hide.contains(&route) {
                            c.tools.hide.push(route);
                        }
                    }
                }
                self.draft = c;
                self.opened = Some((name.to_string(), Ok(())));
                self.changed(cx);
            }
            Err(problem) => self.opened = Some((name.to_string(), Err(problem))),
        }
    }
}

impl Screen for Admin {
    const ROUTE: &'static str = ROUTE;

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self {
            // (what is in use: the site's own, or what was tried out here)
            draft: (*config::get()).clone(),
            file: config::file_name(),
            ..Self::default()
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some((file, token)) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        match String::from_utf8(bytes) {
            Ok(text) => self.open_text(&file, &text, cx),
            Err(_) => self.opened = Some((file, Err("not a text file".into()))),
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let locale = ui.locale();
        let t = &locale.ui.admin;
        let d = &self.draft;
        ui.screen().title(&t.title);
        ui.hint(&t.intro).id("intro");
        let own = *d == *config::site();
        if own {
            ui.hint(&t.same).id("same");
        } else {
            ui.notice("tried", &t.tried);
        }
        if !self.problem.is_empty() {
            ui.notice(
                "problem",
                fill(&t.problem, &[("{problem}", self.problem.clone())]),
            )
            .tone(Tone::Error);
        }

        // ---- an existing file, to go on with it
        ui.row(|ui| {
            ui.file_pick("open", &t.open)
                .accept(&[".json", "application/json", "text/plain"])
                .on_file(|m, file, cx| {
                    m.reading = Some((file.name.to_string(), file.token.to_string()));
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
            ui.hint(&t.open_hint).id("open_hint");
        })
        .wrap()
        .id("open_row");
        match &self.opened {
            Some((file, Ok(()))) => {
                ui.notice("opened", fill(&t.opened, &[("{file}", file.clone())]))
                    .tone(Tone::Good);
            }
            Some((file, Err(problem))) => {
                ui.notice(
                    "open_failed",
                    fill(
                        &t.open_failed,
                        &[("{file}", file.clone()), ("{problem}", problem.clone())],
                    ),
                )
                .tone(Tone::Warning);
            }
            None => {}
        }

        // ---- the overview and its list: the layouts
        let c = &locale.dashboard.columns;
        let column_names = [
            &c.name, &c.cct, &c.power, &c.lumens, &c.lor, &c.bug, &c.cri, &c.beam, &c.optics,
            &c.modules,
        ];
        let l = &locale.dashboard.templates;
        let builtin_names = [&l.standard, &l.aec, &l.alternative];
        ui.section("list", &t.list, |ui| {
            ui.hint(&t.list_hint).id("hint");
            let mut firsts: Vec<Opt> = LIST_LAYOUTS
                .iter()
                .zip(builtin_names)
                .filter(|(key, _)| d.overview.offers(key))
                .map(|(key, name)| Opt::new(*key, name))
                .collect();
            firsts.extend(
                d.overview
                    .layouts
                    .iter()
                    .map(|l| Opt::new(l.name.trim(), l.name.trim())),
            );
            let first = d.overview.layout.trim();
            let first = if firsts.iter().any(|o| o.key == first) {
                first.to_string()
            } else {
                firsts.first().map(|o| o.key.clone()).unwrap_or_default()
            };
            ui.choice("first", &t.first_layout, &first, firsts)
                .chips()
                .on_change(|m, key, cx| {
                    m.draft.overview.layout = if key == "default" {
                        String::new()
                    } else {
                        key.to_string()
                    };
                    m.changed(cx);
                });
            ui.choice_multi(
                "builtin",
                &t.builtin,
                shown(&LIST_LAYOUTS, &d.overview.hide_layouts),
                LIST_LAYOUTS
                    .iter()
                    .zip(builtin_names)
                    .map(|(key, name)| Opt::new(*key, name))
                    .collect(),
            )
            .chips()
            .on_change_multi(|m, keys, cx| {
                let o = &mut m.draft.overview;
                o.hide_layouts = LIST_LAYOUTS
                    .iter()
                    .filter(|l| !keys.iter().any(|k| k == *l))
                    .map(|l| l.to_string())
                    .collect();
                // (the first visit's layout is one that is offered)
                let first = o.layout.trim().to_string();
                let first = if first.is_empty() {
                    "default".to_string()
                } else {
                    first
                };
                let still = (LIST_LAYOUTS.contains(&first.as_str()) && o.offers(&first))
                    || o.layouts.iter().any(|l| l.name.trim() == first);
                if !still {
                    o.layout = LIST_LAYOUTS
                        .iter()
                        .find(|l| o.offers(l))
                        .map(|l| l.to_string())
                        .or_else(|| o.layouts.first().map(|l| l.name.trim().to_string()))
                        .unwrap_or_default();
                }
                if o.layout == "default" {
                    o.layout.clear();
                }
                m.changed(cx);
            });
            let part_names = [
                &t.op_guide,
                &t.op_showcase,
                &t.op_switch,
                &t.op_diagrams,
                &t.op_sensors,
            ];
            ui.choice_multi(
                "parts",
                &t.overview_parts,
                shown(&OVERVIEW_PARTS, &d.overview.hide),
                OVERVIEW_PARTS
                    .iter()
                    .zip(part_names)
                    .map(|(key, name)| Opt::new(*key, name))
                    .collect(),
            )
            .chips()
            .on_change_multi(|m, keys, cx| {
                m.draft.overview.hide = OVERVIEW_PARTS
                    .iter()
                    .filter(|p| !keys.iter().any(|k| k == *p))
                    .map(|p| p.to_string())
                    .collect();
                m.changed(cx);
            });

            // the site's own layouts
            ui.heading(&t.own).id("own_title");
            ui.hint(&t.order_hint).id("order_hint");
            ui.list("own", |ui| {
                for (i, layout) in d.overview.layouts.iter().enumerate() {
                    ui.item(&format!("l{i}"), |ui| {
                        ui.row(|ui| {
                            ui.text("name", &t.layout_name, layout.name.trim())
                                .on_change(move |m, text, cx| {
                                    let name: String = text.trim().chars().take(40).collect();
                                    if name.is_empty() {
                                        return;
                                    }
                                    let o = &mut m.draft.overview;
                                    // (the first visit's layout follows its name)
                                    if o.layout.trim() == o.layouts[i].name.trim() {
                                        o.layout = name.clone();
                                    }
                                    o.layouts[i].name = name;
                                    m.changed(cx);
                                });
                            ui.button("remove", format!("🗑 {}", t.remove))
                                .danger()
                                .on_press(move |m, cx| {
                                    let o = &mut m.draft.overview;
                                    if i < o.layouts.len() {
                                        let gone = o.layouts.remove(i);
                                        if o.layout.trim() == gone.name.trim() {
                                            o.layout.clear();
                                        }
                                    }
                                    m.changed(cx);
                                });
                        })
                        .wrap()
                        .id("head");
                        ui.choice_multi(
                            "columns",
                            &t.columns,
                            layout.columns.clone(),
                            LIST_COLUMNS
                                .iter()
                                .zip(column_names)
                                .map(|(key, name)| Opt::new(*key, name))
                                .collect(),
                        )
                        .chips()
                        .on_change_multi(move |m, keys, cx| {
                            // (a list needs a column: the last one stays)
                            if keys.is_empty() {
                                return;
                            }
                            let l = &mut m.draft.overview.layouts[i];
                            l.columns = in_order(&l.columns, keys);
                            m.changed(cx);
                        });
                        let names: Vec<String> = layout
                            .columns
                            .iter()
                            .filter_map(|k| {
                                let at = LIST_COLUMNS.iter().position(|c| c == k)?;
                                Some(column_names[at].clone())
                            })
                            .collect();
                        ui.hint(fill(&t.order, &[("{list}", names.join(" · "))]))
                            .id("columns_order");
                        ui.choice_multi(
                            "diagrams",
                            &t.diagrams,
                            layout.diagrams.clone(),
                            View::ALL
                                .iter()
                                .map(|v| Opt::new(v.id(), v.title(locale)))
                                .collect(),
                        )
                        .chips()
                        .on_change_multi(move |m, keys, cx| {
                            let l = &mut m.draft.overview.layouts[i];
                            l.diagrams = in_order(&l.diagrams, keys);
                            m.changed(cx);
                        });
                        if !layout.diagrams.is_empty() {
                            let names: Vec<String> = layout
                                .diagrams
                                .iter()
                                .filter_map(|d| View::from_id(d))
                                .map(|v| v.title(locale))
                                .collect();
                            ui.hint(fill(&t.order, &[("{list}", names.join(" · "))]))
                                .id("diagrams_order");
                        }
                    })
                    .vertical()
                    .fact("columns", layout.columns.join(","))
                    .fact("diagrams", layout.diagrams.join(","));
                }
            })
            .fact("layouts", d.overview.layouts.len());
            ui.button("add_layout", &t.add_layout).on_press(|m, cx| {
                let o = &mut m.draft.overview;
                let t = &cx.env.locale.ui.admin;
                let mut n = o.layouts.len() + 1;
                let name = loop {
                    let name = fill(&t.new_layout, &[("{n}", n.to_string())]);
                    if !o.layouts.iter().any(|l| l.name.trim() == name) {
                        break name;
                    }
                    n += 1;
                };
                o.layouts.push(ListLayout {
                    name,
                    columns: ["name", "cct", "power", "lumens"]
                        .map(String::from)
                        .to_vec(),
                    diagrams: ["polar", "cartesian"].map(String::from).to_vec(),
                });
                m.changed(cx);
            });
        })
        .hook("admin-list");

        // ---- the page around the tools
        let link = d.app_link("#tab=admin");
        ui.section("page", &t.page, |ui| {
            ui.hint(fill(&t.page_hint, &[("{link}", link.clone())]))
                .id("hint");
            let names = [
                &t.part_header,
                &t.part_file_line,
                &t.part_drop_zone,
                &t.part_tabs,
                &t.part_sub_tabs,
                &t.part_back,
            ];
            ui.choice_multi(
                "parts",
                "",
                shown(&LAYOUT_PARTS, &d.layout.hide),
                LAYOUT_PARTS
                    .iter()
                    .zip(names)
                    .map(|(key, name)| Opt::new(*key, name))
                    .collect(),
            )
            .chips()
            .on_change_multi(|m, keys, cx| {
                m.draft.layout.hide = LAYOUT_PARTS
                    .iter()
                    .filter(|p| !keys.iter().any(|k| k == *p))
                    .map(|p| p.to_string())
                    .collect();
                m.changed(cx);
            });
        })
        .hook("admin-page");

        // ---- the tools and menus offered
        let all = super::catalog::catalog_all(env, false);
        let routes: Vec<&str> = all.iter().map(|tool| tool.route).collect();
        ui.section("tools", &t.tools, |ui| {
            ui.hint(&t.tools_hint).id("hint");
            ui.choice_multi(
                "offered",
                "",
                shown(&routes, &d.tools.hide),
                all.iter()
                    .map(|tool| Opt::new(tool.route, format!("{} {}", tool.icon, tool.title)))
                    .collect(),
            )
            .chips()
            .on_change_multi({
                let routes: Vec<String> = routes.iter().map(|r| r.to_string()).collect();
                move |m, keys, cx| {
                    // (what is no tool of the list stays as it is: the menus)
                    let mut hide: Vec<String> = m
                        .draft
                        .tools
                        .hide
                        .iter()
                        .filter(|h| !routes.contains(h))
                        .cloned()
                        .collect();
                    hide.extend(routes.iter().filter(|r| !keys.contains(r)).cloned());
                    m.draft.tools.hide = hide;
                    m.changed(cx);
                }
            });
            let menus = [FILE_MENU, PROJECT_MENU, THEME_EDITOR, ROUTE];
            let names = [&t.menu_file, &t.menu_project, &t.menu_theme, &t.menu_admin];
            ui.choice_multi(
                "menus",
                &t.menus,
                shown(&menus, &d.tools.hide),
                menus
                    .iter()
                    .zip(names)
                    .map(|(key, name)| Opt::new(*key, name))
                    .collect(),
            )
            .chips()
            .on_change_multi(move |m, keys, cx| {
                let mut hide: Vec<String> = m
                    .draft
                    .tools
                    .hide
                    .iter()
                    .filter(|h| !menus.contains(&h.as_str()))
                    .cloned()
                    .collect();
                hide.extend(
                    menus
                        .iter()
                        .filter(|k| !keys.iter().any(|key| key == *k))
                        .map(|k| k.to_string()),
                );
                m.draft.tools.hide = hide;
                m.changed(cx);
            });
        })
        .hook("admin-tools")
        .fact("hidden", d.tools.hide.len());

        // ---- the name and the addresses
        ui.section("identity", &t.identity, |ui| {
            ui.grid(280.0, |ui| {
                ui.text("name", &t.name, &d.name).on_change(|m, text, cx| {
                    m.draft.name = text.trim().chars().take(60).collect();
                    m.changed(cx);
                });
                ui.text("logo", &t.logo, &d.logo)
                    .placeholder("logo.svg")
                    .on_change(|m, text, cx| {
                        m.draft.logo = text.trim().to_string();
                        m.changed(cx);
                    });
                ui.text("home", &t.home, &d.home)
                    .placeholder("../")
                    .on_change(|m, text, cx| {
                        m.draft.home = text.trim().to_string();
                        m.changed(cx);
                    });
                ui.text("site", &t.site, &d.site)
                    .placeholder("https://candelabra.eu/app/")
                    .on_change(|m, text, cx| {
                        m.draft.site = text.trim().to_string();
                        m.changed(cx);
                    });
                ui.text("project_suffix", &t.project_suffix, &d.project_suffix)
                    .placeholder(crate::project::FILE_SUFFIX)
                    .on_change(|m, text, cx| {
                        let text = text.trim();
                        m.draft.project_suffix = if text.is_empty() {
                            crate::project::FILE_SUFFIX.to_string()
                        } else {
                            text.to_string()
                        };
                        m.changed(cx);
                    });
            })
            .id("values");
            ui.hint(&t.reload_note).id("reload_note");
        })
        .collapsible()
        .closed();

        // ---- what a first visit starts with
        ui.section("first", &t.first_visit, |ui| {
            let mut tools = vec![Opt::new("", &t.start_overview)];
            tools.extend(
                all.iter()
                    .map(|tool| Opt::new(tool.route, format!("{} {}", tool.icon, tool.title))),
            );
            ui.choice("start", &t.start, d.start.trim(), tools)
                .on_change(|m, key, cx| {
                    m.draft.start = key.to_string();
                    m.changed(cx);
                });
            let mut languages = vec![Opt::new("", &t.as_device)];
            languages.extend(
                eulumdat_i18n::Language::all()
                    .iter()
                    .map(|l| Opt::new(l.code(), l.native_name())),
            );
            ui.choice(
                "language",
                &t.language,
                d.defaults.language.trim(),
                languages,
            )
            .on_change(|m, key, cx| {
                m.draft.defaults.language = key.to_string();
                m.changed(cx);
            });
            ui.choice(
                "units",
                &t.units,
                &d.defaults.units,
                vec![
                    Opt::new("", &t.as_device),
                    Opt::new("si", "SI"),
                    Opt::new("imperial", "Imperial"),
                ],
            )
            .segmented()
            .on_change(|m, key, cx| {
                m.draft.defaults.units = key.to_string();
                m.changed(cx);
            });
            ui.choice(
                "theme",
                &t.theme,
                &d.defaults.theme,
                vec![
                    Opt::new("", &t.as_device),
                    Opt::new("light", &t.light),
                    Opt::new("dark", &t.dark),
                ],
            )
            .segmented()
            .on_change(|m, key, cx| {
                m.draft.defaults.theme = key.to_string();
                m.changed(cx);
            });
            if !d.looks.is_empty() {
                let mut looks = vec![Opt::new("", &t.look_own)];
                looks.extend(
                    d.looks
                        .iter()
                        .map(|l| Opt::new(l.name.trim(), l.name.trim())),
                );
                ui.choice("look", &t.look, d.defaults.look.trim(), looks)
                    .on_change(|m, key, cx| {
                        m.draft.defaults.look = key.to_string();
                        m.changed(cx);
                    });
            }
            ui.toggle("no_sensor", &t.no_sensor, d.no_sensor_at_start())
                .on_change(|m, on, cx| {
                    m.draft.defaults.sensors = if on { "none".into() } else { String::new() };
                    m.changed(cx);
                });
            ui.hint(&t.reload_note).id("reload_note");
        })
        .collapsible()
        .closed();

        // ---- reports, the product database, looks
        ui.section("more", &t.more, |ui| {
            ui.grid(280.0, |ui| {
                ui.text("report_style", &t.report_style, &d.report.style)
                    .placeholder("report-style.typ")
                    .on_change(|m, text, cx| {
                        m.draft.report.style = text.trim().to_string();
                        m.changed(cx);
                    });
                ui.text("products_url", &t.products_url, &d.products.url)
                    .placeholder("https://gldf-search.de")
                    .on_change(|m, text, cx| {
                        m.draft.products.url = text.trim().to_string();
                        m.changed(cx);
                    });
                ui.text("products_title", &t.products_title, &d.products.title)
                    .on_change(|m, text, cx| {
                        m.draft.products.title = text.trim().to_string();
                        m.changed(cx);
                    });
                ui.text("products_suggest", &t.products_suggest, &d.products.suggest)
                    .on_change(|m, text, cx| {
                        m.draft.products.suggest = text.trim().to_string();
                        m.changed(cx);
                    });
            })
            .id("values");
            ui.heading(&t.looks).id("looks_title");
            ui.list("looks", |ui| {
                for (i, look) in d.looks.iter().enumerate() {
                    ui.item(&format!("k{i}"), |ui| {
                        ui.text("name", &t.look_name, look.name.trim()).on_change(
                            move |m, text, cx| {
                                let name = text.trim().to_string();
                                if name.is_empty() {
                                    return;
                                }
                                if m.draft.defaults.look.trim() == m.draft.looks[i].name.trim() {
                                    m.draft.defaults.look = name.clone();
                                }
                                m.draft.looks[i].name = name;
                                m.changed(cx);
                            },
                        );
                        ui.text("file", &t.look_file, look.file.trim())
                            .placeholder("themes/ours.css")
                            .on_change(move |m, text, cx| {
                                let file = text.trim().to_string();
                                if file.is_empty() {
                                    return;
                                }
                                m.draft.looks[i].file = file;
                                m.changed(cx);
                            });
                        ui.button("remove", format!("🗑 {}", t.remove))
                            .danger()
                            .on_press(move |m, cx| {
                                if i < m.draft.looks.len() {
                                    let gone = m.draft.looks.remove(i);
                                    if m.draft.defaults.look.trim() == gone.name.trim() {
                                        m.draft.defaults.look.clear();
                                    }
                                }
                                m.changed(cx);
                            });
                    });
                }
            });
            ui.button("add_look", &t.add_look).on_press(|m, cx| {
                let n = m.draft.looks.len() + 1;
                m.draft.looks.push(SiteLook {
                    name: format!("Look {n}"),
                    file: format!("themes/look{n}.css"),
                });
                m.changed(cx);
            });
        })
        .collapsible()
        .closed();

        // ---- the file
        let text = self.text();
        ui.resource("config", key_of(&text), |m, _| Resource::text(m.text()));
        ui.section("file", &t.file, |ui| {
            ui.text("file_name", &t.file_name, &self.file)
                .placeholder(config::FILE)
                .on_change(|m, text, _| {
                    let name: String = text
                        .trim()
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                        .take(60)
                        .collect();
                    m.file = if name.is_empty() {
                        config::FILE.to_string()
                    } else {
                        name
                    };
                });
            ui.hint(&t.file_name_hint).id("file_name_hint");
            ui.mono(&text).id("json").hook("admin-json");
            ui.row(|ui| {
                ui.button("save", fill(&t.save, &[("{file}", self.file.clone())]))
                    .primary()
                    .on_press(|m, cx| {
                        cx.effect(Effect::SaveFile {
                            name: m.file.clone(),
                            mime: "application/json".into(),
                            resource: "config".into(),
                        })
                    });
                ui.button("copy", if self.copied { &t.copied } else { &t.copy })
                    .on_press(|m, cx| {
                        cx.effect(Effect::CopyText { text: m.text() });
                        m.copied = true;
                    });
                ui.button("reset", &t.reset)
                    .enabled(!own)
                    .on_press(|m, cx| {
                        m.draft = (*config::site()).clone();
                        m.opened = None;
                        m.changed(cx);
                    });
            })
            .wrap()
            .id("actions");
        })
        .hook("admin-file")
        .fact("own", own);
        let _ = CAP_CSS_VARIABLES;
    }
}

#[cfg(test)]
mod tests;
