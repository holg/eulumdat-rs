//! An interior design handed on: its report, the Light scene's plan, an
//! IFC model; with and without sensors, emergency lighting, the observer.

use std::sync::Arc;

use eulumdat::zonal::{design_room, LlfPreset, ReflectancePreset, RoomPreset, SolveMode};

use super::*;
use crate::emergency_plan::EmSettings;
use crate::screens::emergency_planning::{EmSite, EmergencyPlanning};
use crate::screens::luminaire::sample;
use crate::screens::sensor_planning::{SensorPlanning, Site};
use crate::sensor_plan::Settings;
use crate::sensors::demo_sensors;
use crate::ui::{Env, Session};
use crate::weighting::typst_cli_compiles;

/// The landing page's classroom with the demo LED: 24 luminaires (6 × 4).
struct Classroom {
    ldt: Arc<Eulumdat>,
    room: Room,
    reflectances: Reflectances,
    llf: LightLossFactor,
    cu: CuTable,
    result: ZonalResult,
}

fn classroom(point_by_point: bool) -> Classroom {
    let ldt = sample("demo-led-3000k").expect("the demo LED").ldt;
    let preset = RoomPreset::Classroom;
    let room = preset.to_room();
    let reflectances = ReflectancePreset::Standard.to_reflectances();
    let llf = LlfPreset::Led.to_llf();
    let cu = CuTable::calculate(&ldt);
    let result = design_room(
        &ldt,
        &room,
        &reflectances,
        &llf,
        preset.target_lux(),
        &cu,
        SolveMode::TargetToCount,
        12,
        10.0,
        None,
        None,
        point_by_point,
    );
    Classroom {
        ldt,
        room,
        reflectances,
        llf,
        cu,
        result,
    }
}

impl Classroom {
    fn design(&self) -> InteriorDesign<'_> {
        InteriorDesign {
            name: "Classroom",
            ldt: &self.ldt,
            room: &self.room,
            reflectances: &self.reflectances,
            llf: &self.llf,
            result: &self.result,
            cu: &self.cu,
            units: UnitSystem::default(),
            sensors: None,
            emergency: None,
            observer: None,
            weighting: None,
        }
    }

    /// The sensors of the landing page: 3 × 3 demo presence detectors.
    fn sensors(&self) -> Session<SensorPlanning> {
        let mut model = SensorPlanning::hosted(Settings::indoor(RoomPreset::Classroom));
        model.sensors = demo_sensors();
        model.site = Some(Site {
            length: self.room.length,
            width: self.room.width,
            mount: self.room.height,
            workplane: self.room.workplane_height,
            outline: None,
            luminaires: Arc::new(self.result.layout.positions()),
            power_w: self.ldt.wattage() * self.result.layout.count as f64,
        });
        Session::with_model(Env::new("en"), model)
    }

    /// An escape route through the room, an exit, the room as open area.
    fn emergency(&self, luminaire: &str, show: bool) -> Session<EmergencyPlanning> {
        let link = format!(
            "em=1&eml={luminaire}&emstd=en1838&emr=1,4;9,4~2&emp=ex:10,4,180{}",
            if show { "&emview=1" } else { "" }
        );
        let mut settings = EmSettings::new("en1838");
        settings.take_link(|key| {
            link.split('&')
                .filter_map(|kv| kv.split_once('='))
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        });
        let mut model = EmergencyPlanning::hosted(settings);
        let mut site = EmSite::rectangle(self.room.length, self.room.width, self.room.height);
        site.luminaires = Arc::new(self.result.layout.positions());
        model.site = Some(site);
        model.loaded = Some(self.ldt.clone());
        Session::with_model(Env::new("en"), model)
    }
}

#[test]
fn the_report_of_a_design() {
    let c = classroom(true);
    assert_eq!(
        (
            c.result.layout.count,
            c.result.layout.rows,
            c.result.layout.cols
        ),
        (24, 6, 4)
    );
    let report = c.design().report();
    for part in [
        "= Interior Lighting Design Report",
        "*Luminaire:* Demo LED downlight",
        "== Room Parameters",
        "[Length], [*10.0 m*], [Width], [*8.0 m*], [Height], [*3.0 m*]",
        "== Cavity Analysis",
        "== Results",
        "[Luminaires], [*24 (6×4)*]",
        "[Spacing], [*OK*]",
        "== Room Plan",
        "== Cavity Section",
        "== Illuminance Heatmap (Point-by-Point)",
        "== Coefficient of Utilization Table",
    ] {
        assert!(report.contains(part), "{part}");
    }
    assert!(report.contains(&format!(
        "[Achieved], [*{:.0} lux*]",
        c.result.achieved_illuminance
    )));
    // nothing of what was not planned
    assert!(!report.contains("Presence Sensors") && !report.contains("Emergency Lighting"));
    assert!(c.design().emergency_report().is_none());
    // without the point-by-point grid there is no heatmap page
    let plain = classroom(false);
    assert!(!plain.design().report().contains("Illuminance Heatmap"));
    // a shaped room says so
    let mut shaped = classroom(false);
    shaped.room = shaped.room.clone().with_outline(Some(vec![
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (5.0, 4.0),
        (5.0, 8.0),
        (0.0, 8.0),
    ]));
    assert!(shaped
        .design()
        .report()
        .contains("Room outline with 6 corners"));
    // (compiled where the typst CLI is installed)
    typst_cli_compiles(&report, "interior_design").expect("the report compiles");
}

#[test]
fn the_report_with_sensors_emergency_lighting_and_the_observer() {
    let c = classroom(true);
    let sensors = c.sensors();
    let emergency = c.emergency("route", false);
    let plan = sensors.model().plan().expect("the sensors").clone();
    let energy = sensors.model().energy();
    let result = emergency
        .model()
        .result()
        .expect("the emergency lighting")
        .clone();
    let settings = emergency.model().s.clone();
    let design = InteriorDesign {
        sensors: Some(DesignSensors {
            plan: &plan,
            energy: energy.as_ref(),
            show_all: false,
        }),
        emergency: Some(DesignEmergency {
            result: &result,
            settings: &settings,
        }),
        ..c.design()
    };
    let report = design.report();
    for part in [
        "== Presence Sensors",
        "== Emergency Lighting (EN 1838:2013)",
        "=== Floor in emergency mode",
        "== Coefficient of Utilization Table",
    ] {
        assert!(report.contains(part), "{part}");
    }
    // in the report's order: heatmap, sensors, emergency, CU table
    let at = |part: &str| report.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(at("== Illuminance Heatmap") < at("== Presence Sensors"));
    assert!(at("== Presence Sensors") < at("== Emergency Lighting"));
    assert!(at("== Emergency Lighting") < at("== Coefficient of Utilization"));
    typst_cli_compiles(&report, "interior_design_full").expect("the report compiles");
    // the emergency lighting alone
    let (file, alone) = design.emergency_report().expect("its own report");
    assert_eq!(file, "emergency_lighting_en1838");
    assert!(alone.contains("#show: report.with(") && alone.contains("= Emergency Lighting Report"));
    assert!(alone.contains("10.0 × 8.0 m, 3.0 m high, 80.0 m² floor"));
    assert!(!alone.contains("== Presence Sensors"));
    typst_cli_compiles(&alone, "interior_design_emergency").expect("it compiles");
}

#[test]
fn the_light_scenes_plan() {
    let c = classroom(false);
    // the design alone: the room, its luminaires under the ceiling
    let plan = c.design().scene_plan();
    assert_eq!(plan.name, "Classroom 10.0 × 8.0 m");
    assert!(plan.indoor && !plan.street && plan.floor.is_none());
    assert_eq!((plan.outline.len(), plan.height), (4, 3.0));
    assert_eq!(plan.reflectances, [0.7, 0.5, 0.2]);
    assert_eq!(plan.plane, c.room.workplane_height as f32);
    assert_eq!(plan.luminaires.len(), 24);
    assert!(plan
        .luminaires
        .iter()
        .all(|l| l.role == LampRole::Normal && l.photometry == 0 && !l.pendant));
    // (surface mounted: clear of the ceiling)
    assert!(plan
        .luminaires
        .iter()
        .all(|l| (l.position.y - 2.88).abs() < 1e-5));
    assert!(plan.sensors.is_empty() && plan.photometries.is_empty());
    assert!(plan.emergency.is_none() && !plan.emergency_mode);

    // with sensors and emergency luminaires of their own
    let sensors = c.sensors();
    let emergency = c.emergency("route", true);
    let sensor_plan = sensors.model().plan().unwrap().clone();
    let result = emergency.model().result().unwrap().clone();
    let settings = emergency.model().s.clone();
    let design = InteriorDesign {
        sensors: Some(DesignSensors {
            plan: &sensor_plan,
            energy: None,
            show_all: false,
        }),
        emergency: Some(DesignEmergency {
            result: &result,
            settings: &settings,
        }),
        ..c.design()
    };
    let plan = design.scene_plan();
    assert_eq!(plan.sensors.len(), 9);
    assert_eq!(plan.sensor_height, 3.0);
    let own = result.positions.len();
    assert!(own > 0);
    assert_eq!(plan.luminaires.len(), 24 + own);
    assert_eq!(
        plan.luminaires
            .iter()
            .filter(|l| l.role == LampRole::Emergency && l.photometry == 1)
            .count(),
        own
    );
    // the emergency type at its flux × the maintenance factor
    assert_eq!(plan.photometries.len(), 1);
    assert!(plan.photometries[0]
        .name
        .contains("emergency, 180 lm × MF 0.80"));
    let at_flux = Eulumdat::parse(&plan.photometries[0].ldt).unwrap();
    assert!((eulumdat::emergency::luminaire_flux_lm(&at_flux) - 144.0).abs() < 1.0);
    // the plan opens as the designer shows it: in emergency mode
    assert!(plan.emergency_mode);
    let em = plan.emergency.expect("the emergency plan");
    assert_eq!((em.routes.len(), em.points.len()), (1, 1));
    assert_eq!(em.routes[0].1, 2.0);
    assert_eq!(em.route_stairs, vec![false]);
    assert_eq!(em.open_area.as_ref().map(Vec::len), Some(4));
    assert_eq!(em.standard.name, "EN 1838:2013");
    assert_eq!(
        (em.standard.route_centre_lx, em.standard.lux_max),
        (1.0, 5.0)
    );
    assert_eq!(em.points[0].symbol, "🚪");

    // the room's own luminaires as the emergency lighting: combined
    let combined = c.emergency("room", false);
    let result = combined.model().result().expect("a result").clone();
    let settings = combined.model().s.clone();
    let plan = InteriorDesign {
        emergency: Some(DesignEmergency {
            result: &result,
            settings: &settings,
        }),
        ..c.design()
    }
    .scene_plan();
    assert_eq!(plan.luminaires.len(), 24);
    assert!(plan.photometries.is_empty() && !plan.emergency_mode);
    match plan.luminaires[0].role {
        // a tenth of the flux, times the maintenance factor
        LampRole::Combined { emergency } => assert!((emergency - 0.08).abs() < 1e-6),
        other => panic!("{other:?}"),
    }
}

#[cfg(feature = "ifc-export")]
#[test]
fn the_design_as_an_ifc_model() {
    let c = classroom(false);
    let emergency = c.emergency("route", false);
    let result = emergency.model().result().unwrap().clone();
    let settings = emergency.model().s.clone();
    let design = InteriorDesign {
        emergency: Some(DesignEmergency {
            result: &result,
            settings: &settings,
        }),
        ..c.design()
    };
    let (file, text) = design.ifc();
    assert_eq!(file, "classroom.ifc");
    let building = eulumdat_ifc::Building::parse(&text).expect("a model");
    assert_eq!(building.rooms.len(), 1);
    let plan = building.plan(0);
    assert_eq!((plan.length.round(), plan.width.round()), (10.0, 8.0));
    assert_eq!(plan.luminaires.iter().filter(|l| !l.emergency).count(), 24);
    assert_eq!(
        plan.luminaires.iter().filter(|l| l.emergency).count(),
        result.positions.len()
    );
    assert_eq!(plan.doors.iter().filter(|d| d.exit).count(), 1);
    assert_eq!(building.photometries.len(), 2);
    // (a name with other signs is a file name still)
    assert_eq!(file_name("Open Office / 2"), "open_office___2");
}
