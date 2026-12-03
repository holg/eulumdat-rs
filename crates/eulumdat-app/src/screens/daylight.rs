//! Daylight & Sky: a place and a moment, the sun and the moon there, and
//! the sky's light: its colours, a scene under it, the sun's path, the day
//! and the night in a strip, the moonlight of this night and of the next
//! thirty, and a trace of the sky onto open ground (illuminance, colour,
//! mesopic luminance).
//!
//! Positions and light are `eulumdat_daylight`'s, the pictures
//! [`crate::sky_viz`]'s, the trace [`crate::spectral::run_sky_trace`]'s.

use eulumdat_daylight::{
    DstRule, LocalDateTime, MoonPosition, Moonlight, NamedLocation, NightSummary, SolarPosition,
    LOCATIONS,
};

pub use super::light_scene::{Place, CAP_PLACE_PICKER};
use super::CAP_CSS_VARIABLES;
use crate::sky_viz::{self, NightBar, NightChartLabels, SceneKind};
use crate::spectral::{
    fmt_hour, format_lux, format_photons, mel_hint, mesopic_hint, moon_phase_label, run_sky_trace,
    sp_hint, SpectralResult,
};
use crate::ui::node::Claims;
use crate::ui::{fill, key_of, Cx, Env, LinkPairs, Opt, PointerPhase, Resource, Screen, Tone, Ui};

/// What the screen asks of a shell that can show places to pick from (the
/// capability [`CAP_PLACE_PICKER`]): the answer is [`DaylightSky::set_place`].
pub mod intent {
    pub const PICK_PLACE: &str = super::super::light_scene::intent::PICK_PLACE;
}

/// The sky's turbidity all pictures and numbers are made for (a clear sky).
const TURBIDITY: f64 = 2.5;
/// The nights of the month strip.
const NIGHTS: usize = 30;
/// Photons a trace can be asked for.
const PHOTONS: [(u64, &str); 4] = [
    (50_000, "50K"),
    (200_000, "200K"),
    (500_000, "500K"),
    (1_000_000, "1M"),
];

/// Where: one of the built-in places, the one picked, or typed coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    Preset(usize),
    Picked,
    Custom,
}

/// A built-in place's name in links and as an option's key (`"new-york"`).
fn slug(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}

fn dst_of(rule: &str) -> DstRule {
    match rule {
        "eu" => DstRule::Eu,
        "us" => DstRule::Us,
        "south" => DstRule::SouthernEu,
        _ => DstRule::None,
    }
}

fn scene_id(scene: SceneKind) -> &'static str {
    match scene {
        SceneKind::Road => "road",
        SceneKind::Room => "room",
        SceneKind::Plaza => "plaza",
    }
}

fn scene_of(id: &str) -> Option<SceneKind> {
    [SceneKind::Road, SceneKind::Room, SceneKind::Plaza]
        .into_iter()
        .find(|s| scene_id(*s) == id)
}

/// Lux with as many decimals as small values need.
fn lux(e: f64) -> String {
    if e >= 10.0 {
        format!("{e:.0}")
    } else if e >= 1.0 {
        format!("{e:.1}")
    } else if e >= 0.01 {
        format!("{e:.2}")
    } else {
        format!("{e:.3}")
    }
}

/// 384400 → "384 400".
fn thousands(v: f64) -> String {
    let n = v.round() as i64;
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// What follows from the place and the moment.
#[derive(Clone)]
struct Computed {
    /// The place and moment it was made for.
    key: u64,
    place: NamedLocation,
    sun: SolarPosition,
    moon: MoonPosition,
    /// The night the moment belongs to (noon to noon) and what it was
    /// made for.
    night_key: u64,
    night: Option<NightSummary>,
    /// The first of the month strip's nights, and each night's bar.
    bars: Vec<(LocalDateTime, NightBar)>,
}

/// The screen's state.
#[derive(Clone)]
pub struct DaylightSky {
    pub at: Where,
    /// The place picked with the shell's picker (it stays offered).
    pub picked: Option<Place>,
    /// Typed coordinates: latitude, longitude, UTC offset (h).
    pub custom: (f64, f64, f64),
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// Local time (h).
    pub hour: f64,
    pub scene: SceneKind,
    pub photons: u64,
    /// Photopic road luminance for the mesopic value (cd/m²).
    pub road: f64,
    pub result: Option<SpectralResult>,
    /// A page of a host with a title of its own.
    pub page: bool,
    computed: Option<Computed>,
}

impl Default for DaylightSky {
    fn default() -> Self {
        Self {
            at: Where::Preset(
                LOCATIONS
                    .iter()
                    .position(|l| l.name == "Berlin")
                    .unwrap_or(0),
            ),
            picked: None,
            custom: (51.77, 7.44, 1.0),
            year: 2026,
            month: 6,
            day: 21,
            hour: 13.0,
            scene: SceneKind::Road,
            photons: 200_000,
            road: 1.0,
            result: None,
            page: false,
            computed: None,
        }
    }
}

impl DaylightSky {
    /// A page of a host (its own title above).
    pub fn page() -> Self {
        Self {
            page: true,
            ..Self::default()
        }
    }

    /// The state a link asks for (`skyplace=sydney&skydate=2026-01-03&
    /// skytime=0.5&skyscene=plaza`, or `skylat` / `skylon` / `skyutc` with
    /// `skydst` and `skyname` for a picked place).
    pub fn from_link(env: &Env, link: &LinkPairs) -> Self {
        let mut s = Self::default();
        // (this year, where the shell knows the date)
        if let Some(year) = env.today.get(..4).and_then(|y| y.parse::<i32>().ok()) {
            s.year = year;
        }
        let number = |v: &str| v.parse::<f64>().ok().filter(|v| v.is_finite());
        let (mut lat, mut lon, mut utc) = (None, None, None);
        let (mut dst, mut name) = (None, None);
        for (key, value) in link {
            match key.as_str() {
                "skyplace" => {
                    if let Some(i) = LOCATIONS.iter().position(|l| slug(l.name) == *value) {
                        s.at = Where::Preset(i);
                    }
                }
                "skylat" => lat = number(value),
                "skylon" => lon = number(value),
                "skyutc" => utc = number(value),
                "skydst" => dst = Some(value.clone()),
                "skyname" => name = Some(value.clone()),
                "skydate" => s.set_date(value),
                "skytime" => s.hour = number(value).map_or(s.hour, |h| h.clamp(0.0, 23.75)),
                "skyscene" => s.scene = scene_of(value).unwrap_or(s.scene),
                _ => {}
            }
        }
        if let (Some(lat), Some(lon)) = (lat, lon) {
            let (lat, lon) = (lat.clamp(-90.0, 90.0), lon.clamp(-180.0, 180.0));
            let utc = utc.unwrap_or((lon / 15.0).round()).clamp(-12.0, 14.0);
            match name {
                Some(label) => {
                    s.picked = Some(Place {
                        label,
                        lat,
                        lon,
                        utc: utc as f32,
                        dst: dst.unwrap_or_else(|| "none".into()),
                    });
                    s.at = Where::Picked;
                }
                None => {
                    s.custom = (lat, lon, utc);
                    s.at = Where::Custom;
                }
            }
        }
        s
    }

    /// The place the shell's picker gave: it is the one looked at now.
    pub fn set_place(&mut self, place: Place) {
        self.picked = Some(place);
        self.at = Where::Picked;
    }

    /// A date as a date field gives it (`2026-06-21`); anything else is
    /// left aside.
    fn set_date(&mut self, text: &str) {
        let parts: Vec<&str> = text.trim().split('-').collect();
        if let [y, m, d] = parts[..] {
            if let (Ok(y), Ok(m), Ok(d)) = (y.parse::<i32>(), m.parse::<u32>(), d.parse::<u32>()) {
                if (1900..=2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
                    // (the 31st of a month of 30 days is its last day)
                    let last = match m {
                        4 | 6 | 9 | 11 => 30,
                        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
                        2 => 28,
                        _ => 31,
                    };
                    (self.year, self.month, self.day) = (y, m, d.min(last));
                }
            }
        }
    }

    fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// The place looked at.
    pub fn place(&self) -> NamedLocation {
        match (self.at, &self.picked) {
            (Where::Preset(i), _) => LOCATIONS[i.min(LOCATIONS.len() - 1)],
            (Where::Picked, Some(p)) => {
                NamedLocation::with_dst("Globe", p.lat, p.lon, f64::from(p.utc), dst_of(&p.dst))
            }
            _ => {
                let (lat, lon, utc) = self.custom;
                NamedLocation::with_dst(
                    "Custom",
                    lat.clamp(-90.0, 90.0),
                    lon.clamp(-180.0, 180.0),
                    utc.clamp(-12.0, 14.0),
                    // outside the tropics a place is taken to keep summer time
                    if lat.abs() > 23.5 {
                        DstRule::Eu
                    } else {
                        DstRule::None
                    },
                )
            }
        }
    }

    /// The moment looked at.
    pub fn moment(&self) -> LocalDateTime {
        LocalDateTime::new(self.year, self.month, self.day, self.hour)
    }

    /// The noon the moment's night begins at: a morning hour belongs to
    /// the night that began the day before.
    fn night_start(&self) -> LocalDateTime {
        let noon = LocalDateTime::new(self.year, self.month, self.day, 12.0);
        if self.hour < 12.0 {
            noon.prev_day()
        } else {
            noon
        }
    }

    pub fn sun(&self) -> Option<&SolarPosition> {
        self.computed.as_ref().map(|c| &c.sun)
    }

    pub fn moon(&self) -> Option<&MoonPosition> {
        self.computed.as_ref().map(|c| &c.moon)
    }

    /// The night the moment belongs to.
    pub fn night(&self) -> Option<&NightSummary> {
        self.computed.as_ref().and_then(|c| c.night.as_ref())
    }

    /// Show the i-th night of the month strip (the clock stays: a morning
    /// hour shows the night before its date).
    fn pick_night(&mut self, index: usize) {
        let Some((start, _)) = self
            .computed
            .as_ref()
            .and_then(|c| c.bars.get(index))
            .copied()
        else {
            return;
        };
        let date = if self.hour < 12.0 {
            start.next_day()
        } else {
            start
        };
        (self.year, self.month, self.day) = (date.year, date.month, date.day);
    }

    fn place_key(&self) -> u64 {
        let p = self.place();
        key_of(&(
            p.latitude_deg.to_bits(),
            p.longitude_deg.to_bits(),
            p.utc_offset_hours.to_bits(),
            p.dst as u8,
        ))
    }

    fn compute(&mut self) {
        let place = self.place();
        let key = key_of(&(
            self.place_key(),
            (self.year, self.month, self.day),
            self.hour.to_bits(),
        ));
        if self.computed.as_ref().is_some_and(|c| c.key == key) {
            return;
        }
        let moment = self.moment();
        let start = self.night_start();
        let night_key = key_of(&(self.place_key(), (start.year, start.month, start.day)));
        // the nights only change with the place and the date
        let (night, bars) = match self.computed.take() {
            Some(c) if c.night_key == night_key => (c.night, c.bars),
            _ => {
                let mut day = start;
                let bars = (0..NIGHTS)
                    .map(|_| {
                        let n = NightSummary::of(day, &place, TURBIDITY, 30.0);
                        let bar = (
                            day,
                            NightBar {
                                max_lux: n.moon_max_lux,
                                illuminated: n.moon_at_midnight.illuminated_fraction,
                                waxing: n.moon_at_midnight.waxing,
                            },
                        );
                        day = day.next_day();
                        bar
                    })
                    .collect();
                (Some(NightSummary::of(start, &place, TURBIDITY, 10.0)), bars)
            }
        };
        self.computed = Some(Computed {
            key,
            place,
            sun: moment.solar_position(&place),
            moon: moment.moon_position(&place),
            night_key,
            night,
            bars,
        });
    }

    /// A picture as this shell's renderer can draw it.
    fn drawn(svg: String, env: &Env) -> Resource {
        Resource::svg(if env.has(CAP_CSS_VARIABLES) {
            svg
        } else {
            sky_viz::plain(&svg, env.dark)
        })
    }
}

impl Screen for DaylightSky {
    const ROUTE: &'static str = "daylight-sky";

    /// A place the shell's globe gave (`data` named `place`).
    fn data(&mut self, name: &str, data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        if name == "place" {
            if let Ok(place) = serde_json::from_value::<Place>(data.clone()) {
                self.set_place(place);
            }
        }
    }

    fn open(env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(env, link)
    }

    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {
        self.compute();
    }

    fn link(&self) -> LinkPairs {
        let mut link = Vec::new();
        let mut push = |key: &str, value: String| link.push((key.to_string(), value));
        match (self.at, &self.picked) {
            (Where::Preset(i), _) => {
                push("skyplace", slug(LOCATIONS[i.min(LOCATIONS.len() - 1)].name))
            }
            (Where::Picked, Some(p)) => {
                push("skylat", format!("{:.4}", p.lat));
                push("skylon", format!("{:.4}", p.lon));
                push("skyutc", format!("{}", p.utc));
                push("skydst", p.dst.clone());
                push("skyname", p.label.clone());
            }
            _ => {
                push("skylat", format!("{:.4}", self.custom.0));
                push("skylon", format!("{:.4}", self.custom.1));
                push("skyutc", format!("{}", self.custom.2));
            }
        }
        push("skydate", self.date());
        push("skytime", format!("{}", self.hour));
        if self.scene != SceneKind::Road {
            push("skyscene", scene_id(self.scene).to_string());
        }
        link
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let sl = &t.spectrum_lab;
        if self.page {
            ui.heading(format!("🌇 {}", sl.sky_tab_title)).id("heading");
        } else {
            ui.screen().title(&sl.sky_tab_title);
        }
        ui.hint(&sl.sky_tab_intro).id("intro");
        let Some(c) = &self.computed else {
            return;
        };
        let (sun, moon, place) = (&c.sun, &c.moon, &c.place);
        let day = sun.is_daytime();

        // ---- where and when
        ui.row(|ui| {
            let mut places: Vec<Opt> = LOCATIONS
                .iter()
                .map(|l| Opt::new(slug(l.name), l.name))
                .collect();
            if let Some(p) = &self.picked {
                places.push(Opt::new("picked", format!("📍 {}", p.label)));
            }
            places.push(Opt::new("custom", format!("✎ {}", sl.location_custom)));
            let chosen = match self.at {
                Where::Preset(i) => slug(LOCATIONS[i.min(LOCATIONS.len() - 1)].name),
                Where::Picked if self.picked.is_some() => "picked".to_string(),
                _ => "custom".to_string(),
            };
            ui.choice("place", &sl.location, &chosen, places)
                .on_change(|m, key, _| {
                    m.at = match key {
                        "picked" => Where::Picked,
                        "custom" => {
                            // (start from the place looked at)
                            let p = m.place();
                            m.custom = (p.latitude_deg, p.longitude_deg, p.utc_offset_hours);
                            Where::Custom
                        }
                        key => LOCATIONS
                            .iter()
                            .position(|l| slug(l.name) == key)
                            .map_or(m.at, Where::Preset),
                    };
                });
            if env.has(CAP_PLACE_PICKER) {
                ui.button("globe", &sl.globe_pick)
                    .on_press(|_, cx| cx.intent(intent::PICK_PLACE));
            }
            ui.text("date", &sl.date, &self.date())
                .date()
                .on_change(|m, text, _| m.set_date(text));
        })
        .wrap()
        .id("where");
        if self.at == Where::Custom || (self.at == Where::Picked && self.picked.is_none()) {
            ui.grid(140.0, |ui| {
                ui.number("lat", &sl.latitude, self.custom.0)
                    .range(-90.0..=90.0)
                    .step(0.01)
                    .unit("°")
                    .on_change(|m, v, _| m.custom.0 = v);
                ui.number("lon", &sl.longitude, self.custom.1)
                    .range(-180.0..=180.0)
                    .step(0.01)
                    .unit("°")
                    .on_change(|m, v, _| m.custom.1 = v);
                ui.number("utc", "UTC", self.custom.2)
                    .range(-12.0..=14.0)
                    .step(0.5)
                    .unit("h")
                    .on_change(|m, v, _| m.custom.2 = v);
            })
            .id("custom");
        }
        ui.slider("hour", &sl.time_of_day, self.hour, 0.0..=23.75)
            .step(0.25)
            .shown_as(fmt_hour(self.hour))
            .live()
            .on_change(|m, v, _| m.hour = v);

        // ---- the sun and the moon there and then
        let twilight = sun.altitude_deg() > -6.0;
        let (icon, regime, tone) = if day && sun.altitude_deg() > 6.0 {
            ("☀️", &sl.regime_day, Tone::Warning)
        } else if twilight {
            (
                if day { "☀️" } else { "🌆" },
                &sl.regime_twilight,
                Tone::Accent,
            )
        } else {
            ("🌙", &sl.regime_night, Tone::Muted)
        };
        ui.grid(170.0, |ui| {
            ui.value("regime", "", format!("{icon} {regime}"))
                .detail(format!(
                    "{:.4}°, {:.4}° · UTC{:+.1}",
                    place.latitude_deg, place.longitude_deg, place.utc_offset_hours
                ))
                .card()
                .tone(tone);
            ui.value(
                "sun_altitude",
                &sl.sun_altitude,
                format!("{:.1}°", sun.altitude_deg()),
            )
            .card();
            ui.value(
                "sun_azimuth",
                &sl.sun_azimuth,
                format!("{:.0}°", sun.azimuth_deg()),
            )
            .card();
            // the moon: its phase, and its light on the ground
            let phase = moon.phase_name();
            let up = if moon.is_up() {
                format!("{:.0}°", moon.altitude_deg())
            } else {
                sl.moon_below.clone()
            };
            let light = moon.is_up().then(|| {
                if day {
                    sl.moonlight_day.clone()
                } else {
                    let e = Moonlight::of(moon, TURBIDITY).global_horizontal_lux;
                    fill(&sl.moonlight_now, &[("{lx}", lux(e))])
                }
            });
            ui.value(
                "moon",
                format!("{} {}", phase.emoji(), moon_phase_label(sl, phase)),
                format!("{:.0} % · {up}", moon.illuminated_fraction * 100.0),
            )
            .detail(light.unwrap_or_default())
            .card();
        })
        .id("now");

        // ---- the sky in four pictures
        let key = c.key;
        let look = key_of(&(key, env.dark, env.has(CAP_CSS_VARIABLES)));
        ui.grid(360.0, |ui| {
            ui.column(|ui| {
                ui.hint(&sl.viz_sky_dome).id("dome_title");
                ui.svg("dome", (400.0, 200.0), look, |m, env| {
                    Self::drawn(
                        sky_viz::sky_dome_svg(&m.moment(), &m.place(), TURBIDITY, 400.0, 200.0),
                        env,
                    )
                })
                .alt(&sl.viz_sky_dome);
            });
            ui.column(|ui| {
                ui.row(|ui| {
                    ui.hint(&sl.viz_scene).id("scene_title");
                    let scenes = [SceneKind::Road, SceneKind::Room, SceneKind::Plaza]
                        .into_iter()
                        .map(|s| {
                            Opt::new(
                                scene_id(s),
                                match s {
                                    SceneKind::Road => &sl.scene_road,
                                    SceneKind::Room => &sl.scene_room,
                                    SceneKind::Plaza => &sl.scene_plaza,
                                },
                            )
                        })
                        .collect();
                    ui.choice("scene", "", scene_id(self.scene), scenes)
                        .segmented()
                        .on_change(|m, key, _| m.scene = scene_of(key).unwrap_or(m.scene));
                })
                .wrap();
                ui.svg(
                    "scene_picture",
                    (400.0, 200.0),
                    key_of(&(look, scene_id(self.scene))),
                    |m, env| {
                        Self::drawn(
                            sky_viz::scene_render_svg(
                                &m.moment(),
                                &m.place(),
                                m.scene,
                                TURBIDITY,
                                400.0,
                                200.0,
                            ),
                            env,
                        )
                    },
                )
                .alt(&sl.viz_scene)
                .fact("scene", scene_id(self.scene));
            });
            ui.column(|ui| {
                ui.hint(&sl.viz_sun_path).id("path_title");
                ui.svg("path", (400.0, 170.0), look, |m, env| {
                    Self::drawn(
                        sky_viz::sun_path_svg(&m.moment(), &m.place(), 400.0, 170.0),
                        env,
                    )
                })
                .alt(&sl.viz_sun_path);
            });
            ui.column(|ui| {
                ui.hint(&sl.viz_timeline).id("timeline_title");
                ui.svg("timeline", (600.0, 48.0), look, |m, env| {
                    Self::drawn(
                        sky_viz::day_timeline_svg(&m.moment(), &m.place(), TURBIDITY, 600.0, 48.0),
                        env,
                    )
                })
                .alt(&sl.viz_timeline);
            });
        })
        .id("pictures");

        // ---- the moonlight of this night, and of the next thirty
        ui.section("moonlight", &sl.moon_card_title, |ui| {
            let Some(night) = &c.night else {
                return;
            };
            let m = night.moon_at_midnight;
            let ratio = (eulumdat_daylight::lunar::MEAN_DISTANCE_KM / m.distance_km).powi(2);
            let distance = if ratio >= 1.0 {
                fill(
                    &sl.moon_dist_close,
                    &[("{pct}", format!("{:.0}", (ratio - 1.0) * 100.0))],
                )
            } else {
                fill(
                    &sl.moon_dist_far,
                    &[("{pct}", format!("{:.0}", (1.0 - ratio) * 100.0))],
                )
            };
            let phase = m.phase_name();
            ui.label(fill(
                &sl.moon_summary,
                &[
                    (
                        "{phase}",
                        format!("{} {}", phase.emoji(), moon_phase_label(sl, phase)),
                    ),
                    ("{pct}", format!("{:.0}", m.illuminated_fraction * 100.0)),
                    ("{km}", thousands(m.distance_km)),
                    ("{dist}", distance),
                ],
            ))
            .id("summary");
            let clock = |h: Option<f64>| h.map_or("–".to_string(), sky_viz::clock_after_noon);
            let lit = night.moon_max_lux > 1e-4;
            if lit {
                ui.label(fill(
                    &sl.moon_times,
                    &[
                        ("{rise}", clock(night.moonrise)),
                        ("{set}", clock(night.moonset)),
                        ("{max}", lux(night.moon_max_lux)),
                        ("{at}", clock(night.moon_max_at)),
                    ],
                ))
                .id("times");
            }
            ui.label(if lit {
                fill(
                    &sl.moon_hours,
                    &[
                        ("{h2}", format!("{:.1}", night.moon_hours_above(0.2))),
                        ("{h1}", format!("{:.1}", night.moon_hours_above(0.1))),
                    ],
                )
            } else {
                sl.moon_dark.clone()
            })
            .id("hours")
            .tone(Tone::Accent)
            .fact("max", format!("{:.3}", night.moon_max_lux));
            // all the night's natural light, the moon's share, now
            ui.svg(
                "night",
                (900.0, 230.0),
                key_of(&(look, &env.lang)),
                |m, env| {
                    let Some(night) = m.night() else {
                        return Resource::svg(String::new());
                    };
                    let sl = &env.locale.spectrum_lab;
                    let labels = NightChartLabels {
                        total: sl.moon_legend_total.clone(),
                        moon: sl.moon_legend_moon.clone(),
                    };
                    let now = (m.hour - 12.0).rem_euclid(24.0);
                    Self::drawn(
                        sky_viz::night_light_svg(night, Some(now), &labels, 900.0, 230.0),
                        env,
                    )
                },
            )
            .alt(&sl.moon_card_title);
            ui.hint(&sl.moon_ref_note).id("note");
            ui.hint(&sl.moon_month_title).id("month_title");
            ui.svg(
                "month",
                (900.0, 92.0),
                key_of(&(c.night_key, env.dark, env.has(CAP_CSS_VARIABLES))),
                |m, env| {
                    let Some(c) = &m.computed else {
                        return Resource::svg(String::new());
                    };
                    let nights: Vec<NightBar> = c.bars.iter().map(|(_, bar)| *bar).collect();
                    let dates: Vec<String> = c
                        .bars
                        .iter()
                        .enumerate()
                        .map(|(i, (d, _))| {
                            if i == 0 || d.day == 1 || d.day % 5 == 0 {
                                format!("{}.{}", d.day, d.month)
                            } else {
                                String::new()
                            }
                        })
                        .collect();
                    Self::drawn(
                        sky_viz::moon_month_svg(&nights, 0, &dates, 900.0, 92.0),
                        env,
                    )
                },
            )
            .claims(Claims::Tap)
            .cursor("pointer")
            .alt(&sl.moon_month_title)
            .help(&sl.moon_month_hint)
            .on_pointer(|m, pointer, _| {
                if pointer.phase == PointerPhase::Tap {
                    if let Some(night) = sky_viz::month_night_at(pointer.x, NIGHTS, 900.0) {
                        m.pick_night(night);
                    }
                }
            });
            ui.hint(&sl.moon_month_hint).id("month_hint");
        });

        // ---- the sky traced onto open ground
        let tracing = ui.job("trace").is_some();
        ui.row(|ui| {
            let counts = PHOTONS
                .iter()
                .map(|(n, label)| Opt::new(n.to_string(), *label))
                .collect();
            ui.choice("photons", &sl.photons, &self.photons.to_string(), counts)
                .chips()
                .on_change(|m, key, _| {
                    if let Some((n, _)) = PHOTONS.iter().find(|(n, _)| n.to_string() == key) {
                        m.photons = *n;
                    }
                });
            ui.slider("road", &sl.road_luminance, self.road, 0.1..=3.0)
                .step(0.1)
                .on_change(|m, v, _| m.road = v);
            ui.button("trace", if tracing { &sl.tracing } else { &sl.trace })
                .primary()
                .enabled(!tracing)
                .on_press(|m, cx| {
                    let (Some(sun), Some(moon)) = (m.sun().copied(), m.moon().copied()) else {
                        return;
                    };
                    let (photons, road) = (m.photons, m.road);
                    cx.spawn(
                        "trace",
                        move |job| {
                            job.progress(0.1, "trace");
                            run_sky_trace(&sun, &moon, photons, road)
                        },
                        |m, result, _| m.result = Some(result),
                    );
                });
        })
        .wrap()
        .id("tracer");
        if tracing {
            ui.progress("tracing", &sl.tracing);
        }
        match &self.result {
            None => {
                ui.notice("empty", &sl.sky_empty_hint).tone(Tone::Muted);
            }
            Some(r) => {
                let regime = match r.regime {
                    "day" => &sl.regime_day,
                    "twilight" => &sl.regime_twilight,
                    "moonlit" => &sl.regime_moonlit,
                    _ => &sl.regime_night,
                };
                ui.grid(180.0, |ui| {
                    ui.value(
                        "sky_lux",
                        &sl.sky_illuminance,
                        format!("{} lx", format_lux(r.sky_lux)),
                    )
                    .detail(format!(
                        "{regime} · {}: {:.1}°",
                        sl.sun_altitude, r.sun_altitude
                    ))
                    .card()
                    .tone(Tone::Warning);
                    ui.value("cct", &sl.cct, format!("{:.0} K", r.cct_k))
                        .detail(format!("Duv {:+.4}", r.duv))
                        .card();
                    ui.value("sp", &sl.sp_ratio, format!("{:.2}", r.sp_ratio))
                        .detail(sp_hint(sl, r.sp_ratio))
                        .card();
                    ui.value(
                        "melanopic",
                        &sl.melanopic_der,
                        format!("{:.2}", r.melanopic_der),
                    )
                    .detail(mel_hint(sl, r.melanopic_der))
                    .card();
                    ui.value(
                        "mesopic",
                        &sl.mesopic_road,
                        format!("{:.2} cd/m²", r.mesopic_road),
                    )
                    .detail(mesopic_hint(sl, r.mesopic_road, self.road))
                    .card();
                })
                .id("result")
                .fact("lux", format!("{:.4}", r.sky_lux))
                .fact("regime", r.regime);
                ui.hint(fill(
                    &sl.stats,
                    &[
                        ("{photons}", format_photons(r.photons)),
                        ("{pct}", format!("{:.0}", r.detected_pct)),
                    ],
                ))
                .id("stats");
            }
        }
    }
}

#[cfg(test)]
mod tests;
