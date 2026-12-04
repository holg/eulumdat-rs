//! What a ray file holds, from the viewer's status (the JSON the web page
//! reads from the browser's storage and a native host from
//! `eulumdat_bevy::tm25::host_state`): the quality check, the far field and
//! its cross sections, the irradiance on the target plane, horticulture
//! and UV numbers, the spectrum; the charts of them (SVG in the
//! renderer's ink, one or two series in the data-viz palette's first two
//! slots, checked for colour-vision deficiency in both themes); and the
//! luminance map the camera sees, as a picture.

use serde_json::Value;

/// One finding of the file's quality check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finding {
    /// `error`, `warning` or `note`.
    pub severity: String,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quality {
    pub errors: u64,
    pub warnings: u64,
    pub verdict: String,
    /// The far field's noise per 10° × 5° bin at γ = 30° (a share).
    pub noise: f64,
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FarField {
    /// `cd` or `W/sr`.
    pub unit: String,
    pub peak: f64,
    /// The azimuthal average over γ, relative to its peak.
    pub gamma: Vec<f64>,
    pub relative: Vec<f64>,
    pub half_deg: Option<f64>,
    /// Cross sections through the axis, −90° … 90° (C 0 / 180 and C 90 / 270).
    pub cut_x: Vec<(f64, f64)>,
    pub cut_y: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Irradiance {
    pub unit: String,
    pub peak: f64,
    /// (radius mm, value) from the axis outwards.
    pub radial: Vec<(f64, f64)>,
    pub z_mm: f64,
    pub half_mm: f64,
    /// The share of the flux inside the plane's square.
    pub captured: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Horticulture {
    /// µmol/s from the file's flux.
    pub ppf: f64,
    /// µmol/J of the spectrum.
    pub per_watt: f64,
    /// µmol m⁻² s⁻¹ at the plane's peak (with the plane on).
    pub ppfd_peak: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UvExposure {
    pub action: String,
    /// The effective share of the radiometric value.
    pub fraction: f64,
    /// J/m² in 8 h.
    pub limit: f64,
    /// W/m² effective at the plane's peak (with the plane on).
    pub peak_effective: Option<f64>,
    pub seconds_to_limit: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpectrumLine {
    pub wavelengths: Vec<f64>,
    pub values: Vec<f64>,
    pub peak_nm: Option<f64>,
    /// Ultraviolet: the viewer draws it in false colour.
    pub uv: bool,
}

/// Everything the status says, typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    /// Why the file could not be read (then nothing else).
    pub error: Option<String>,
    /// The file's own text lines: its first (a title), its second and
    /// seventh (maker, product).
    pub title: String,
    pub subtitle: String,
    pub date: String,
    pub quality: Option<Quality>,
    pub far_field: Option<FarField>,
    pub irradiance: Option<Irradiance>,
    pub horticulture: Option<Horticulture>,
    pub uv: Option<UvExposure>,
    pub spectrum: Option<SpectrumLine>,
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

fn opt_num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn text(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn numbers(v: &Value, k: &str) -> Vec<f64> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default()
}

fn pairs(v: &Value, k: &str) -> Vec<(f64, f64)> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// The object at `k` (not null).
fn object<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k).filter(|x| x.is_object())
}

impl Analysis {
    /// From the viewer's status JSON.
    pub fn from_status(json: &str) -> Option<Self> {
        let st: Value = serde_json::from_str(json).ok()?;
        if let Some(error) = st.get("error").and_then(Value::as_str) {
            return Some(Self {
                error: Some(error.to_string()),
                ..Self::default()
            });
        }
        let lines: Vec<String> = st
            .get("text")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|l| l.as_str().unwrap_or_default().trim().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let line = |i: usize| lines.get(i).cloned().unwrap_or_default();
        let subtitle = [line(1), line(6)]
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        let quality = object(&st, "quality").map(|q| Quality {
            errors: num(q, "errors") as u64,
            warnings: num(q, "warnings") as u64,
            verdict: text(q, "verdict"),
            noise: num(q, "noise"),
            findings: q
                .get("findings")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|f| Finding {
                            severity: text(f, "severity"),
                            code: text(f, "code"),
                            message: text(f, "message"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        });
        let far_field = object(&st, "far_field").map(|ff| FarField {
            unit: if text(ff, "unit") == "Candela" {
                "cd".into()
            } else {
                "W/sr".into()
            },
            peak: num(ff, "peak"),
            gamma: numbers(ff, "gamma"),
            relative: numbers(ff, "relative"),
            half_deg: opt_num(ff, "half_intensity_deg"),
            cut_x: pairs(ff, "cut_x"),
            cut_y: pairs(ff, "cut_y"),
        });
        let irradiance = object(&st, "irradiance").map(|ir| Irradiance {
            unit: text(ir, "unit"),
            peak: num(ir, "peak"),
            radial: pairs(ir, "radial"),
            z_mm: num(ir, "z_mm"),
            half_mm: num(ir, "half_mm"),
            captured: num(ir, "captured"),
        });
        let horticulture = object(&st, "horticulture").map(|h| Horticulture {
            ppf: num(h, "ppf_umol_s"),
            per_watt: num(h, "ppfd_per_watt"),
            ppfd_peak: opt_num(h, "ppfd_peak_umol_m2_s"),
        });
        let uv = object(&st, "uv").map(|u| UvExposure {
            action: text(u, "action_spectrum"),
            fraction: num(u, "effective_fraction"),
            limit: opt_num(u, "limit_j_per_m2").unwrap_or(30.0),
            peak_effective: opt_num(u, "plane_peak_effective_w_per_m2"),
            seconds_to_limit: opt_num(u, "seconds_to_limit_at_peak"),
        });
        let spectrum = object(&st, "spectrum")
            .map(|s| SpectrumLine {
                wavelengths: numbers(s, "wavelengths"),
                values: numbers(s, "values"),
                peak_nm: s.get("peak").and_then(|p| p.get(0)).and_then(Value::as_f64),
                uv: s.get("uv").and_then(Value::as_bool).unwrap_or(false),
            })
            .filter(|s| s.wavelengths.len() > 1 && s.wavelengths.len() == s.values.len());
        Some(Self {
            error: None,
            title: line(0),
            subtitle,
            date: text(&st, "date"),
            quality,
            far_field,
            irradiance,
            horticulture,
            uv,
            spectrum,
        })
    }
}

/// What the camera sees: the luminance of the kept rays that head towards
/// it, per pixel of a plane square to the view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LuminanceMap {
    pub unit: String,
    pub pixel_mm: f64,
    pub width: usize,
    pub height: usize,
    pub peak: f64,
    pub mean_lit: f64,
    pub rays_per_lit_pixel: f64,
    /// Row by row, row 0 at the bottom.
    pub values: Vec<f64>,
}

impl LuminanceMap {
    pub fn from_json(json: &str) -> Option<Self> {
        let m: Value = serde_json::from_str(json).ok()?;
        let map = Self {
            unit: text(&m, "unit"),
            pixel_mm: num(&m, "pixel_mm"),
            width: num(&m, "width") as usize,
            height: num(&m, "height") as usize,
            peak: num(&m, "peak"),
            mean_lit: num(&m, "mean_lit"),
            rays_per_lit_pixel: num(&m, "rays_per_lit_pixel"),
            values: numbers(&m, "values"),
        };
        (map.width > 0 && map.height > 0 && map.values.len() == map.width * map.height)
            .then_some(map)
    }

    /// The map as a PNG: black where no ray lands, else one hue from dark
    /// (little) to light (the peak), upscaled to at least 384 px a side.
    pub fn png(&self) -> Vec<u8> {
        // the data-viz sequential blue, step 700 … 100
        const RAMP: [[f64; 3]; 7] = [
            [13.0, 54.0, 107.0],
            [24.0, 79.0, 149.0],
            [37.0, 106.0, 191.0],
            [57.0, 135.0, 229.0],
            [109.0, 167.0, 236.0],
            [158.0, 197.0, 244.0],
            [205.0, 226.0, 251.0],
        ];
        let scale = (384 / self.width.max(self.height)).max(1);
        let (w, h) = (self.width * scale, self.height * scale);
        let mut pixels = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                // (row 0 of the map is the bottom of the picture)
                let v = self.values[(self.height - 1 - y / scale) * self.width + x / scale];
                let at = (y * w + x) * 4;
                pixels[at + 3] = 255;
                if v <= 0.0 || self.peak <= 0.0 {
                    continue;
                }
                let t = (v / self.peak).clamp(0.0, 1.0) * (RAMP.len() - 1) as f64;
                let k = (t.floor() as usize).min(RAMP.len() - 2);
                let f = t - k as f64;
                for c in 0..3 {
                    pixels[at + c] = (RAMP[k][c] + (RAMP[k + 1][c] - RAMP[k][c]) * f) as u8;
                }
            }
        }
        let mut out = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut out);
        let _ = image::ImageEncoder::write_image(
            encoder,
            &pixels,
            w as u32,
            h as u32,
            image::ExtendedColorType::Rgba8,
        );
        out
    }
}

/// How many rays head towards the camera (the viewer's camera view).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraView {
    pub selected: u64,
    pub total: u64,
}

impl CameraView {
    pub fn from_json(json: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(json).ok()?;
        let view = Self {
            selected: num(&v, "selected") as u64,
            total: num(&v, "total") as u64,
        };
        (view.total > 0).then_some(view)
    }
}

/// A series of a chart: its points, colour and name (for the legend).
pub struct Series<'a> {
    pub points: Vec<(f64, f64)>,
    pub colour: &'a str,
    pub name: Option<&'a str>,
}

/// The chart's first two colours (blue, orange) for the theme: slot 1 and
/// 2 of the data-viz palette, light and dark steps.
pub fn colours(dark: bool) -> [&'static str; 2] {
    if dark {
        ["#3987e5", "#d95926"]
    } else {
        ["#2a78d6", "#eb6834"]
    }
}

/// Chart size (SVG units).
pub const CHART: (f64, f64) = (520.0, 176.0);

/// A small line chart: the series over `x` (from, to), values from 0 to
/// `y_max`, labels under the axis (x, text) and the top value at the
/// left. Ink (axes, texts) is the renderer's (`currentColor`). Two or more
/// series get a legend, and every series after the first is dashed, so
/// none is told apart by its colour alone.
pub fn line_chart(
    series: &[Series<'_>],
    x: (f64, f64),
    y_max: f64,
    x_labels: &[(f64, String)],
    y_label: Option<String>,
) -> String {
    let (w, h) = CHART;
    let (left, right, top, bottom) = (46.0, w - 14.0, 30.0, h - 28.0);
    let span = (x.1 - x.0).abs().max(1e-9);
    let px = |v: f64| left + (v - x.0) / span * (right - left);
    let py = |v: f64| bottom - (v / y_max.max(1e-12)).clamp(0.0, 1.05) * (bottom - top);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" font-family="sans-serif" font-size="14">"#
    );
    // the axis and a light line at the top value
    svg.push_str(&format!(
        r#"<line x1="{left}" y1="{bottom}" x2="{right}" y2="{bottom}" stroke="currentColor" stroke-opacity="0.45" stroke-width="1"/>"#
    ));
    svg.push_str(&format!(
        r#"<line x1="{left}" y1="{top}" x2="{right}" y2="{top}" stroke="currentColor" stroke-opacity="0.15" stroke-width="1"/>"#
    ));
    if x.0 < 0.0 && x.1 > 0.0 {
        let zero = px(0.0);
        svg.push_str(&format!(
            r#"<line x1="{zero:.1}" y1="{top}" x2="{zero:.1}" y2="{bottom}" stroke="currentColor" stroke-opacity="0.15" stroke-width="1"/>"#
        ));
    }
    for (at, label) in x_labels {
        let anchor = if (*at - x.0).abs() < 1e-9 {
            "start"
        } else if (*at - x.1).abs() < 1e-9 {
            "end"
        } else {
            "middle"
        };
        svg.push_str(&format!(
            r#"<text x="{:.1}" y="{:.1}" fill="currentColor" fill-opacity="0.75" text-anchor="{anchor}">{}</text>"#,
            px(*at),
            bottom + 19.0,
            escape(label)
        ));
    }
    if let Some(label) = y_label {
        svg.push_str(&format!(
            r#"<text x="{left}" y="{:.1}" fill="currentColor" fill-opacity="0.75">{}</text>"#,
            top - 10.0,
            escape(&label)
        ));
    }
    let named: Vec<&Series<'_>> = series.iter().filter(|s| s.name.is_some()).collect();
    if named.len() >= 2 {
        // the legend, at the top right
        let mut at = right;
        for s in named.iter().rev() {
            let name = escape(s.name.unwrap_or_default());
            let width = 8.0 * name.chars().count() as f64 + 30.0;
            at -= width;
            let dash = if std::ptr::eq(*s, named[0]) {
                ""
            } else {
                r#" stroke-dasharray="5 3""#
            };
            svg.push_str(&format!(
                r#"<line x1="{at:.1}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{c}" stroke-width="2.5"{dash}/><text x="{:.1}" y="{:.1}" fill="currentColor">{name}</text>"#,
                at + 18.0,
                at + 22.0,
                top - 10.0 + 5.0,
                y = top - 10.0,
                c = s.colour
            ));
        }
    }
    for (i, s) in series.iter().enumerate() {
        if s.points.len() < 2 {
            continue;
        }
        let dash = if i == 0 {
            ""
        } else {
            r#" stroke-dasharray="7 4""#
        };
        let points: Vec<String> = s
            .points
            .iter()
            .map(|(a, v)| format!("{:.1},{:.1}", px(*a), py(*v)))
            .collect();
        svg.push_str(&format!(
            r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"{dash}/>"#,
            points.join(" "),
            s.colour
        ));
    }
    svg.push_str("</svg>");
    svg
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A number with a sensible precision for the panel (small values in
/// scientific notation).
pub fn short(v: f64) -> String {
    if v == 0.0 {
        "0".into()
    } else if v.abs() >= 1e5 || v.abs() < 1e-3 {
        format!("{v:.3e}")
    } else if v.abs() >= 100.0 {
        format!("{v:.0}")
    } else if v.abs() >= 1.0 {
        format!("{v:.3}")
    } else {
        format!("{v:.4}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_typed() {
        let json = r#"{"name":"x","rays":1000,"kept":500,"text":["LED 1","ams OSRAM","","","","","OSLON"],
            "date":"2020-01-01","far_field":{"unit":"Candela","peak":2.5,"gamma":[0,90,180],
            "relative":[1,0.5,0],"half_intensity_deg":60,"cut_x":[[-90,0],[0,2.5],[90,0]],"cut_y":[[-90,0],[0,2.4],[90,0]]},
            "spectrum":{"wavelengths":[400,500,600],"values":[0.1,1,0.2],"peak":[500,1],"uv":false},
            "quality":{"verdict":"usable","errors":0,"warnings":1,"noise":0.04,
            "findings":[{"severity":"warning","code":"Q12","message":"few rays"}]},
            "irradiance":null,"uv":null,"horticulture":{"ppf_umol_s":1.2,"ppfd_per_watt":2.5,"ppfd_peak_umol_m2_s":null}}"#;
        let a = Analysis::from_status(json).unwrap();
        assert_eq!(a.title, "LED 1");
        assert_eq!(a.subtitle, "ams OSRAM · OSLON");
        let ff = a.far_field.unwrap();
        assert_eq!((ff.unit.as_str(), ff.half_deg), ("cd", Some(60.0)));
        assert_eq!(ff.cut_y[1], (0.0, 2.4));
        assert_eq!(a.quality.unwrap().findings[0].code, "Q12");
        assert!(a.irradiance.is_none() && a.uv.is_none());
        assert_eq!(a.horticulture.unwrap().ppfd_peak, None);
        assert_eq!(a.spectrum.unwrap().peak_nm, Some(500.0));
        let failed = Analysis::from_status(r#"{"error":"not a ray file"}"#).unwrap();
        assert_eq!(failed.error.as_deref(), Some("not a ray file"));
    }

    #[test]
    fn a_luminance_map_as_a_picture() {
        let json = r#"{"unit":"cd/m²","pixel_mm":0.05,"width":2,"height":2,"peak":4,
            "mean_lit":2.5,"rays_per_lit_pixel":100,"values":[0,1,4,2]}"#;
        let m = LuminanceMap::from_json(json).unwrap();
        let png = m.png();
        let picture = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(picture.dimensions(), (384, 384));
        // the bottom left pixel of the map (row 0) is unlit: black
        assert_eq!(picture.get_pixel(0, 383).0, [0, 0, 0, 255]);
        // the peak (row 1, column 0: the top left) is the lightest step
        assert_eq!(picture.get_pixel(0, 0).0, [205, 226, 251, 255]);
        assert!(LuminanceMap::from_json(r#"{"width":2,"height":2,"values":[1]}"#).is_none());
        assert_eq!(
            CameraView::from_json(r#"{"selected":5,"total":100,"cone_deg":8}"#),
            Some(CameraView {
                selected: 5,
                total: 100
            })
        );
        assert_eq!(CameraView::from_json(r#"{"selected":0,"total":0}"#), None);
    }

    #[test]
    fn a_chart_with_two_named_series() {
        let [a, b] = colours(false);
        let svg = line_chart(
            &[
                Series {
                    points: vec![(-90.0, 0.0), (0.0, 2.0), (90.0, 0.0)],
                    colour: a,
                    name: Some("x"),
                },
                Series {
                    points: vec![(-90.0, 0.0), (0.0, 1.0), (90.0, 0.0)],
                    colour: b,
                    name: Some("y"),
                },
            ],
            (-90.0, 90.0),
            2.0,
            &[
                (-90.0, "−90°".into()),
                (0.0, "0°".into()),
                (90.0, "90°".into()),
            ],
            Some("2 cd".into()),
        );
        assert_eq!(svg.matches("<polyline").count(), 2);
        // a legend: both names; the second series dashed
        assert!(svg.contains(">x</text>") && svg.contains(">y</text>"));
        assert!(svg.contains("currentColor"));
        assert_eq!(svg.matches(r#"stroke-dasharray="7 4""#).count(), 1);
    }
}
