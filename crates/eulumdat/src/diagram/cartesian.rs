//! Cartesian diagram data generation
//!
//! Generates the data needed for X-Y plots showing intensity vs gamma angle
//! for each C-plane.

use super::color::{Color, ColorPalette};
use super::{DiagramScale, Point2D, SvgTheme};
use crate::{Eulumdat, PhotometricSummary, Symmetry, SymmetryHandler};

/// A point in a cartesian curve
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CartesianPoint {
    /// X coordinate (gamma angle, scaled to plot width)
    pub x: f64,
    /// Y coordinate (intensity, scaled to plot height)
    pub y: f64,
    /// Original gamma angle in degrees
    pub gamma: f64,
    /// Intensity value at this point
    pub intensity: f64,
}

/// A cartesian curve for one C-plane
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CartesianCurve {
    /// Points in the curve
    pub points: Vec<CartesianPoint>,
    /// C-plane angle this curve represents
    pub c_angle: f64,
    /// Color for this curve
    pub color: Color,
    /// Label for this curve (e.g., "C0°")
    pub label: String,
}

impl CartesianCurve {
    /// Check if the curve has valid data
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Convert to SVG path string (already in screen coordinates)
    pub fn to_svg_path(&self) -> String {
        if self.points.is_empty() {
            return String::new();
        }

        let mut path = String::new();

        for (i, point) in self.points.iter().enumerate() {
            if i == 0 {
                path.push_str(&format!("M {:.1} {:.1}", point.x, point.y));
            } else {
                path.push_str(&format!(" L {:.1} {:.1}", point.x, point.y));
            }
        }

        path
    }
}

/// Complete cartesian diagram data
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CartesianDiagram {
    /// Curves for each C-plane
    pub curves: Vec<CartesianCurve>,
    /// X-axis tick values (gamma angles)
    pub x_ticks: Vec<f64>,
    /// Y-axis tick values (intensity)
    pub y_ticks: Vec<f64>,
    /// Scale information
    pub scale: DiagramScale,
    /// Maximum gamma angle in the data
    pub max_gamma: f64,
    /// Plot dimensions (for reference)
    pub plot_width: f64,
    pub plot_height: f64,
    pub margin_left: f64,
    pub margin_top: f64,
}

impl CartesianDiagram {
    /// Generate cartesian diagram data from Eulumdat
    ///
    /// # Arguments
    /// * `ldt` - The Eulumdat data
    /// * `width` - Total output width in pixels
    /// * `height` - Total output height in pixels
    /// * `max_curves` - Maximum number of curves to include (for readability)
    pub fn from_eulumdat(ldt: &Eulumdat, width: f64, height: f64, max_curves: usize) -> Self {
        let margin_left = 60.0;
        let margin_right = 25.0;
        let margin_top = 35.0;
        let margin_bottom = 50.0;

        let plot_width = width - margin_left - margin_right;
        let plot_height = height - margin_top - margin_bottom;

        let max_intensity = ldt.max_intensity();
        let max_gamma = ldt.g_angles.last().copied().unwrap_or(90.0);

        // Calculate nice Y-axis ticks
        let y_ticks = if max_intensity > 0.0 {
            // 0, step, …, up to the first tick at or above the maximum, so
            // the curve never runs above the plot.
            let step = DiagramScale::nice_step(max_intensity, 5);
            let n = (max_intensity / step - 1e-9).ceil().max(1.0) as usize;
            (0..=n).map(|i| i as f64 * step).collect::<Vec<f64>>()
        } else {
            vec![0.0, 25.0, 50.0, 75.0, 100.0]
        };

        let y_max = y_ticks.last().copied().unwrap_or(100.0);

        // Calculate X-axis ticks
        let x_ticks = {
            let step = if max_gamma <= 90.0 { 15.0 } else { 30.0 };
            let mut ticks = Vec::new();
            let mut v = 0.0;
            while v <= max_gamma {
                ticks.push(v);
                v += step;
            }
            ticks
        };

        let scale = DiagramScale {
            max_intensity,
            scale_max: y_max,
            grid_values: y_ticks.clone(),
        };

        // Generate curves
        let palette = ColorPalette::default();
        let curves = generate_curves(
            ldt,
            margin_left,
            margin_top,
            plot_width,
            plot_height,
            y_max,
            max_gamma,
            max_curves,
            &palette,
        );

        Self {
            curves,
            x_ticks,
            y_ticks,
            scale,
            max_gamma,
            plot_width,
            plot_height,
            margin_left,
            margin_top,
        }
    }

    /// Generate cartesian diagram data for a single C-plane.
    ///
    /// Uses `ldt.sample()` which handles symmetry expansion and interpolation.
    pub fn from_eulumdat_for_plane(ldt: &Eulumdat, c_plane: f64, width: f64, height: f64) -> Self {
        Self::from_eulumdat_planes(ldt, &[c_plane], width, height)
    }

    /// The principal C-planes that differ under the file's symmetry: C0,
    /// C90, C180, C270, without those the symmetry makes equal (one plane
    /// for a rotationally symmetric file, C0 / C90 for both planes, C0 / C90
    /// / C180 for C0-C180 symmetry, C0 / C90 / C270 for C90-C270 symmetry).
    pub fn principal_planes(ldt: &Eulumdat) -> Vec<f64> {
        match ldt.symmetry {
            Symmetry::VerticalAxis => vec![0.0],
            Symmetry::BothPlanes => vec![0.0, 90.0],
            Symmetry::PlaneC0C180 => vec![0.0, 90.0, 180.0],
            Symmetry::PlaneC90C270 => vec![0.0, 90.0, 270.0],
            Symmetry::None => vec![0.0, 90.0, 180.0, 270.0],
        }
    }

    /// Generate cartesian diagram data for the given C-planes (one curve
    /// each, in that order), sampled with `ldt.sample()` (symmetry and
    /// interpolation handled); the y axis fits the largest of them.
    pub fn from_eulumdat_planes(ldt: &Eulumdat, planes: &[f64], width: f64, height: f64) -> Self {
        let margin_left = 60.0;
        let margin_right = 25.0;
        let margin_top = 35.0;
        let margin_bottom = 50.0;

        let plot_width = width - margin_left - margin_right;
        let plot_height = height - margin_top - margin_bottom;

        let max_gamma = ldt.g_angles.last().copied().unwrap_or(90.0);

        // Sample intensities for each C-plane
        let sampled: Vec<Vec<f64>> = planes
            .iter()
            .map(|&c| ldt.g_angles.iter().map(|&g| ldt.sample(c, g)).collect())
            .collect();
        let max_intensity = sampled.iter().flatten().copied().fold(0.0_f64, f64::max);

        let y_ticks = if max_intensity > 0.0 {
            // 0, step, …, up to the first tick at or above the maximum, so
            // the curve never runs above the plot.
            let step = DiagramScale::nice_step(max_intensity, 5);
            let n = (max_intensity / step - 1e-9).ceil().max(1.0) as usize;
            (0..=n).map(|i| i as f64 * step).collect::<Vec<f64>>()
        } else {
            vec![0.0, 25.0, 50.0, 75.0, 100.0]
        };

        let y_max = y_ticks.last().copied().unwrap_or(100.0);

        let x_ticks = {
            let step = if max_gamma <= 90.0 { 15.0 } else { 30.0 };
            let mut ticks = Vec::new();
            let mut v = 0.0;
            while v <= max_gamma {
                ticks.push(v);
                v += step;
            }
            ticks
        };

        let scale = DiagramScale {
            max_intensity,
            scale_max: y_max,
            grid_values: y_ticks.clone(),
        };

        let palette = ColorPalette::default();
        let curves = planes
            .iter()
            .zip(&sampled)
            .enumerate()
            .map(|(k, (&c_plane, values))| {
                let points = ldt
                    .g_angles
                    .iter()
                    .zip(values)
                    .map(|(&g_angle, &intensity)| CartesianPoint {
                        x: margin_left + plot_width * (g_angle / max_gamma),
                        y: margin_top + plot_height * (1.0 - intensity / y_max),
                        gamma: g_angle,
                        intensity,
                    })
                    .collect();
                CartesianCurve {
                    points,
                    c_angle: c_plane,
                    color: palette.color_at(k),
                    label: format!("C{:.0}°", c_plane),
                }
            })
            .collect();

        Self {
            curves,
            x_ticks,
            y_ticks,
            scale,
            max_gamma,
            plot_width,
            plot_height,
            margin_left,
            margin_top,
        }
    }

    /// Get data points for all curves (useful for non-SVG rendering)
    pub fn all_data_points(&self) -> Vec<(&CartesianCurve, Vec<Point2D>)> {
        self.curves
            .iter()
            .map(|curve| {
                let points: Vec<Point2D> = curve
                    .points
                    .iter()
                    .map(|p| Point2D::new(p.x, p.y))
                    .collect();
                (curve, points)
            })
            .collect()
    }

    /// Render a cartesian diagram SVG for a given LDT, optionally at a specific C-plane.
    ///
    /// Universal entry point — usable from any frontend.
    pub fn render_svg(
        ldt: &Eulumdat,
        c_plane: Option<f64>,
        width: f64,
        height: f64,
        theme: &SvgTheme,
    ) -> String {
        Self::render_svg_with_max(ldt, c_plane, width, height, theme, None)
    }

    /// Render with an optional forced Y-axis maximum (for consistent scaling across diagrams).
    pub fn render_svg_with_max(
        ldt: &Eulumdat,
        c_plane: Option<f64>,
        width: f64,
        height: f64,
        theme: &SvgTheme,
        forced_max: Option<f64>,
    ) -> String {
        let summary = PhotometricSummary::from_eulumdat(ldt);
        let mut diagram = match c_plane {
            Some(cp) => Self::from_eulumdat_for_plane(ldt, cp, width, height),
            None => Self::from_eulumdat(ldt, width, height, 8),
        };
        // Override scale if forced_max is provided and larger than auto-calculated
        if let Some(forced) = forced_max {
            if forced > diagram.scale.max_intensity {
                let step = DiagramScale::nice_step(forced, 5);
                let n = (forced / step - 1e-9).ceil().max(1.0) as usize;
                let ticks: Vec<f64> = (0..=n).map(|i| i as f64 * step).collect();
                let y_max = ticks.last().copied().unwrap_or(100.0);
                diagram.y_ticks = ticks.clone();
                diagram.scale = DiagramScale {
                    max_intensity: forced,
                    scale_max: y_max,
                    grid_values: ticks,
                };
                // Regenerate curves with new y_max
                let palette = ColorPalette::default();
                let max_gamma = ldt.g_angles.last().copied().unwrap_or(90.0);
                diagram.curves = generate_curves(
                    ldt,
                    diagram.margin_left,
                    diagram.margin_top,
                    diagram.plot_width,
                    diagram.plot_height,
                    y_max,
                    max_gamma,
                    8,
                    &palette,
                );
            }
        }
        diagram.to_svg_with_summary(width, height, theme, &summary)
    }
}

/// Generate curves for each C-plane
#[allow(clippy::too_many_arguments)]
fn generate_curves(
    ldt: &Eulumdat,
    margin_left: f64,
    margin_top: f64,
    plot_width: f64,
    plot_height: f64,
    y_max: f64,
    max_gamma: f64,
    max_curves: usize,
    palette: &ColorPalette,
) -> Vec<CartesianCurve> {
    if ldt.intensities.is_empty() || ldt.g_angles.is_empty() || y_max <= 0.0 {
        return Vec::new();
    }

    let mut curves = Vec::new();
    let num_curves = ldt.intensities.len().min(max_curves);
    // the angle of each stored row: a symmetric file stores only part of
    // the planes (C90…C270 for C90-C270 symmetry), so row i is not
    // `c_angles[i]`
    let stored = SymmetryHandler::stored_c_angles(ldt);

    for (c_idx, intensities) in ldt.intensities.iter().take(num_curves).enumerate() {
        let mut points = Vec::new();

        for (i, (&g_angle, &intensity)) in ldt.g_angles.iter().zip(intensities.iter()).enumerate() {
            let _ = i; // unused but kept for clarity
            let x = margin_left + plot_width * (g_angle / max_gamma);
            let y = margin_top + plot_height * (1.0 - intensity / y_max);

            points.push(CartesianPoint {
                x,
                y,
                gamma: g_angle,
                intensity,
            });
        }

        let color = palette.color_at(c_idx);
        let c_angle = stored.get(c_idx).copied();
        let label = match c_angle {
            Some(c) => format!("C{:.0}°", c),
            None => format!("C{}", c_idx),
        };

        curves.push(CartesianCurve {
            points,
            c_angle: c_angle.unwrap_or(0.0),
            color,
            label,
        });
    }

    curves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::field_reassign_with_default)]
    fn create_test_ldt() -> Eulumdat {
        let mut ldt = Eulumdat::default();
        ldt.c_angles = vec![0.0, 90.0, 180.0, 270.0];
        ldt.g_angles = vec![0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0];
        ldt.intensities = vec![
            vec![100.0, 95.0, 85.0, 70.0, 50.0, 25.0, 10.0],
            vec![90.0, 88.0, 80.0, 65.0, 45.0, 22.0, 8.0],
            vec![100.0, 95.0, 85.0, 70.0, 50.0, 25.0, 10.0],
            vec![90.0, 88.0, 80.0, 65.0, 45.0, 22.0, 8.0],
        ];
        ldt
    }

    #[test]
    fn test_cartesian_diagram_generation() {
        let ldt = create_test_ldt();
        let diagram = CartesianDiagram::from_eulumdat(&ldt, 500.0, 380.0, 8);

        // Should have curves for each C-plane
        assert_eq!(diagram.curves.len(), 4);

        // Each curve should have points for each gamma angle
        for curve in &diagram.curves {
            assert_eq!(curve.points.len(), ldt.g_angles.len());
        }

        // Should have tick values
        assert!(!diagram.x_ticks.is_empty());
        assert!(!diagram.y_ticks.is_empty());
    }

    #[test]
    fn test_cartesian_curve_to_svg() {
        let ldt = create_test_ldt();
        let diagram = CartesianDiagram::from_eulumdat(&ldt, 500.0, 380.0, 8);

        let path = diagram.curves[0].to_svg_path();
        assert!(path.starts_with("M "));
        assert!(!path.ends_with(" Z")); // Cartesian curves are open paths
    }

    #[test]
    fn test_max_curves_limit() {
        let ldt = create_test_ldt();
        let diagram = CartesianDiagram::from_eulumdat(&ldt, 500.0, 380.0, 2);

        // Should only have 2 curves despite 4 C-planes
        assert_eq!(diagram.curves.len(), 2);
    }

    #[test]
    fn test_nice_step() {
        assert!((DiagramScale::nice_step(100.0, 5) - 20.0).abs() < 0.01);
        assert!((DiagramScale::nice_step(47.0, 5) - 10.0).abs() < 0.01);
        assert!((DiagramScale::nice_step(1000.0, 5) - 200.0).abs() < 0.01);
    }

    /// The top tick is at or above the peak, so no curve runs above the plot.
    #[test]
    fn top_tick_covers_the_peak() {
        let mut ldt = Eulumdat::new();
        ldt.symmetry = crate::Symmetry::VerticalAxis;
        ldt.c_angles = vec![0.0];
        ldt.g_angles = vec![0.0, 30.0, 60.0, 90.0];
        ldt.intensities = vec![vec![8.25, 8.25, 8.0, 0.0]];
        let d = CartesianDiagram::from_eulumdat(&ldt, 500.0, 380.0, 8);
        assert!(*d.y_ticks.last().unwrap() >= 8.25, "{:?}", d.y_ticks);
        assert_eq!(d.y_ticks, vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
    }

    /// A file symmetric about C90-C270 stores the rows C90…C270: the first
    /// curve is C90 and is labelled so (it was labelled "C0"); the principal
    /// planes are C0, C90, C270 (C180 = C0), each as `sample` gives it.
    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn stored_rows_and_principal_planes() {
        let mut ldt = Eulumdat::default();
        ldt.symmetry = Symmetry::PlaneC90C270;
        ldt.c_angles = (0..24).map(|k| k as f64 * 15.0).collect();
        ldt.g_angles = vec![0.0, 30.0, 60.0, 90.0];
        // rows C90, C105, …, C270: the value at γ 60 is the C-angle itself
        ldt.intensities = (0..13)
            .map(|k| {
                let c = 90.0 + 15.0 * k as f64;
                vec![100.0, 100.0, c, 0.0]
            })
            .collect();
        let d = CartesianDiagram::from_eulumdat(&ldt, 500.0, 300.0, 4);
        assert_eq!(d.curves[0].label, "C90°");
        assert_eq!(d.curves[0].c_angle, 90.0);
        assert_eq!(d.curves[3].label, "C135°");
        assert_eq!(d.curves[0].points[2].intensity, 90.0);

        let planes = CartesianDiagram::principal_planes(&ldt);
        assert_eq!(planes, [0.0, 90.0, 270.0]);
        let p = CartesianDiagram::from_eulumdat_planes(&ldt, &planes, 500.0, 300.0);
        let labels: Vec<&str> = p.curves.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["C0°", "C90°", "C270°"]);
        for c in &p.curves {
            for pt in &c.points {
                assert_eq!(pt.intensity, ldt.sample(c.c_angle, pt.gamma));
            }
        }
        // C0 mirrors C180 under this symmetry
        assert_eq!(p.curves[0].points[2].intensity, 180.0);
        // one plane: the same values (its own y scale)
        let one = CartesianDiagram::from_eulumdat_for_plane(&ldt, 90.0, 500.0, 300.0);
        assert_eq!(one.curves.len(), 1);
        let values = |c: &CartesianCurve| c.points.iter().map(|p| p.intensity).collect::<Vec<_>>();
        assert_eq!(values(&one.curves[0]), values(&p.curves[1]));
        assert_eq!(one.scale.max_intensity, 100.0);
    }
}
