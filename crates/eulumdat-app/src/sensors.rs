//! Presence and motion sensors as the app holds them: a named sensor file
//! (a sensor LDT = a detection volume in metres, or a SensXML file), and the
//! demo sensors.

use std::sync::Arc;

use eulumdat::sensor::{DetectionVolume, SensXml, SensorFile};
use eulumdat::Eulumdat;

/// Parsed sensor data, shared (a sensor is read once and shown in many
/// places).
#[derive(Clone)]
pub enum SensorData {
    Ldt(Arc<DetectionVolume>),
    Xml(Arc<SensXml>),
}

impl PartialEq for SensorData {
    /// The same parse (pointer equality): a new parse is new data.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (SensorData::Ldt(a), SensorData::Ldt(b)) => Arc::ptr_eq(a, b),
            (SensorData::Xml(a), SensorData::Xml(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for SensorData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SensorData::Ldt(_) => "sensor LDT",
            SensorData::Xml(_) => "SensXML",
        })
    }
}

impl SensorData {
    /// The core's own type (coverage planning, comparisons).
    pub fn to_core(&self) -> SensorFile {
        match self {
            SensorData::Ldt(v) => SensorFile::Ldt((**v).clone()),
            SensorData::Xml(x) => SensorFile::Xml((**x).clone()),
        }
    }

    /// An address that tells one parse from another (for keys).
    pub fn identity(&self) -> usize {
        match self {
            SensorData::Ldt(v) => Arc::as_ptr(v) as usize,
            SensorData::Xml(x) => Arc::as_ptr(x) as usize,
        }
    }

    pub fn is_xml(&self) -> bool {
        matches!(self, SensorData::Xml(_))
    }
}

/// One sensor the app knows.
#[derive(Clone, Debug, PartialEq)]
pub struct SensorEntry {
    pub name: String,
    pub data: SensorData,
}

impl SensorEntry {
    /// Parse a sensor file; `content_type` is the GLDF content type
    /// (`sensor/sensldt` / `sensor/sensxml`) or empty.
    pub fn from_bytes(name: &str, content_type: &str, bytes: &[u8]) -> Option<Self> {
        let xml = content_type.ends_with("sensxml")
            || bytes.windows(8).take(800).any(|w| w == b"<SensXML");
        let data = if xml {
            SensorData::Xml(Arc::new(SensXml::parse(bytes).ok()?))
        } else {
            let text = String::from_utf8_lossy(bytes);
            SensorData::Ldt(Arc::new(DetectionVolume::new(Eulumdat::parse(&text).ok()?)))
        };
        Some(Self {
            name: name.to_string(),
            data,
        })
    }

    /// A luminaire file read as a sensor LDT (its table taken as ranges in
    /// metres).
    pub fn from_ldt(name: &str, ldt: Eulumdat) -> Self {
        Self {
            name: name.to_string(),
            data: SensorData::Ldt(Arc::new(DetectionVolume::new(ldt))),
        }
    }

    /// A synthetic demo sensor (our own numbers, not a product).
    pub fn is_demo(&self) -> bool {
        self.name.starts_with(DEMO_PREFIX)
    }
}

/// How the demo sensors' names begin.
pub const DEMO_PREFIX: &str = "Demo ·";

/// Names, content types and bytes of the demo sensors (synthetic, written
/// by `crates/eulumdat/tests/fixtures/sensors/make_demo.py`).
const DEMOS: [(&str, &str, &[u8]); 6] = [
    (
        "Demo · ceiling presence detector (sensor LDT)",
        "sensor/sensldt",
        include_bytes!("../demo/demo_ceiling_360.ldt"),
    ),
    (
        "Demo · corridor detector (sensor LDT)",
        "sensor/sensldt",
        include_bytes!("../demo/demo_corridor.ldt"),
    ),
    (
        "Demo · ceiling detector (SensXML)",
        "sensor/sensxml",
        include_bytes!("../demo/demo_ceiling_sensxml.xml"),
    ),
    (
        "Demo · wall motion detector 180° (SensXML)",
        "sensor/sensxml",
        include_bytes!("../demo/demo_wall_180_sensxml.xml"),
    ),
    (
        "Demo · high-bay detector 6–14 m (SensXML)",
        "sensor/sensxml",
        include_bytes!("../demo/demo_highbay_sensxml.xml"),
    ),
    (
        "Demo · corridor detector (SensXML)",
        "sensor/sensxml",
        include_bytes!("../demo/demo_corridor_sensxml.xml"),
    ),
];

/// Names and bytes of the demo sensors (to add them to a project).
pub fn demo_sensor_sources() -> Vec<(&'static str, &'static [u8])> {
    DEMOS
        .iter()
        .map(|(name, _, bytes)| (*name, *bytes))
        .collect()
}

/// The name of the n-th demo sensor (`demo2` in a link).
pub fn demo_sensor_name(index: usize) -> Option<&'static str> {
    DEMOS.get(index).map(|(name, _, _)| *name)
}

/// Which demo sensor a name is, if any.
pub fn demo_sensor_index(name: &str) -> Option<usize> {
    DEMOS.iter().position(|(demo, _, _)| *demo == name)
}

/// The demo sensors, parsed.
pub fn demo_sensors() -> Vec<SensorEntry> {
    DEMOS
        .iter()
        .filter_map(|(name, kind, bytes)| SensorEntry::from_bytes(name, kind, bytes))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_sensors_read() {
        let demos = demo_sensors();
        assert_eq!(demos.len(), 6);
        assert!(demos.iter().all(SensorEntry::is_demo));
        assert_eq!(demos.iter().filter(|d| d.data.is_xml()).count(), 4);
        // the same parse is the same data, another parse is not
        assert_eq!(demos[0], demos[0].clone());
        assert_ne!(demos[0], demo_sensors()[0]);
        assert!(SensorEntry::from_bytes("x", "", b"not a sensor").is_none());
    }
}
