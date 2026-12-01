//! A timeline for videos of the Light scene: keyframes over time for the
//! camera, the time of day, the lamp level and the exposure.
//!
//! ```json
//! {
//!   "fps": 30,
//!   "seconds": 12,
//!   "site": { "date": "2026-06-21", "lat": 52.52, "lon": 13.40, "utc": 1, "dst": "eu", "north": 0 },
//!   "keys": [
//!     { "t": 0,  "hour": 20.5, "lamps": 1, "camera": { "target": [0, 1, 0], "yaw": 35, "pitch": 22, "distance": 30 } },
//!     { "t": 8,  "hour": 22.5, "camera": { "eye": [10, 4, 14], "target": [0, 1, 0] }, "ease": "smooth" },
//!     { "t": 0,  "key_lux": "auto" },
//!     { "t": 9,  "lamps": 1, "key_lux": "auto" },
//!     { "t": 9.03, "key_lux": 30 },
//!     { "t": 9.1, "lamps": 0 },
//!     { "t": 9.5, "key_lux": 30 },
//!     { "t": 12, "key_lux": 0.3 }
//!   ]
//! }
//! ```
//!
//! Every property is its own track: a key names only what it sets, and a
//! property is interpolated between the keys that name it (held before
//! the first and after the last of them). A property no key names is left
//! as the scene has it; without `key_lux` the exposure stays automatic.
//! `ease` (`"linear"`, the default, or `"smooth"`) shapes the stretch that
//! ends at that key. Angles are degrees, lengths metres, `hour` is local
//! clock time counted from the site's date (24.5 = half past midnight of
//! the next day), `lamps` is the output of the luminaires (0 = off, 1 =
//! full), `key_lux` the held exposure key (interpolated in stops; the word
//! `"auto"` stands for the key the scene chooses by itself at the moment
//! shown, so a clip can run automatic and then be held: above, automatic
//! for 9 s, held at the lit street's 30 lx while the lamps go out, then
//! opened to 0.3 lx), `ev` a
//! shift in stops, `walk` the position along an escape route (0–1, of
//! route `walk_route`) of a planned scene, `fov` the vertical field of
//! view.

use crate::camera::eye_of;
use crate::moon::{parse_date, MoonTime};
use crate::scene::CameraView;
use eulumdat_daylight::LocalDateTime;
use glam::Vec3;
use serde::Deserialize;

/// Where and on which day the timeline plays (for `hour`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct Site {
    /// "YYYY-MM-DD".
    pub date: String,
    pub lat: f64,
    pub lon: f64,
    /// Standard UTC offset (h) and the daylight-saving rule
    /// ("eu" | "us" | "south" | "none").
    pub utc: f32,
    pub dst: String,
    /// North in the scene (degrees from −Z towards +X).
    pub north: f32,
}

impl Default for Site {
    fn default() -> Self {
        Self {
            date: "2026-06-21".into(),
            lat: 52.52,
            lon: 13.40,
            utc: 1.0,
            dst: "eu".into(),
            north: 0.0,
        }
    }
}

/// The shape of the stretch that ends at a key.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    #[default]
    Linear,
    /// Slow start and end (smoothstep).
    Smooth,
}

impl Ease {
    fn apply(self, u: f32) -> f32 {
        match self {
            Ease::Linear => u,
            Ease::Smooth => u * u * (3.0 - 2.0 * u),
        }
    }
}

/// A camera key: the orbit form of the viewer, or an eye and what it looks at.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum CameraKey {
    Orbit {
        target: [f32; 3],
        /// Degrees, 0 puts the eye on +Z looking towards −Z.
        yaw: f32,
        /// Degrees above the horizon.
        pitch: f32,
        distance: f32,
    },
    LookAt {
        eye: [f32; 3],
        target: [f32; 3],
    },
}

impl CameraKey {
    pub fn view(&self) -> CameraView {
        match *self {
            CameraKey::Orbit {
                target,
                yaw,
                pitch,
                distance,
            } => CameraView {
                target: Vec3::from(target),
                yaw: yaw.to_radians(),
                pitch: pitch.to_radians(),
                distance,
            },
            CameraKey::LookAt { eye, target } => {
                let (eye, target) = (Vec3::from(eye), Vec3::from(target));
                let d = eye - target;
                let distance = d.length().max(1e-3);
                CameraView {
                    target,
                    yaw: d.x.atan2(d.z),
                    pitch: (d.y / distance).clamp(-1.0, 1.0).asin(),
                    distance,
                }
            }
        }
    }
}

/// An exposure key: a number of lux, or `"auto"`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyLux {
    /// The key the scene chooses by itself at that moment.
    Auto,
    Lux(f32),
}

impl<'de> Deserialize<'de> for KeyLux {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Lux(f32),
            Word(String),
        }
        match Raw::deserialize(d)? {
            Raw::Lux(v) => Ok(KeyLux::Lux(v)),
            Raw::Word(w) if w == "auto" => Ok(KeyLux::Auto),
            Raw::Word(w) => Err(serde::de::Error::custom(format!(
                "key_lux is a number of lux or \"auto\", not {w:?}"
            ))),
        }
    }
}

/// The exposure key between two keys of the timeline: from one (`None` =
/// automatic) to the next, `u` of the way in stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyBlend {
    pub from: Option<f32>,
    pub to: Option<f32>,
    pub u: f32,
}

impl KeyBlend {
    /// The key to hold, given the key the scene would choose by itself at
    /// this moment; `None` when the exposure is automatic here.
    pub fn resolve(&self, auto: f32) -> Option<f32> {
        if self.from.is_none() && self.to.is_none() {
            return None;
        }
        let (from, to) = (self.from.unwrap_or(auto), self.to.unwrap_or(auto));
        if self.u <= 0.0 || from == to {
            return Some(from); // the key's own value, not a blend rounded
        }
        if self.u >= 1.0 {
            return Some(to);
        }
        let (a, b) = (from.max(1e-6).ln(), to.max(1e-6).ln());
        Some((a + (b - a) * self.u).exp())
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Key {
    /// Seconds from the start.
    pub t: f32,
    pub ease: Ease,
    pub camera: Option<CameraKey>,
    pub fov: Option<f32>,
    pub hour: Option<f32>,
    pub lamps: Option<f32>,
    pub key_lux: Option<KeyLux>,
    pub ev: Option<f32>,
    pub walk: Option<f32>,
    pub walk_route: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Timeline {
    pub fps: f32,
    /// Length; default: the time of the last key.
    pub seconds: Option<f32>,
    pub site: Site,
    pub keys: Vec<Key>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            fps: 30.0,
            seconds: None,
            site: Site::default(),
            keys: Vec::new(),
        }
    }
}

/// What the timeline sets at one moment (`None`: left to the scene).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    pub t: f32,
    pub camera: Option<CameraView>,
    /// Vertical field of view (degrees).
    pub fov: Option<f32>,
    pub hour: Option<f32>,
    pub lamps: Option<f32>,
    pub key_lux: Option<KeyBlend>,
    pub ev: Option<f32>,
    /// Route and position (0–1) along it.
    pub walk: Option<(u32, f32)>,
}

impl Timeline {
    /// Parse and check a timeline (keys are sorted by time).
    pub fn parse(json: &str) -> Result<Self, String> {
        let mut tl: Timeline = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if !(tl.fps > 0.0 && tl.fps <= 240.0) {
            return Err(format!("fps {} is out of range", tl.fps));
        }
        if tl.keys.is_empty() {
            return Err("the timeline has no keys".into());
        }
        if let Some(k) = tl.keys.iter().find(|k| !(k.t >= 0.0 && k.t.is_finite())) {
            return Err(format!("key time {} is not a time", k.t));
        }
        if let Some(k) = tl
            .keys
            .iter()
            .find(|k| matches!(k.key_lux, Some(KeyLux::Lux(v)) if v <= 0.0 || v.is_nan()))
        {
            return Err(format!("key_lux at t = {} must be above 0", k.t));
        }
        if tl.keys.iter().any(|k| k.hour.is_some()) && parse_date(&tl.site.date).is_none() {
            return Err(format!("site date {:?} is not YYYY-MM-DD", tl.site.date));
        }
        tl.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
        Ok(tl)
    }

    /// Length in seconds.
    pub fn duration(&self) -> f32 {
        self.seconds
            .unwrap_or_else(|| self.keys.last().map_or(0.0, |k| k.t))
            .max(0.0)
    }

    /// Number of frames (both ends included, at least one).
    pub fn frames(&self) -> u32 {
        (self.duration() * self.fps).round() as u32 + 1
    }

    /// One scalar track at `t`; `mix` blends two key values.
    fn track<T: Copy>(
        &self,
        t: f32,
        get: impl Fn(&Key) -> Option<T>,
        mix: impl Fn(T, T, f32) -> T,
    ) -> Option<T> {
        let mut before: Option<(f32, T)> = None;
        for k in &self.keys {
            let Some(v) = get(k) else { continue };
            if k.t <= t {
                before = Some((k.t, v));
                continue;
            }
            return Some(match before {
                None => v,
                Some((t0, v0)) => {
                    let u = ((t - t0) / (k.t - t0).max(1e-9)).clamp(0.0, 1.0);
                    if u <= 0.0 {
                        v0 // exactly the key's value, not a blend rounded
                    } else {
                        mix(v0, v, k.ease.apply(u))
                    }
                }
            });
        }
        before.map(|(_, v)| v)
    }

    /// The exposure-key track at `t`: the two keys around it and how far
    /// between them (eased), for [`KeyBlend::resolve`].
    fn key_blend(&self, t: f32) -> Option<KeyBlend> {
        let lux = |k: KeyLux| match k {
            KeyLux::Auto => None,
            KeyLux::Lux(v) => Some(v),
        };
        let mut before: Option<(f32, KeyLux)> = None;
        for k in &self.keys {
            let Some(v) = k.key_lux else { continue };
            if k.t <= t {
                before = Some((k.t, v));
                continue;
            }
            return Some(match before {
                None => KeyBlend {
                    from: lux(v),
                    to: lux(v),
                    u: 0.0,
                },
                Some((t0, v0)) => KeyBlend {
                    from: lux(v0),
                    to: lux(v),
                    u: k.ease
                        .apply(((t - t0) / (k.t - t0).max(1e-9)).clamp(0.0, 1.0)),
                },
            });
        }
        before.map(|(_, v)| KeyBlend {
            from: lux(v),
            to: lux(v),
            u: 0.0,
        })
    }

    /// Everything the timeline sets at `t` seconds.
    pub fn state(&self, t: f32) -> FrameState {
        let lerp = |a: f32, b: f32, u: f32| a + (b - a) * u;
        FrameState {
            t,
            camera: self.track(t, |k| k.camera.map(|c| c.view()), mix_views),
            fov: self.track(t, |k| k.fov, lerp),
            hour: self.track(t, |k| k.hour, lerp),
            lamps: self
                .track(t, |k| k.lamps, lerp)
                .map(|v: f32| v.clamp(0.0, 1.0)),
            key_lux: self.key_blend(t),
            ev: self.track(t, |k| k.ev, lerp),
            walk: self.track(t, |k| k.walk, lerp).map(|w: f32| {
                let route = self
                    .keys
                    .iter()
                    .filter(|k| k.t <= t)
                    .filter_map(|k| k.walk_route)
                    .next_back()
                    .or_else(|| self.keys.iter().find_map(|k| k.walk_route))
                    .unwrap_or(0);
                (route, w.clamp(0.0, 1.0))
            }),
        }
    }

    /// The state of frame `index` (frame 0 = the start).
    pub fn frame_state(&self, index: u32) -> FrameState {
        self.state(index as f32 / self.fps)
    }

    /// The site's clock at `hour` hours after its date's midnight: date and
    /// hour of that day (hours beyond 24 run into the following days).
    pub fn clock(&self, hour: f32) -> Option<(String, f32)> {
        let (y, m, d) = parse_date(&self.site.date)?;
        let days = (hour / 24.0).floor();
        let mut day = LocalDateTime::new(y, m, d, 12.0);
        for _ in 0..days.max(0.0) as u32 {
            day = day.next_day();
        }
        for _ in 0..(-days).max(0.0) as u32 {
            day = day.prev_day();
        }
        Some((
            format!("{:04}-{:02}-{:02}", day.year, day.month, day.day),
            hour - days * 24.0,
        ))
    }

    /// The natural-light input for `hour` (see [`Self::clock`]).
    pub fn sky_time(&self, hour: f32) -> Option<MoonTime> {
        let (date, hour) = self.clock(hour)?;
        Some(MoonTime {
            date,
            hour,
            latitude: self.site.lat,
            longitude: self.site.lon,
            utc_offset: self.site.utc,
            dst: self.site.dst.clone(),
            north_deg: self.site.north,
        })
    }
}

/// Blend two views along the shorter way round: the eye and the target
/// each move on a straight line, so a push-in stays a push-in.
fn mix_views(a: CameraView, b: CameraView, u: f32) -> CameraView {
    let target = a.target.lerp(b.target, u);
    let eye = eye_of(&a).lerp(eye_of(&b), u);
    let d = eye - target;
    let distance = d.length().max(1e-3);
    CameraView {
        target,
        yaw: d.x.atan2(d.z),
        pitch: (d.y / distance).clamp(-1.0, 1.0).asin(),
        distance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = r#"{
        "fps": 25,
        "site": { "date": "2026-12-31" },
        "keys": [
            { "t": 4, "key_lux": 0.3, "hour": 25.0 },
            { "t": 0, "hour": 23.0, "lamps": 1, "key_lux": 30,
              "camera": { "target": [0, 1, 0], "yaw": 0, "pitch": 0, "distance": 10 } },
            { "t": 2, "lamps": 0, "ease": "smooth",
              "camera": { "eye": [0, 1, 5], "target": [0, 1, 0] } }
        ]
    }"#;

    #[test]
    fn tracks_are_independent_and_held_at_the_ends() {
        let tl = Timeline::parse(DEMO).unwrap();
        assert_eq!(tl.duration(), 4.0);
        assert_eq!(tl.frames(), 101);

        let s = tl.state(0.0);
        assert_eq!(s.lamps, Some(1.0));
        assert_eq!(s.key_lux.unwrap().resolve(99.0), Some(30.0));
        assert_eq!(s.ev, None, "no key names it: left to the scene");
        assert_eq!(s.walk, None);

        // lamps: smooth to 0 at t = 2, then held
        let mid = tl.state(1.0).lamps.unwrap();
        assert!((mid - 0.5).abs() < 1e-6);
        assert!(tl.state(0.5).lamps.unwrap() > 0.75, "smooth starts slowly");
        assert_eq!(tl.state(3.0).lamps, Some(0.0));

        // key_lux runs over the whole 4 s in stops: half way = sqrt(30 × 0.3)
        let k = tl.state(2.0).key_lux.unwrap().resolve(99.0).unwrap();
        assert!((k - 3.0).abs() < 1e-4, "{k}");

        // camera: a push-in along +Z from 10 m to 5 m
        let c = tl.state(1.0).camera.unwrap();
        assert!((c.distance - 7.5).abs() < 1e-4, "{}", c.distance);
        assert!(c.yaw.abs() < 1e-5 && c.pitch.abs() < 1e-5);
        assert_eq!(tl.state(9.0).camera.unwrap().distance, 5.0);
    }

    #[test]
    fn auto_keys_take_the_scenes_own_key() {
        let tl = Timeline::parse(
            r#"{"keys": [{"t": 0, "key_lux": "auto"}, {"t": 2, "key_lux": "auto"},
                         {"t": 4, "key_lux": 0.3}]}"#,
        )
        .unwrap();
        // between two auto keys the exposure is simply automatic
        assert_eq!(tl.state(1.0).key_lux.unwrap().resolve(30.0), None);
        // then from the automatic key of the moment down to 0.3 lx, in stops
        let k = tl.state(3.0).key_lux.unwrap().resolve(30.0).unwrap();
        assert!((k - 3.0).abs() < 1e-4, "{k}");
        assert_eq!(tl.state(9.0).key_lux.unwrap().resolve(30.0), Some(0.3));
        assert!(
            Timeline::parse(r#"{"keys": [{"t": 0, "key_lux": "dark"}]}"#)
                .unwrap_err()
                .contains("auto")
        );
    }

    #[test]
    fn the_clock_runs_over_midnight_and_the_year() {
        let tl = Timeline::parse(DEMO).unwrap();
        assert_eq!(tl.clock(23.0), Some(("2026-12-31".into(), 23.0)));
        let (date, hour) = tl.clock(tl.state(4.0).hour.unwrap()).unwrap();
        assert_eq!(date, "2027-01-01");
        assert!((hour - 1.0).abs() < 1e-5);
        assert_eq!(tl.sky_time(24.5).unwrap().date, "2027-01-01");
    }

    #[test]
    fn mistakes_are_named() {
        assert!(Timeline::parse(r#"{"keys": []}"#)
            .unwrap_err()
            .contains("no keys"));
        assert!(Timeline::parse(r#"{"keys": [{"t": 0, "key_lux": 0}]}"#)
            .unwrap_err()
            .contains("key_lux"));
        assert!(Timeline::parse(r#"{"keys": [{"t": 0, "lamp": 1}]}"#)
            .unwrap_err()
            .contains("lamp"));
        assert!(
            Timeline::parse(r#"{"site": {"date": "June"}, "keys": [{"t": 0, "hour": 21}]}"#)
                .unwrap_err()
                .contains("date")
        );
    }

    #[test]
    fn a_look_at_key_is_the_same_view_as_its_orbit_form() {
        let v = CameraKey::LookAt {
            eye: [3.0, 4.0, 5.0],
            target: [1.0, 1.0, 1.0],
        }
        .view();
        let eye = eye_of(&v);
        assert!((eye - Vec3::new(3.0, 4.0, 5.0)).length() < 1e-4);
    }
}
