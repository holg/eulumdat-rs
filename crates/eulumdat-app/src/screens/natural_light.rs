//! Natural light over an open area, as two parts of the Outdoor designer:
//! [`NaturalLight`] (on / off, the night, the time, the place, and what the
//! sun, the twilight sky or the moon gives on open ground then:
//! `eulumdat_scene::moon::SkyLight`) and [`NaturalLightResults`] (what that
//! adds to the luminaires' illuminance, and how far they could be dimmed).
//!
//! The luminaires' results stay their own: the natural light is shown next
//! to them. Fragments: a designer brings the luminaires' minimum and
//! average and its target; a place comes from the shell's place picker
//! (capability [`CAP_PLACE_PICKER`], intent `pick_place`) or is typed.

use eulumdat_scene::moon::{self, MoonTime, SkyLight};

use super::light_scene::sky_readout;
pub use super::light_scene::{Place, CAP_PLACE_PICKER};
use crate::ui::fmt::{fill, lx};
use crate::ui::{Cx, Env, LinkPairs, Screen, Tone, Ui};

/// What the fragment asks its host to do.
pub mod intent {
    /// Let the user pick a place: the host answers with
    /// [`super::NaturalLight::set_place`].
    pub const PICK_PLACE: &str = "pick_place";
}

/// Berlin, while no place was picked or typed.
const DEFAULT_PLACE: (f64, f64, f32, &str) = (52.52, 13.40, 1.0, "eu");

/// What natural light adds to the luminaires' minimum and average (lx),
/// and how far they could be dimmed then for the `target` minimum.
pub fn moon_results(min_lux: f64, avg_lux: f64, target: f64, moon: f64) -> MoonNumbers {
    let dim = if min_lux > 0.0 && min_lux >= target {
        Some(((target - moon) / min_lux).clamp(0.0, 1.0))
    } else {
        None
    };
    MoonNumbers {
        min_with: min_lux + moon,
        avg_with: avg_lux + moon,
        dim,
        alone_share: if target > 0.0 { moon / target } else { 0.0 },
    }
}

/// [`moon_results`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonNumbers {
    pub min_with: f64,
    pub avg_with: f64,
    /// Output (0–1) that keeps the target minimum with the natural light;
    /// `None` when the luminaires alone do not reach it.
    pub dim: Option<f64>,
    /// The natural light as a share of the target.
    pub alone_share: f64,
}

/// The settings part: when and where, and what the sky gives then.
#[derive(Clone, Debug)]
pub struct NaturalLight {
    /// A designer shows the results next to its own.
    pub hosted: bool,
    pub on: bool,
    /// "YYYY-MM-DD" (empty: today), and the local wall-clock hour.
    pub date: String,
    pub hour: f64,
    /// The place (Berlin while none was picked or typed).
    pub place: Option<Place>,
    /// What the sky gives (made in `derive`), and what for.
    sky: Option<SkyLight>,
    sky_of: String,
}

impl NaturalLight {
    fn new(hosted: bool, place: Option<Place>) -> Self {
        Self {
            hosted,
            on: false,
            date: String::new(),
            hour: 23.0,
            place,
            sky: None,
            sky_of: String::new(),
        }
    }

    /// The part of a designer (`place`: the one picked last, if any).
    pub fn hosted(place: Option<Place>) -> Self {
        Self::new(true, place)
    }

    /// When and where.
    pub fn time(&self) -> MoonTime {
        let (latitude, longitude, utc_offset, dst) = match &self.place {
            Some(p) => (p.lat, p.lon, p.utc, p.dst.clone()),
            None => (
                DEFAULT_PLACE.0,
                DEFAULT_PLACE.1,
                DEFAULT_PLACE.2,
                DEFAULT_PLACE.3.to_string(),
            ),
        };
        MoonTime {
            date: self.date.clone(),
            hour: self.hour as f32,
            latitude,
            longitude,
            utc_offset,
            dst,
            north_deg: 0.0,
        }
    }

    /// The natural light while the part is on.
    pub fn sky(&self) -> Option<&SkyLight> {
        self.sky.as_ref()
    }

    /// The natural light on open ground (lx) while the part is on.
    pub fn ground_lux(&self) -> Option<f64> {
        self.sky.as_ref().map(|s| f64::from(s.horizontal_lux))
    }

    /// A place from the shell's place picker.
    pub fn set_place(&mut self, place: Place) {
        self.place = Some(place);
    }

    /// A place typed by its coordinates: the clock of its longitude,
    /// without daylight saving.
    fn typed(&mut self, lat: f64, lon: f64) {
        // (a longitude beyond the date line comes round; one within it is
        // kept as typed)
        let lon = if (-180.0..=180.0).contains(&lon) {
            lon
        } else {
            (lon + 180.0).rem_euclid(360.0) - 180.0
        };
        self.place = Some(Place {
            label: format!("{lat:.2}°, {lon:.2}°"),
            lat: lat.clamp(-89.0, 89.0),
            lon,
            utc: (lon / 15.0).round() as f32,
            dst: "none".to_string(),
        });
    }
}

impl Screen for NaturalLight {
    const ROUTE: &'static str = "natural-light";

    /// A place the shell's globe gave (`data` named `place`).
    fn data(&mut self, name: &str, data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        if name == "place" {
            if let Ok(place) = serde_json::from_value::<Place>(data.clone()) {
                self.set_place(place);
            }
        }
    }

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::new(false, None)
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if moon::parse_date(&self.date).is_none() {
            self.date = cx.env.today.clone();
        }
        let of = format!("{} {:?}", self.on, self.time());
        if of != self.sky_of {
            self.sky = self.on.then(|| self.time().sky()).flatten();
            self.sky_of = of;
        }
    }

    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.light_scene;
        if !self.hosted {
            ui.screen().title(&t.moon_title);
        }
        ui.section("natural", &t.moon_title, |ui| {
            ui.toggle("on", &t.moon_on, self.on)
                .on_change(|m, on, _| m.on = on);
            ui.hint(&env.locale.area_designer.moon.desc).id("desc");
            if !self.on {
                return;
            }
            // (one under the other: the part sits in a narrow sidebar)
            ui.text("date", &t.moon_date, &self.date)
                .date()
                .on_change(|m, text, _| {
                    if moon::parse_date(text).is_some() {
                        m.date = text.to_string();
                    }
                });
            ui.button("full", &t.moon_full).on_press(|m, _| {
                if let Some(date) = moon::next_full_moon(&m.time()) {
                    m.date = date;
                }
            });
            let minutes = (self.hour.fract() * 60.0).round() as u32;
            ui.slider("time", &t.moon_time, self.hour, 0.0..=23.75)
                .step(0.25)
                .shown_as(format!("{:02}:{minutes:02}", self.hour as u32))
                .live()
                .on_change(|m, v, _| m.hour = v);
            let time = self.time();
            let place = self
                .place
                .as_ref()
                .map_or("Berlin".to_string(), |p| p.label.clone());
            if env.has(CAP_PLACE_PICKER) {
                ui.row(|ui| {
                    ui.label(fill(&t.moon_place, &[("{place}", place)]))
                        .id("place");
                    ui.button("pick", &t.moon_pick)
                        .on_press(|_, cx| cx.intent(intent::PICK_PLACE));
                });
            } else {
                // no place picker at hand: the place by its coordinates
                ui.label(fill(&t.moon_place, &[("{place}", place)]))
                    .id("place");
                let s = &env.locale.area_designer.sitemap;
                ui.grid(120.0, |ui| {
                    ui.number("lat", &s.lat, time.latitude)
                        .range(-89.0..=89.0)
                        .decimals(2)
                        .on_change(|m, v, _| {
                            let lon = m.time().longitude;
                            m.typed(v, lon);
                        });
                    ui.number("lon", &s.lon, time.longitude)
                        .range(-180.0..=180.0)
                        .decimals(2)
                        .on_change(|m, v, _| {
                            let lat = m.time().latitude;
                            m.typed(lat, v);
                        });
                })
                .id("where");
            }
            if let Some(sk) = &self.sky {
                ui.label(sky_readout(t, sk))
                    .tone(Tone::Accent)
                    .id("readout")
                    .fact("lux", format!("{:.4}", sk.horizontal_lux))
                    .fact("kind", format!("{:?}", sk.kind).to_lowercase())
                    .hook("natural-light-readout");
            }
        })
        .hook("natural-light");
    }
}

/// The results part: the luminaires' minimum and average with the natural
/// light, and how far they could be dimmed then.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NaturalLightResults {
    /// The natural light on open ground (lx); `None`: the part is off.
    pub ground_lux: Option<f64>,
    /// The luminaires' minimum and average (lx).
    pub min_lux: f64,
    pub avg_lux: f64,
    /// The minimum the design is made for (lx).
    pub target: f64,
}

impl Screen for NaturalLightResults {
    const ROUTE: &'static str = "natural-light-results";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (t, d) = (&env.locale.area_designer.moon, &env.locale.designer);
        let Some(natural) = self.ground_lux.filter(|lux| *lux > 0.0) else {
            return;
        };
        let n = moon_results(self.min_lux, self.avg_lux, self.target, natural);
        let target = format!("{:.0}", self.target);
        ui.group("natural", |ui| {
            ui.heading(fill(&t.with_moon, &[("{lx}", lx(natural))]))
                .id("with")
                .tone(Tone::Accent);
            ui.grid(150.0, |ui| {
                ui.value("min", &d.min, format!("{} lx", lx(n.min_with)));
                ui.value("avg", &d.avg, format!("{} lx", lx(n.avg_with)));
            })
            .id("values");
            ui.hint(match n.dim {
                // by day (or in a bright moon over a low target)
                _ if natural >= self.target => fill(
                    &t.not_needed,
                    &[("{lx}", lx(natural)), ("{target}", target.clone())],
                ),
                Some(share) => fill(
                    &t.dim,
                    &[
                        ("{target}", target.clone()),
                        ("{pct}", format!("{:.0}", share * 100.0)),
                    ],
                ),
                None => fill(
                    &t.dim_none,
                    &[("{target}", target.clone()), ("{lx}", lx(natural))],
                ),
            })
            .id("dim");
            if natural < self.target {
                ui.hint(fill(
                    &t.alone,
                    &[
                        ("{target}", target),
                        ("{pct}", format!("{:.1}", n.alone_share * 100.0)),
                    ],
                ))
                .id("alone");
            }
        })
        .fact("lux", format!("{natural:.4}"))
        .fact(
            "dim",
            n.dim.map_or(String::new(), |share| format!("{share:.3}")),
        )
        .hook("natural-light-results");
    }
}

#[cfg(test)]
mod tests;
