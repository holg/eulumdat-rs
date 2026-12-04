//! The 3D scene of eulumdat-bevy's viewer (Bevy, physically based lights
//! from the luminaire's intensities: a room, a road, a parking lot, an
//! outdoor area): its settings, as the panel beside the viewer. The viewer
//! itself is the shell's (capability [`CAP_SCENE3D`]: the web's lazily
//! loaded bundle in the 3D Scene tab, a view of its own in the native
//! apps); it reads [`Scene3dSettings`] as JSON (the web writes it into
//! `localStorage["eulumdat_viewer_settings"]`, a native host into the
//! viewer's world) and shows the app's luminaire.

use serde::{Deserialize, Serialize};

use crate::ui::{fill, Cx, Env, LinkPairs, Opt, Screen, Ui};

/// A shell that runs the 3D scene viewer.
pub const CAP_SCENE3D: &str = "scene3d";

/// The viewer's settings: the JSON the viewer reads (field for field what
/// eulumdat-bevy's `viewer::ViewerSettings` takes from it).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene3dSettings {
    /// 0 room, 1 road, 2 parking lot, 3 outdoor area.
    pub scene_type: u8,
    pub room_width: f32,
    pub room_length: f32,
    pub room_height: f32,
    pub mounting_height: f32,
    pub pendulum_length: f32,
    pub show_luminaire: bool,
    pub show_photometric_solid: bool,
    pub show_shadows: bool,
    /// Degrees (0 = straight down; road scenes).
    pub luminaire_tilt: f32,
    pub lane_width: f32,
    pub num_lanes: u8,
    pub sidewalk_width: f32,
    /// 0 = 3.5 × the mounting height.
    pub pole_spacing: f32,
    pub show_light_cones: bool,
    pub show_cavities: bool,
}

impl Default for Scene3dSettings {
    fn default() -> Self {
        Self {
            scene_type: 0,
            room_width: 4.0,
            room_length: 5.0,
            room_height: 2.8,
            mounting_height: 8.0,
            pendulum_length: 0.3,
            show_luminaire: true,
            show_photometric_solid: false,
            show_shadows: false,
            // road defaults after EN 13201
            luminaire_tilt: 15.0,
            lane_width: 3.5,
            num_lanes: 2,
            sidewalk_width: 2.0,
            pole_spacing: 0.0,
            show_light_cones: true,
            show_cavities: false,
        }
    }
}

impl Scene3dSettings {
    /// As the viewer reads it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The sizes held to what the scene offers (a room's 5 m is no road).
    pub fn fit_scene(&mut self) {
        let (width, length) = match self.scene_type {
            0 => ((1.0, 20.0), (1.0, 30.0)),
            1 => ((1.0, 50.0), (30.0, 200.0)),
            _ => ((5.0, 50.0), (10.0, 100.0)),
        };
        self.room_width = self.room_width.clamp(width.0, width.1);
        self.room_length = self.room_length.clamp(length.0, length.1);
        let mounting = if self.scene_type == 1 {
            (4.0, 15.0)
        } else {
            (3.0, 15.0)
        };
        if self.scene_type != 0 {
            self.mounting_height = self.mounting_height.clamp(mounting.0, mounting.1);
        }
    }

    /// The road's width, its pole count and spacing (road scene).
    pub fn road(&self) -> (f32, i32, f32) {
        let width = f32::from(self.num_lanes) * self.lane_width + 2.0 * self.sidewalk_width;
        let spacing = if self.pole_spacing > 0.0 {
            self.pole_spacing
        } else {
            self.mounting_height * 3.5
        };
        let poles = ((self.room_length / spacing).floor() as i32).max(1);
        (width, poles, spacing)
    }
}

/// The panel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene3dPanel {
    pub settings: Scene3dSettings,
}

/// The scene's key in a link.
const SCENES: [&str; 4] = ["room", "road", "parking", "outdoor"];

impl Screen for Scene3dPanel {
    const ROUTE: &'static str = "scene3d-panel";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let mut settings = Scene3dSettings::default();
        if let Some(at) = link
            .iter()
            .find(|(k, _)| k == "scene3d")
            .and_then(|(_, v)| SCENES.iter().position(|s| s == v))
        {
            settings.scene_type = at as u8;
        }
        Self { settings }
    }

    fn link(&self) -> LinkPairs {
        match self.settings.scene_type {
            0 => Vec::new(),
            n => vec![(
                "scene3d".into(),
                SCENES.get(usize::from(n)).unwrap_or(&"room").to_string(),
            )],
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.bevy_scene;
        let s = &self.settings;
        let scenes = vec![
            Opt::new("0", &t.scene_room),
            Opt::new("1", &t.scene_road),
            Opt::new("2", &t.scene_parking),
            Opt::new("3", &t.scene_outdoor),
        ];
        ui.choice("scene", &t.scene_type, &s.scene_type.to_string(), scenes)
            .segmented()
            .hook("scene3d-scene")
            .on_change(|m, key, _| {
                if let Ok(n) = key.parse() {
                    m.settings.scene_type = n;
                    m.settings.fit_scene();
                }
            });
        match s.scene_type {
            0 => {
                ui.slider("width", &t.room_width, f64::from(s.room_width), 1.0..=20.0)
                    .step(0.5)
                    .unit("m")
                    .on_change(|m, v, _| m.settings.room_width = v as f32);
                ui.slider(
                    "length",
                    &t.room_length,
                    f64::from(s.room_length),
                    1.0..=30.0,
                )
                .step(0.5)
                .unit("m")
                .on_change(|m, v, _| m.settings.room_length = v as f32);
                ui.slider(
                    "height",
                    &t.room_height,
                    f64::from(s.room_height),
                    2.0..=10.0,
                )
                .step(0.1)
                .unit("m")
                .on_change(|m, v, _| m.settings.room_height = v as f32);
                ui.slider(
                    "pendulum",
                    &t.pendulum_length,
                    f64::from(s.pendulum_length),
                    0.0..=3.0,
                )
                .step(0.1)
                .unit("m")
                .on_change(|m, v, _| m.settings.pendulum_length = v as f32);
            }
            1 => {
                ui.section("road", &t.road_layout, |ui| {
                    ui.stepper("lanes", &t.lanes, f64::from(s.num_lanes), 1.0..=6.0)
                        .on_change(|m, v, _| m.settings.num_lanes = v as u8);
                    ui.slider(
                        "lane_width",
                        &t.lane_width,
                        f64::from(s.lane_width),
                        2.5..=4.5,
                    )
                    .step(0.25)
                    .unit("m")
                    .on_change(|m, v, _| m.settings.lane_width = v as f32);
                    ui.slider(
                        "sidewalk",
                        &t.sidewalk_width,
                        f64::from(s.sidewalk_width),
                        1.0..=4.0,
                    )
                    .step(0.5)
                    .unit("m")
                    .on_change(|m, v, _| m.settings.sidewalk_width = v as f32);
                    ui.slider(
                        "length",
                        &t.road_length,
                        f64::from(s.room_length),
                        30.0..=200.0,
                    )
                    .step(10.0)
                    .unit("m")
                    .on_change(|m, v, _| m.settings.room_length = v as f32);
                });
                ui.section("luminaire", &t.luminaire_settings, |ui| {
                    ui.slider(
                        "mounting",
                        &t.mounting_height,
                        f64::from(s.mounting_height),
                        4.0..=15.0,
                    )
                    .step(0.5)
                    .unit("m")
                    .on_change(|m, v, _| m.settings.mounting_height = v as f32);
                    ui.slider(
                        "tilt",
                        &t.tilt_angle,
                        f64::from(s.luminaire_tilt),
                        0.0..=45.0,
                    )
                    .step(5.0)
                    .unit("°")
                    .on_change(|m, v, _| m.settings.luminaire_tilt = v as f32);
                    ui.slider(
                        "spacing",
                        &t.pole_spacing,
                        f64::from(s.pole_spacing),
                        0.0..=60.0,
                    )
                    .step(5.0)
                    .unit("m")
                    .on_change(|m, v, _| m.settings.pole_spacing = v as f32);
                });
                let (width, poles, spacing) = s.road();
                ui.hint(fill(
                    &t.road_summary,
                    &[
                        ("{width}", format!("{width:.1}")),
                        ("{poles}", poles.to_string()),
                        ("{spacing}", format!("{spacing:.1}")),
                    ],
                ))
                .id("road_summary")
                .fact("poles", poles);
            }
            _ => {
                ui.slider("width", &t.room_width, f64::from(s.room_width), 5.0..=50.0)
                    .step(1.0)
                    .unit("m")
                    .on_change(|m, v, _| m.settings.room_width = v as f32);
                ui.slider(
                    "length",
                    &t.room_length,
                    f64::from(s.room_length),
                    10.0..=100.0,
                )
                .step(5.0)
                .unit("m")
                .on_change(|m, v, _| m.settings.room_length = v as f32);
                ui.slider(
                    "mounting",
                    &t.mounting_height,
                    f64::from(s.mounting_height),
                    3.0..=15.0,
                )
                .step(0.5)
                .unit("m")
                .on_change(|m, v, _| m.settings.mounting_height = v as f32);
            }
        }
        ui.toggle("luminaire_shown", &t.show_luminaire, s.show_luminaire)
            .on_change(|m, on, _| m.settings.show_luminaire = on);
        ui.toggle("solid", &t.show_solid, s.show_photometric_solid)
            .on_change(|m, on, _| m.settings.show_photometric_solid = on);
        ui.toggle("shadows", &t.show_shadows, s.show_shadows)
            .on_change(|m, on, _| m.settings.show_shadows = on);
        ui.hint(&t.controls_hint).id("keys");
    }

    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Session, UiEvent, Value};

    #[test]
    fn settings_follow_the_controls_and_read_as_the_viewers_json() {
        let mut s = Session::<Scene3dPanel>::open(Env::new("en"), &Vec::new());
        assert!(s.table().get("width").is_some() && s.table().get("road").is_none());
        s.dispatch(UiEvent::change("scene", Value::Text("1".into())));
        assert!(s.table().get("road/lanes").is_some() && s.table().get("road_summary").is_some());
        s.dispatch(UiEvent::change("road/lanes", Value::Num(4.0)));
        s.dispatch(UiEvent::change("luminaire/mounting", Value::Num(10.0)));
        // (the room's 5 m became the road's shortest, 30 m)
        assert_eq!(s.model().settings.room_length, 30.0);
        s.dispatch(UiEvent::change("road/length", Value::Num(100.0)));
        s.dispatch(UiEvent::change("shadows", Value::Bool(true)));
        let m = s.model().settings.clone();
        assert_eq!((m.scene_type, m.num_lanes, m.mounting_height), (1, 4, 10.0));
        assert!(m.show_shadows);
        // the viewer's own JSON keys
        let json: serde_json::Value = serde_json::from_str(&m.to_json()).unwrap();
        assert_eq!(json["scene_type"], 1);
        assert_eq!(json["num_lanes"], 4);
        assert_eq!(json["show_shadows"], true);
        // 4 lanes of 3.5 m and two 2 m sidewalks; poles 35 m apart over 100 m
        assert_eq!(m.road(), (18.0, 2, 35.0));
        assert_eq!(s.link(), vec![("scene3d".into(), "road".into())]);
        let back = Scene3dPanel::open(&Env::new("en"), &s.link());
        assert_eq!(back.settings.scene_type, 1);
    }

    #[test]
    fn every_language() {
        for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
            for scene in SCENES {
                let link = vec![("scene3d".to_string(), scene.to_string())];
                let s = Session::<Scene3dPanel>::open(Env::new(lang), &link);
                assert!(s.table().problems().is_empty(), "{lang} {scene}");
            }
        }
    }
}
