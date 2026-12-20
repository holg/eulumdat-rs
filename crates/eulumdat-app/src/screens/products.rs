//! The product database: find a luminaire in a gldf-search index and take
//! one of its variants as the luminaire in work.
//!
//! The index is named in `candelabra.config.json` (`products.url`); without
//! one the tool is not offered. The screen asks the shell to fetch
//! (`Effect::Fetch`): the index's tools API for the search
//! (`/api/tools/v1/search`), `/api/ldc/<key>` for the variant picked. What is
//! picked goes through the app like an opened file, so it joins the project
//! in use.

use crate::app::{CandelabraExt, Opened};
use crate::ui::{fill, Column, Cx, Effect, Env, LinkPairs, Row, Screen, Tone, Ui};
use serde::Deserialize;

pub mod filters;
use filters::{Filters, Shown};

/// Variants asked for at a time.
const PAGE: u32 = 30;
/// A search starts with this many characters.
const MIN_QUERY: usize = 2;

/// One variant of a product, as the index's tools API lists it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Item {
    pub key: String,
    pub manufacturer: String,
    pub product: String,
    pub variant: String,
    pub article: Option<String>,
    pub flux_lm: Option<f64>,
    pub power_w: Option<f64>,
    pub cct_k: Option<u32>,
    pub cri_ra: Option<u32>,
    /// How many of the product's variants fit the question (the item
    /// stands for its product).
    pub variants: Option<u32>,
    /// It has a 3D model, in the GLDF file `gldf` names.
    pub has_3d: bool,
    pub gldf: Option<String>,
}

impl Item {
    /// What the luminaire is called once taken.
    pub fn name(&self) -> String {
        let mut name = format!("{} {}", self.manufacturer.trim(), self.product.trim());
        let variant = self.variant.trim();
        if !variant.is_empty() && !self.product.contains(variant) {
            name.push(' ');
            name.push_str(variant);
        }
        name.trim().to_string()
    }

    /// A file name for it (the app names luminaires by their files).
    fn file(&self) -> String {
        let name: String = self
            .name()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("{}.ldt", name.trim())
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    total: u32,
    /// Where the next ones start; absent at the end.
    next: Option<u32>,
    /// What the index read out of the line ("≥ 3000 lm").
    understood: Vec<String>,
    items: Vec<Item>,
}

/// Where a search stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// Nothing asked yet.
    #[default]
    Idle,
    Searching,
    Found,
    /// The index did not answer.
    Failed,
}

#[derive(Clone, Debug, Default)]
pub struct ProductSearch {
    /// The index's address (no slash at its end); empty = none set up.
    pub base: String,
    /// What the index is called.
    pub title: String,
    pub query: String,
    /// What narrows the search beside its line.
    pub filters: Filters,
    /// The filters are shown.
    pub filters_open: bool,
    /// A 3D model being read: the product's name and the app's luminaire
    /// it belongs to.
    body: Option<(String, u64)>,
    /// What became of the last 3D model: `Some(true)` = taken.
    pub body_taken: Option<bool>,
    pub state: State,
    /// Counts the searches: an answer to an older one is dropped.
    asked: u32,
    pub total: u32,
    /// What the index read out of the search line, as it tells it.
    pub understood: Vec<String>,
    pub items: Vec<Item>,
    /// Where the index says the next variants start; `None`: no more.
    pub next: Option<u32>,
    /// The variant being read.
    pub loading: Option<Item>,
    /// The one taken last.
    pub taken: Option<String>,
    pub error: String,
}

/// Text as a part of a web address.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn number(v: Option<f64>) -> String {
    match v {
        Some(v) if v >= 100.0 => format!("{v:.0}"),
        Some(v) => format!("{v:.1}"),
        None => String::new(),
    }
}

impl ProductSearch {
    /// For an index at `base`.
    pub fn at(base: &str, title: &str) -> Self {
        let base = base.trim().trim_end_matches('/').to_string();
        Self {
            title: if title.trim().is_empty() {
                base.clone()
            } else {
                title.trim().to_string()
            },
            base,
            ..Self::default()
        }
    }

    fn search_url(&self, offset: u32) -> String {
        format!(
            "{}/api/tools/v1/search?q={}&limit={PAGE}&offset={offset}{}",
            self.base,
            encoded(self.query.trim()),
            self.filters.query(Shown::All)
        )
    }

    /// Asks for the query's first variants (`more`: the next ones).
    fn search(&mut self, more: bool, cx: &mut Cx<'_, Self>) {
        if self.base.is_empty() {
            return;
        }
        // (filters alone are a question too)
        if self.query.trim().chars().count() < MIN_QUERY && !self.filters.any() {
            self.state = State::Idle;
            self.items.clear();
            self.total = 0;
            self.next = None;
            return;
        }
        let offset = if more { self.next.unwrap_or(0) } else { 0 };
        self.asked += 1;
        self.state = State::Searching;
        cx.effect(Effect::Fetch {
            id: format!("search:{}:{offset}", self.asked),
            url: self.search_url(offset),
        });
    }

    fn pick(&mut self, key: &str, cx: &mut Cx<'_, Self>) {
        let Some(item) = self.items.iter().find(|i| i.key == key).cloned() else {
            return;
        };
        self.error.clear();
        cx.effect(Effect::Fetch {
            id: format!("ldc:{}", item.key),
            url: format!("{}/api/ldc/{}", self.base, item.key),
        });
        self.loading = Some(item);
    }
}

impl Screen for ProductSearch {
    const ROUTE: &'static str = "products";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let config = crate::config::get();
        let mut s = Self::at(&config.products.url, &config.products.title);
        if let Some((_, q)) = link.iter().find(|(k, _)| k == "q") {
            s.query = q.clone();
        }
        s.filters
            .take_link(|key| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()));
        s.filters_open = s.filters.any();
        s
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        // a link's query is searched once the screen is up
        if self.state == State::Idle
            && self.asked == 0
            && (!self.query.trim().is_empty() || self.filters.any())
        {
            self.search(false, cx);
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let t = cx.env.locale.ui.products.clone();
        if let Some(rest) = name.strip_prefix("search:") {
            let mut parts = rest.split(':');
            let asked: u32 = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let offset: u32 = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            if asked != self.asked {
                return;
            }
            match serde_json::from_slice::<Answer>(&bytes) {
                Ok(answer) if !bytes.is_empty() => {
                    if offset == 0 {
                        self.items.clear();
                    }
                    for item in answer.items {
                        if !self.items.iter().any(|i| i.key == item.key) {
                            self.items.push(item);
                        }
                    }
                    self.total = answer.total;
                    self.understood = answer.understood;
                    self.next = answer.next;
                    self.state = State::Found;
                }
                _ => self.state = State::Failed,
            }
        } else if let Some(key) = name.strip_prefix("ldc:") {
            let Some(item) = self.loading.take().filter(|i| i.key == key) else {
                return;
            };
            let unreadable = || fill(&t.unreadable, &[("{name}", item.name())]);
            if bytes.is_empty() {
                self.error = unreadable();
                return;
            }
            match cx.env.app.open_file(&item.file(), &bytes) {
                Ok(Opened::Luminaire) => {
                    self.taken = Some(item.name());
                    cx.toast(fill(&t.taken, &[("{name}", item.name())]));
                    // its 3D model, for the Light scene
                    self.body_taken = None;
                    self.body = None;
                    if let Some(gldf) = item.gldf.as_deref().filter(|_| item.has_3d) {
                        if filters::READS_BODIES {
                            self.body = Some((item.name(), filters::luminaire_mark(cx)));
                            cx.effect(Effect::Fetch {
                                id: format!("body:{}", item.key),
                                url: filters::gldf_url(&self.base, gldf),
                            });
                        }
                    }
                }
                _ => self.error = unreadable(),
            }
        } else if name.starts_with("body:") {
            let Some((_, mark)) = self.body.take() else {
                return;
            };
            self.body_taken = Some(!bytes.is_empty() && filters::give_body(cx, mark, &bytes));
        }
    }

    fn link(&self) -> LinkPairs {
        let mut link = Vec::new();
        if !self.query.trim().is_empty() {
            link.push(("q".into(), self.query.trim().to_string()));
        }
        link.extend(self.filters.link());
        link
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.products;
        ui.screen().title(&t.title);
        if self.base.is_empty() {
            ui.notice("not_set", &t.not_set);
            return;
        }
        ui.hint(&t.intro).id("intro");
        ui.text("q", &t.search, &self.query)
            .search()
            .live()
            .debounce(350)
            .placeholder(&t.placeholder)
            .hook("products-query")
            .on_change(|m, text, cx| {
                if m.query.trim() != text.trim() {
                    m.query = text.to_string();
                    m.search(false, cx);
                }
            });
        ui.section("filters", &t.filters, |ui| {
            self.filters.view(
                ui,
                Shown::All,
                |m| &mut m.filters,
                |m, cx| m.search(false, cx),
            );
            ui.hint(&t.filters_note).id("note");
        })
        .collapsible()
        .open(self.filters_open)
        .on_open(|m, open, _| m.filters_open = open)
        .hook("products-filters")
        .fact("set", self.filters.any());
        match self.state {
            State::Searching if self.items.is_empty() => {
                ui.hint(&t.searching).id("status");
            }
            State::Failed => {
                ui.notice("status", &t.failed).tone(Tone::Error);
            }
            State::Found if self.items.is_empty() => {
                ui.hint(&t.none).id("status");
            }
            State::Idle => {}
            _ => {
                ui.hint(fill(
                    &t.found,
                    &[
                        ("{shown}", self.items.len().to_string()),
                        ("{total}", self.total.to_string()),
                    ],
                ))
                .id("status");
            }
        }
        if !self.understood.is_empty() && self.state != State::Failed {
            ui.hint(fill(
                &t.understood,
                &[("{list}", self.understood.join(" · "))],
            ))
            .id("understood")
            .hook("products-understood");
        }
        if let Some(item) = &self.loading {
            ui.hint(fill(&t.loading, &[("{name}", item.name())]))
                .id("loading");
        }
        if !self.error.is_empty() {
            ui.notice("error", &self.error).tone(Tone::Error);
        }
        if let Some(name) = &self.taken {
            ui.notice("taken", fill(&t.taken, &[("{name}", name.clone())]))
                .tone(Tone::Good)
                .hook("products-taken");
            let named = [("{name}", name.clone())];
            match (&self.body, self.body_taken) {
                (Some(_), _) => {
                    ui.hint(fill(&t.body_reading, &named)).id("body");
                }
                (None, Some(true)) => {
                    ui.notice("body", fill(&t.body_taken, &named))
                        .tone(Tone::Good)
                        .hook("products-body");
                }
                (None, Some(false)) => {
                    ui.hint(fill(&t.body_failed, &named)).id("body");
                }
                _ => {}
            }
            ui.row(|ui| {
                ui.button("diagrams", &t.diagrams)
                    .primary()
                    .on_press(|_, cx| {
                        cx.effect(Effect::Navigate {
                            route: "diagrams".into(),
                            link: Vec::new(),
                        })
                    });
                ui.button("interior", &t.interior).on_press(|_, cx| {
                    cx.effect(Effect::Navigate {
                        route: "interior".into(),
                        link: Vec::new(),
                    })
                });
            })
            .wrap()
            .id("go");
        }
        if !self.items.is_empty() {
            let columns = vec![
                Column::new("manufacturer", &t.col_manufacturer),
                Column::new("product", &t.col_product),
                Column::new("variant", &t.col_variant),
                Column::new("article", &t.col_article),
                Column::new("flux", &t.col_flux).end(),
                Column::new("power", &t.col_power).end(),
                Column::new("cct", &t.col_cct).end(),
                Column::new("cri", &t.col_cri).end(),
                Column::new("model", "3D"),
            ];
            let rows = self
                .items
                .iter()
                .map(|i| {
                    Row::new(
                        &i.key,
                        vec![
                            i.manufacturer.clone(),
                            i.product.clone(),
                            match i.variants {
                                Some(n) if n > 1 => format!("{} (+{})", i.variant, n - 1),
                                _ => i.variant.clone(),
                            },
                            i.article.clone().unwrap_or_default(),
                            number(i.flux_lm),
                            number(i.power_w),
                            i.cct_k.map(|v| v.to_string()).unwrap_or_default(),
                            i.cri_ra.map(|v| v.to_string()).unwrap_or_default(),
                            if i.has_3d {
                                "✓".into()
                            } else {
                                String::new()
                            },
                        ],
                    )
                })
                .collect();
            let picked: Vec<String> = self.loading.iter().map(|i| i.key.clone()).collect();
            ui.table("found", columns, rows)
                .selection(picked)
                .hook("products-found")
                .fact("rows", self.items.len())
                .fact("total", self.total)
                .on_select(|m, keys, cx| {
                    if let Some(key) = keys.first() {
                        let key = key.clone();
                        m.pick(&key, cx);
                    }
                });
            if self.next.is_some() {
                ui.button("more", &t.more)
                    .enabled(self.state != State::Searching)
                    .on_press(|m, cx| m.search(true, cx));
            }
        }
        ui.hint(fill(&t.source, &[("{title}", self.title.clone())]))
            .id("source");
    }
}

#[cfg(test)]
mod tests;
