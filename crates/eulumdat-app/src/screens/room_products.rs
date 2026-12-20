//! Luminaires for a room: products of the product database, each laid out
//! in the designer's room for its target and ordered by what they need.
//!
//! A part of the Interior designer. The calculation is the calculation
//! API's (`products.suggest` in `candelabra.config.json`: the address of a
//! catalogue's `suggest` endpoint); the room gives the search its profile
//! there (mounting at the ceiling, a flux range that fits, Ra and IP of the
//! room type). A row picked is read from the index (`products.url`) and
//! becomes the luminaire in work.

use super::products::filters::{self, Filters, Shown};
use crate::app::{CandelabraExt, Opened};
use crate::ui::{fill, Column, Cx, Effect, Env, LinkPairs, Opt, Row, Screen, Tone, Ui};
use eulumdat::zonal::RoomPreset;
use serde::Deserialize;

/// The room asked about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub workplane: f64,
    pub target: f64,
    pub maintenance: f64,
    /// The API's room type; empty = none.
    pub room_type: &'static str,
}

/// What the calculation API calls a room preset.
pub fn room_type(preset: RoomPreset) -> &'static str {
    match preset {
        RoomPreset::OpenOffice | RoomPreset::PrivateOffice => "office",
        RoomPreset::Classroom => "classroom",
        RoomPreset::ConferenceRoom => "meeting",
        RoomPreset::Corridor => "corridor",
        RoomPreset::Restroom => "restroom",
        RoomPreset::Kitchen => "kitchen",
        RoomPreset::Retail => "retail",
        RoomPreset::Workshop => "workshop",
        RoomPreset::Warehouse => "storage",
        _ => "",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Product {
    pub key: String,
    pub manufacturer: String,
    pub product: String,
    pub variant: String,
    /// It has a 3D model, in the GLDF file `gldf` names.
    pub has_3d: bool,
    pub gldf: Option<String>,
}

/// One product in the room, as the API answers it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Suggestion {
    pub item: Product,
    pub count: u32,
    pub grid: [u32; 2],
    pub em_lx: f64,
    pub u0: f64,
    pub power_w: Option<f64>,
    pub power_w_per_m2: Option<f64>,
    pub meets: bool,
}

impl Suggestion {
    fn name(&self) -> String {
        format!(
            "{} {}",
            self.item.manufacturer.trim(),
            self.item.product.trim()
        )
        .trim()
        .to_string()
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    total: u32,
    calculated: u32,
    understood: Vec<String>,
    suggestions: Vec<Suggestion>,
    /// The server's time limit was reached.
    partial: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Asking,
    Found,
    Failed,
}

/// The part's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomProducts {
    /// The suggest endpoint; empty = the part shows nothing.
    pub suggest: String,
    /// The index the picked variant is read from.
    pub base: String,
    pub room: Asked,
    /// "", recessed, surface or pendant.
    pub mounting: String,
    /// Words that narrow the candidates ("4000 K", a manufacturer).
    pub query: String,
    /// Ask for a uniformity of 0.6.
    pub even: bool,
    /// Light colour and a 3D model (the room sets the rest).
    pub filters: Filters,
    /// A 3D model being read: the app's luminaire it belongs to.
    body: Option<u64>,
    /// What became of the last 3D model: `Some(true)` = taken.
    pub body_taken: Option<bool>,
    /// The last answer was cut short by the server's time limit.
    pub partial: bool,
    pub state: State,
    asked: u32,
    pub total: u32,
    pub calculated: u32,
    pub understood: Vec<String>,
    pub found: Vec<Suggestion>,
    pub loading: Option<Suggestion>,
    pub taken: Option<String>,
    pub error: String,
}

fn encoded(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

impl RoomProducts {
    /// The part as the app's settings set it up.
    pub fn hosted() -> Self {
        let config = crate::config::get();
        Self::at(&config.products.suggest, &config.products.url)
    }

    pub fn at(suggest: &str, base: &str) -> Self {
        Self {
            suggest: suggest.trim().to_string(),
            base: base.trim().trim_end_matches('/').to_string(),
            ..Self::default()
        }
    }

    /// Whether the part has anything to show.
    pub fn offered(&self) -> bool {
        !self.suggest.is_empty() && !self.base.is_empty()
    }

    /// The host's room; what was found for another room is dropped.
    pub fn show(&mut self, room: Asked) {
        if self.room != room {
            self.room = room;
            if self.state != State::Idle {
                self.state = State::Idle;
                self.found.clear();
                self.asked += 1;
            }
        }
    }

    pub fn url(&self) -> String {
        let r = &self.room;
        let mut url = format!(
            "{}{}q={}&length={:.2}&width={:.2}&height={:.2}&workplane_height={:.2}\
             &maintenance_factor={:.2}&target_lx={:.0}&candidates=30",
            self.suggest,
            if self.suggest.contains('?') { '&' } else { '?' },
            encoded(self.query.trim()),
            r.length,
            r.width,
            r.height,
            r.workplane,
            r.maintenance.clamp(0.01, 1.0),
            r.target
        );
        if !r.room_type.is_empty() {
            url.push_str(&format!("&room_type={}", r.room_type));
        }
        if !self.mounting.is_empty() {
            url.push_str(&format!("&mounting={}", self.mounting));
        }
        if self.even {
            url.push_str("&u0_min=0.6");
        }
        url.push_str(&self.filters.query(Shown::Room));
        url
    }

    fn ask(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.offered() {
            return;
        }
        self.asked += 1;
        self.state = State::Asking;
        self.error.clear();
        self.taken = None;
        cx.effect(Effect::Fetch {
            id: format!("suggest:{}", self.asked),
            url: self.url(),
        });
    }

    fn pick(&mut self, key: &str, cx: &mut Cx<'_, Self>) {
        let Some(s) = self.found.iter().find(|s| s.item.key == key).cloned() else {
            return;
        };
        self.error.clear();
        cx.effect(Effect::Fetch {
            id: format!("suggested:{key}"),
            url: format!("{}/api/ldc/{key}", self.base),
        });
        self.loading = Some(s);
    }

    /// Whether an answer of the shell is this part's.
    pub fn takes(name: &str) -> bool {
        name.starts_with("suggest:")
            || name.starts_with("suggested:")
            || name.starts_with("suggested-body:")
    }
}

impl Screen for RoomProducts {
    const ROUTE: &'static str = "room-products";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::hosted()
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let t = cx.env.locale.ui.products.clone();
        if let Some(asked) = name.strip_prefix("suggest:") {
            if asked.parse() != Ok(self.asked) {
                return;
            }
            match serde_json::from_slice::<Answer>(&bytes) {
                Ok(a) if !bytes.is_empty() => {
                    self.total = a.total;
                    self.calculated = a.calculated;
                    self.understood = a.understood;
                    self.found = a.suggestions;
                    self.partial = a.partial;
                    self.state = State::Found;
                }
                _ => self.state = State::Failed,
            }
        } else if name.starts_with("suggested-body:") {
            let Some(mark) = self.body.take() else {
                return;
            };
            self.body_taken = Some(!bytes.is_empty() && filters::give_body(cx, mark, &bytes));
        } else if let Some(key) = name.strip_prefix("suggested:") {
            let Some(s) = self.loading.take().filter(|s| s.item.key == key) else {
                return;
            };
            let unreadable = || fill(&t.unreadable, &[("{name}", s.name())]);
            if bytes.is_empty() {
                self.error = unreadable();
                return;
            }
            match cx.env.app.open_file(&format!("{}.ldt", s.name()), &bytes) {
                Ok(Opened::Luminaire) => {
                    cx.toast(fill(&t.taken, &[("{name}", s.name())]));
                    self.taken = Some(s.name());
                    // its 3D model, for the Light scene
                    self.body_taken = None;
                    self.body = None;
                    if let Some(gldf) = s.item.gldf.as_deref().filter(|_| s.item.has_3d) {
                        if filters::READS_BODIES {
                            self.body = Some(filters::luminaire_mark(cx));
                            cx.effect(Effect::Fetch {
                                id: format!("suggested-body:{key}"),
                                url: filters::gldf_url(&self.base, gldf),
                            });
                        }
                    }
                }
                _ => self.error = unreadable(),
            }
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        if !self.offered() {
            return;
        }
        let env = ui.env();
        let t = &env.locale.ui.products;
        ui.section("products", &t.room_title, |ui| {
            ui.hint(&t.room_intro).id("intro");
            let mountings = vec![
                Opt::new("any", &t.mounting_any),
                Opt::new("recessed", &t.mounting_recessed),
                Opt::new("surface", &t.mounting_surface),
                Opt::new("pendant", &t.mounting_pendant),
            ];
            let mounting = if self.mounting.is_empty() {
                "any"
            } else {
                self.mounting.as_str()
            };
            ui.choice("mounting", &t.mounting, mounting, mountings)
                .on_change(|m, key, _| {
                    m.mounting = if key == "any" {
                        String::new()
                    } else {
                        key.to_string()
                    }
                });
            ui.text("q", &t.room_words, &self.query)
                .placeholder(&t.room_words_hint)
                .on_change(|m, text, _| m.query = text.trim().to_string());
            ui.toggle("even", &t.room_even, self.even)
                .on_change(|m, on, _| m.even = on);
            self.filters
                .view(ui, Shown::Room, |m| &mut m.filters, |_, _| {});
            ui.button("find", &t.room_find)
                .primary()
                .enabled(self.state != State::Asking)
                .hook("room-products-find")
                .on_press(|m, cx| m.ask(cx));
            match self.state {
                State::Idle => {}
                State::Asking => {
                    ui.hint(&t.room_finding).id("status");
                }
                State::Failed => {
                    ui.notice("status", &t.room_failed).tone(Tone::Error);
                }
                State::Found if self.found.is_empty() => {
                    ui.hint(&t.none).id("status");
                    if self.partial {
                        ui.notice("partial", &t.room_partial)
                            .tone(Tone::Warning)
                            .hook("room-products-partial");
                    }
                }
                State::Found => {
                    ui.hint(fill(
                        &t.room_found,
                        &[
                            ("{n}", self.calculated.to_string()),
                            ("{total}", self.total.to_string()),
                        ],
                    ))
                    .id("status");
                    if self.partial {
                        ui.notice("partial", &t.room_partial)
                            .tone(Tone::Warning)
                            .hook("room-products-partial");
                    }
                }
            }
            if self.state == State::Found && !self.understood.is_empty() {
                ui.hint(fill(
                    &t.understood,
                    &[("{list}", self.understood.join(" · "))],
                ))
                .id("understood");
            }
            if let Some(s) = &self.loading {
                ui.hint(fill(&t.loading, &[("{name}", s.name())]))
                    .id("loading");
            }
            if !self.error.is_empty() {
                ui.notice("error", &self.error).tone(Tone::Error);
            }
            if let Some(name) = &self.taken {
                ui.notice("taken", fill(&t.taken, &[("{name}", name.clone())]))
                    .tone(Tone::Good)
                    .hook("room-products-taken");
                let named = [("{name}", name.clone())];
                match (self.body, self.body_taken) {
                    (Some(_), _) => {
                        ui.hint(fill(&t.body_reading, &named)).id("body");
                    }
                    (None, Some(true)) => {
                        ui.notice("body", fill(&t.body_taken, &named))
                            .tone(Tone::Good)
                            .hook("room-products-body");
                    }
                    (None, Some(false)) => {
                        ui.hint(fill(&t.body_failed, &named)).id("body");
                    }
                    _ => {}
                }
            }
            if self.state == State::Found && !self.found.is_empty() {
                let columns = vec![
                    Column::new("meets", ""),
                    Column::new("product", &t.col_product),
                    Column::new("count", &t.room_col_count).end(),
                    Column::new("em", "lx").end(),
                    Column::new("u0", "U₀").end(),
                    Column::new("power", "W").end(),
                ];
                let rows = self
                    .found
                    .iter()
                    .map(|s| {
                        Row::new(
                            &s.item.key,
                            vec![
                                if s.meets {
                                    "✓".into()
                                } else {
                                    "–".to_string()
                                },
                                s.name(),
                                format!("{} ({}×{})", s.count, s.grid[0], s.grid[1]),
                                format!("{:.0}", s.em_lx),
                                format!("{:.2}", s.u0),
                                s.power_w.map(|w| format!("{w:.0}")).unwrap_or_default(),
                            ],
                        )
                    })
                    .collect();
                let picked: Vec<String> = self.loading.iter().map(|s| s.item.key.clone()).collect();
                ui.table("found", columns, rows)
                    .selection(picked)
                    .hook("room-products-found")
                    .fact("rows", self.found.len())
                    .fact("meeting", self.found.iter().filter(|s| s.meets).count())
                    .on_select(|m, keys, cx| {
                        if let Some(key) = keys.first() {
                            let key = key.clone();
                            m.pick(&key, cx);
                        }
                    });
                ui.hint(&t.room_note).id("note");
            }
        })
        .collapsible()
        .closed()
        .hook("room-products");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppCtx;
    use crate::ui::{EventKind, Kind, Session, UiEvent, Value};

    fn fetches(s: &mut Session<RoomProducts>) -> Vec<(String, String)> {
        s.take_effects()
            .into_iter()
            .filter_map(|e| match e {
                Effect::Fetch { id, url } => Some((id, url)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn asked_listed_and_taken() {
        let app = AppCtx::new();
        let mut part = RoomProducts::at(
            "https://api.example/api/v1/catalogs/pim/suggest",
            "https://pim.example/",
        );
        part.show(Asked {
            length: 8.0,
            width: 6.0,
            height: 2.8,
            workplane: 0.75,
            target: 500.0,
            maintenance: 0.8,
            room_type: room_type(RoomPreset::PrivateOffice),
        });
        let mut s = Session::<RoomProducts>::with_model(Env::new("en").in_app(&app), part);
        s.dispatch(UiEvent::change(
            "products/mounting",
            Value::Text("recessed".into()),
        ));
        s.dispatch(UiEvent::change("products/even", Value::Bool(true)));
        s.dispatch(UiEvent::press("products/find"));
        let asked = fetches(&mut s);
        assert_eq!(asked.len(), 1);
        assert_eq!(
            asked[0].1,
            "https://api.example/api/v1/catalogs/pim/suggest?q=&length=8.00&width=6.00\
             &height=2.80&workplane_height=0.75&maintenance_factor=0.80&target_lx=500\
             &candidates=30&room_type=office&mounting=recessed&u0_min=0.6"
        );
        let answer = serde_json::json!({
            "total": 40, "calculated": 2, "understood": ["mounting: recessed (or not declared)"],
            "suggestions": [
                { "item": { "key": "aa/0", "manufacturer": "ACME", "product": "Panel" },
                  "count": 12, "grid": [4, 3], "em_lx": 512.0, "u0": 0.61,
                  "power_w": 360.0, "power_w_per_m2": 7.5, "meets": true },
                { "item": { "key": "bb/1", "manufacturer": "ACME", "product": "Spot" },
                  "count": 30, "grid": [6, 5], "em_lx": 505.0, "u0": 0.4, "meets": false }
            ]
        });
        // an older question's answer is dropped
        s.give("suggest:0", answer.to_string().into_bytes());
        assert!(s.model().found.is_empty());
        s.give(&asked[0].0, answer.to_string().into_bytes());
        let Kind::Table(table) = &s.table().get("products/found").expect("the table").kind else {
            panic!()
        };
        assert_eq!(table.rows.len(), 2);
        assert_eq!(
            table.rows[0].cells[..4],
            ["✓", "ACME Panel", "12 (4×3)", "512"]
        );
        assert_eq!(table.rows[1].cells[0], "–");
        // a row taken is read from the index and becomes the luminaire
        s.dispatch(UiEvent::new(
            "products/found",
            EventKind::Select {
                keys: vec!["aa/0".into()],
            },
        ));
        let read = fetches(&mut s);
        assert_eq!(read[0].1, "https://pim.example/api/ldc/aa/0");
        let ldt = crate::screens::luminaire::sample("road-luminaire")
            .expect("the road sample")
            .ldt
            .to_ldt()
            .into_bytes();
        s.give(&read[0].0, ldt);
        assert!(s.table().get("products/taken").is_some());
        assert!(app.luminaire().is_some());
        // another room: what was found is gone
        s.update(|m, _| {
            let mut room = m.room.clone();
            room.length = 10.0;
            m.show(room);
        });
        assert!(s.table().get("products/found").is_none());
        assert!(s.table().problems().is_empty());
        // not set up: nothing shown
        let none = Session::<RoomProducts>::with_model(Env::new("de"), RoomProducts::default());
        assert!(none.table().get("products").is_none());
    }
}
