//! The globe of geodb-rs in the native apps (capability [`CAP_GLOBE`]): the
//! shell draws the globe (its own wgpu view) and hosts this panel beside it.
//! The panel searches places, lists the cities around the centre of view,
//! shows the one chosen (country, coordinates, time zone) and hands it to a
//! tool that asked for a place (`pick_place`), or opens the daylight sky
//! there.
//!
//! The host fills what only it knows ([`GlobePanel::found`] for the search
//! text, [`GlobePanel::around`], the centre, `ready`) and answers the
//! intents ([`intent`]).

use serde::{Deserialize, Serialize};

use crate::screens::light_scene::Place;
use crate::ui::{fill, fmt, Cx, Effect, Env, LinkPairs, Opt, Screen, Tone, Ui};

/// A shell that draws the globe.
pub const CAP_GLOBE: &str = "globe";

/// The intents of the panel (`arg` as JSON).
pub mod intent {
    /// Fly to `{lat, lon, dist}` (dist in earth radii from the centre).
    pub const FLY: &str = "globe_fly";
    /// The place chosen, `{place}` ([`super::Place`]), for the tool that
    /// asked; the shell goes back there with it.
    pub const USE: &str = "globe_use";
    /// Back to the tool that asked, without a place.
    pub const CANCEL: &str = "globe_cancel";
}

/// A place the search found (a city, a region or a country).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub label: String,
    /// "Country", "Region of …", "City in …".
    pub detail: String,
    pub emoji: String,
    pub lat: f64,
    pub lon: f64,
    /// The camera's distance that frames it (earth radii).
    pub dist: f64,
}

/// A city around the centre of view, with its time zone as the app keeps
/// it (standard UTC offset and summer time rule).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub name: String,
    pub region: String,
    pub country: String,
    pub emoji: String,
    pub lat: f64,
    pub lon: f64,
    pub dist_km: f64,
    /// IANA name ("Europe/Berlin"); empty when the database has none.
    pub timezone: String,
    pub utc: f32,
    /// `"eu"`, `"us"`, `"south"` or `"none"`.
    pub dst: String,
}

impl Spot {
    /// As the app's place ("🇨🇭 Zürich, Switzerland").
    pub fn place(&self) -> Place {
        let name = if self.country.is_empty() {
            self.name.clone()
        } else {
            format!("{}, {}", self.name, self.country)
        };
        Place {
            label: format!("{} {name}", self.emoji).trim().to_string(),
            lat: self.lat,
            lon: self.lon,
            utc: self.utc,
            dst: self.dst.clone(),
        }
    }
}

/// The panel's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlobePanel {
    /// The search text (the host searches when it changes).
    pub query: String,
    /// What the host found for `query`.
    pub found: Vec<Found>,
    /// The cities around the centre of view (the host's).
    pub around: Vec<Spot>,
    /// The city chosen among `around`.
    pub chosen: Option<usize>,
    /// The centre of view: latitude, longitude, altitude in km.
    pub centre: [f64; 3],
    /// The globe has its data (else it is being prepared).
    pub ready: bool,
    /// A tool asked for a place: its name (the panel then picks).
    pub asking: Option<String>,
    /// The detail maps the host offers, the one chosen (its key; empty =
    /// none) and what its tiles are doing.
    pub maps: Vec<MapChoice>,
    pub map: String,
    pub tiles: TileState,
    /// The relief's hill shading and contour lines, the coastlines.
    pub shading: bool,
    pub isohypses: bool,
    pub coastlines: bool,
    /// Where a link asked the globe to look first (latitude, longitude,
    /// distance from the earth's centre in its radii; 0 = as it is): the
    /// host flies there once and takes it.
    pub start: Option<[f64; 3]>,
}

/// A detail map a host offers (a tile service).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapChoice {
    pub key: String,
    pub label: String,
    /// Whose the pictures are (shown while it is on).
    pub credit: String,
}

/// What the detail tiles are doing (the host's).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TileState {
    #[default]
    Off,
    /// The view is wider than the map's coarsest level.
    Far,
    Loading,
    Shown {
        level: u8,
        metres: f64,
        loaded: usize,
        total: usize,
    },
    Failed(String),
}

/// Kept values: the layers chosen last.
const KEEP_MAP: &str = "globe_map";
const KEEP_SHADING: &str = "globe_shading";
const KEEP_ISOHYPSES: &str = "globe_isohypses";
const KEEP_COAST: &str = "globe_coastlines";

impl GlobePanel {
    /// The place "Use this place" gives: the city chosen, else the one
    /// nearest to the centre of view.
    pub fn place(&self) -> Option<Place> {
        self.chosen
            .and_then(|i| self.around.get(i))
            .or_else(|| {
                self.around
                    .iter()
                    .min_by(|a, b| a.dist_km.total_cmp(&b.dist_km))
            })
            .map(Spot::place)
    }
}

/// "+1", "-3.5", "+5:45".
fn offset_text(utc: f32) -> String {
    let sign = if utc < 0.0 { '-' } else { '+' };
    let minutes = (utc.abs() * 60.0).round() as i32;
    match minutes % 60 {
        0 => format!("{sign}{}", minutes / 60),
        m => format!("{sign}{}:{m:02}", minutes / 60),
    }
}

/// "47.38° N, 8.54° E".
fn coords(lat: f64, lon: f64) -> String {
    format!(
        "{:.2}° {}, {:.2}° {}",
        lat.abs(),
        if lat < 0.0 { 'S' } else { 'N' },
        lon.abs(),
        if lon < 0.0 { 'W' } else { 'E' }
    )
}

/// "320 m", "12 km", "1 450 km".
fn altitude(km: f64) -> String {
    if km < 1.0 {
        format!("{:.0} m", km * 1000.0)
    } else {
        format!("{:.0} km", km)
    }
}

impl GlobePanel {
    /// The layers: a detail map while zoomed in, the relief, the coastlines.
    fn layers(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let t = &env.locale.ui.globe;
        ui.section("layers", &t.layers, |ui| {
            if !self.maps.is_empty() {
                let mut options = vec![Opt::new("", &t.map_none)];
                options.extend(self.maps.iter().map(|m| Opt::new(&m.key, &m.label)));
                ui.choice("map", &t.map, &self.map, options)
                    .hook("globe-map")
                    .on_change(|m, key, cx| {
                        m.map = key.to_string();
                        cx.store(KEEP_MAP, (!key.is_empty()).then_some(key));
                    });
                let state = match &self.tiles {
                    TileState::Off => None,
                    TileState::Far => Some((t.tiles_far.clone(), Tone::Muted)),
                    TileState::Loading => Some((t.tiles_loading.clone(), Tone::Muted)),
                    TileState::Shown {
                        level,
                        metres,
                        loaded,
                        total,
                    } => Some((
                        fill(
                            &t.tiles_shown,
                            &[
                                ("{level}", level.to_string()),
                                (
                                    "{m}",
                                    fmt::number(
                                        *metres,
                                        if *metres < 10.0 { 1 } else { 0 },
                                        env.decimal_comma,
                                    ),
                                ),
                                ("{n}", format!("{loaded}/{total}")),
                            ],
                        ),
                        Tone::Muted,
                    )),
                    TileState::Failed(e) => Some((
                        fill(&t.tiles_failed, &[("{error}", e.clone())]),
                        Tone::Warning,
                    )),
                };
                if let Some((text, tone)) = state {
                    ui.label(text).id("tiles").tone(tone).hook("globe-tiles");
                }
                if let Some(m) = self.maps.iter().find(|m| m.key == self.map) {
                    ui.hint(&m.credit).id("map_credit");
                    ui.hint(&t.tiles_note).id("tiles_note");
                }
            }
            ui.toggle("shading", &t.shading, self.shading)
                .on_change(|m, on, cx| {
                    m.shading = on;
                    cx.store(KEEP_SHADING, Some(if on { "1" } else { "0" }));
                });
            ui.toggle("isohypses", &t.isohypses, self.isohypses)
                .on_change(|m, on, cx| {
                    m.isohypses = on;
                    cx.store(KEEP_ISOHYPSES, Some(if on { "1" } else { "0" }));
                });
            ui.toggle("coastlines", &t.coastlines, self.coastlines)
                .on_change(|m, on, cx| {
                    m.coastlines = on;
                    cx.store(KEEP_COAST, Some(if on { "1" } else { "0" }));
                });
            ui.hint("Relief: ETOPO 2022 (NOAA NCEI) · coastlines: Natural Earth")
                .id("layer_credit");
        })
        .collapsible()
        .hook("globe-layers");
    }
}

impl Screen for GlobePanel {
    const ROUTE: &'static str = "globe-panel";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let on = |key: &str, default: bool| env.stored(key).map_or(default, |v| v == "1");
        let mut m = Self {
            map: env.stored(KEEP_MAP).unwrap_or("").to_string(),
            shading: on(KEEP_SHADING, true),
            isohypses: on(KEEP_ISOHYPSES, false),
            coastlines: on(KEEP_COAST, false),
            ..Self::default()
        };
        for (key, value) in link {
            match key.as_str() {
                "q" => m.query = value.clone(),
                "asking" => m.asking = Some(value.clone()),
                "map" => m.map = value.clone(),
                "shading" => m.shading = value == "1",
                "isohypses" => m.isohypses = value == "1",
                "coastlines" => m.coastlines = value == "1",
                "at" => {
                    let v: Vec<f64> = value
                        .split(',')
                        .filter_map(|p| p.trim().parse().ok())
                        .collect();
                    if v.len() >= 2 {
                        m.start = Some([v[0], v[1], v.get(2).copied().unwrap_or(0.0)]);
                    }
                }
                _ => {}
            }
        }
        m
    }

    fn link(&self) -> LinkPairs {
        if self.query.is_empty() {
            Vec::new()
        } else {
            vec![("q".to_string(), self.query.clone())]
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.globe;
        let sl = &env.locale.spectrum_lab;
        match &self.asking {
            Some(tool) => {
                ui.screen().title(&sl.globe_title);
                ui.label(fill(&t.asking, &[("{tool}", tool.clone())]))
                    .id("asking")
                    .tone(Tone::Accent);
                ui.hint(&sl.globe_hint).id("hint");
            }
            None => {
                ui.screen().title(format!("🌍 {}", t.title));
                ui.hint(&t.about).id("hint");
            }
        }
        if !self.ready {
            ui.progress("preparing", &t.preparing);
        }
        ui.text("search", &t.search, &self.query)
            .placeholder(&t.search_hint)
            .live()
            .hook("globe-search")
            .on_change(|m, v, _| {
                m.query = v.to_string();
                if v.trim().is_empty() {
                    m.found.clear();
                }
            });
        if !self.query.trim().is_empty() && self.query.trim().chars().count() >= 2 {
            if self.found.is_empty() {
                ui.hint(&t.none_found).id("none_found");
            } else {
                ui.list("found", |ui| {
                    for (i, f) in self.found.iter().enumerate() {
                        let (lat, lon, dist) = (f.lat, f.lon, f.dist);
                        ui.item(&format!("f{i}"), |ui| {
                            let label = format!("{} {} · {}", f.emoji, f.label, f.detail);
                            ui.button("go", label.trim())
                                .help(coords(lat, lon))
                                .on_press(move |m, cx| {
                                    m.chosen = None;
                                    cx.intent_with(
                                        intent::FLY,
                                        serde_json::json!({ "lat": lat, "lon": lon, "dist": dist }),
                                    );
                                });
                        });
                    }
                })
                .fact("found", self.found.len());
            }
        }
        let [lat, lon, alt] = self.centre;
        ui.label(fill(
            &t.centre,
            &[
                ("{lat}", format!("{lat:.2}°")),
                ("{lon}", format!("{lon:.2}°")),
                ("{alt}", altitude(alt)),
            ],
        ))
        .id("centre")
        .tone(Tone::Muted)
        .fact("lat", format!("{lat:.3}"))
        .fact("lon", format!("{lon:.3}"));
        // the city chosen (or the nearest one)
        let shown = self.chosen.and_then(|i| self.around.get(i)).or_else(|| {
            self.around
                .iter()
                .min_by(|a, b| a.dist_km.total_cmp(&b.dist_km))
        });
        if let Some(spot) = shown {
            ui.group("chosen", |ui| {
                ui.heading(format!("{} {}", spot.emoji, spot.name).trim().to_string())
                    .id("name");
                let region = [spot.region.as_str(), spot.country.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                if !region.is_empty() {
                    ui.label(region).id("region");
                }
                ui.label(coords(spot.lat, spot.lon)).id("coords");
                if !spot.timezone.is_empty() {
                    let dst = match spot.dst.as_str() {
                        "eu" => &t.dst_eu,
                        "us" => &t.dst_us,
                        "south" => &t.dst_south,
                        _ => &t.dst_none,
                    };
                    ui.label(fill(
                        &t.zone,
                        &[
                            ("{zone}", spot.timezone.clone()),
                            ("{offset}", offset_text(spot.utc)),
                            ("{dst}", dst.clone()),
                        ],
                    ))
                    .id("zone");
                }
                ui.row(|ui| {
                    if self.asking.is_some() {
                        let place = spot.place();
                        ui.button("use", &t.use_place)
                            .primary()
                            .hook("globe-use")
                            .on_press(move |_, cx| {
                                cx.intent_with(
                                    intent::USE,
                                    serde_json::json!({ "place": {
                                        "label": place.label,
                                        "lat": place.lat,
                                        "lon": place.lon,
                                        "utc": place.utc,
                                        "dst": place.dst,
                                    }}),
                                )
                            });
                    } else {
                        let place = spot.place();
                        ui.button("daylight", &t.daylight).on_press(move |_, cx| {
                            cx.effect(Effect::Navigate {
                                route: "daylight-sky".into(),
                                link: vec![
                                    ("skylat".into(), format!("{:.4}", place.lat)),
                                    ("skylon".into(), format!("{:.4}", place.lon)),
                                    ("skyutc".into(), format!("{}", place.utc)),
                                    ("skydst".into(), place.dst.clone()),
                                    ("skyname".into(), place.label.clone()),
                                ],
                            })
                        });
                    }
                })
                .wrap()
                .id("actions");
            })
            .hook("globe-chosen")
            .fact("timezone", &spot.timezone);
        }
        if self.asking.is_some() {
            ui.button("cancel", &sl.globe_close)
                .on_press(|_, cx| cx.intent(intent::CANCEL));
        }
        // the layers, then the (long) list of the cities around
        self.layers(ui, env);
        if !self.around.is_empty() {
            ui.section("around", &t.around, |ui| {
                ui.list("list", |ui| {
                    for (i, s) in self.around.iter().enumerate() {
                        let label = format!("{} {}", s.emoji, s.name).trim().to_string();
                        let detail = if s.region.is_empty() {
                            format!("{:.0} km", s.dist_km)
                        } else {
                            format!("{} · {:.0} km", s.region, s.dist_km)
                        };
                        let (lat, lon) = (s.lat, s.lon);
                        ui.item(&format!("a{i}"), |ui| {
                            let b = ui.button("go", format!("{label} · {detail}"));
                            let b = if self.chosen == Some(i) {
                                b.tone(Tone::Accent)
                            } else {
                                b
                            };
                            b.on_press(move |m, cx| {
                                m.chosen = Some(i);
                                cx.intent_with(
                                    intent::FLY,
                                    serde_json::json!({ "lat": lat, "lon": lon, "dist": 0.0 }),
                                );
                            });
                        });
                    }
                })
                .fact("cities", self.around.len());
            })
            .collapsible();
        }
        ui.hint(&t.credits).id("credits");
    }

    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {
        if !self.maps.is_empty() && !self.maps.iter().any(|m| m.key == self.map) {
            self.map.clear();
        }
        if self.chosen.is_some_and(|i| i >= self.around.len()) {
            self.chosen = None;
        }
    }
}

#[cfg(test)]
mod tests;
