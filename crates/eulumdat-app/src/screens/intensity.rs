//! The luminous intensity table of a luminaire: a row per γ angle, a column
//! per C-plane the file stores, every value a cell to edit (cd/klm).
//!
//! By itself it shows the app's luminaire ([`crate::app::AppCtx`]) and a
//! changed value changes that; without one (and when a link names it) a
//! sample. As a fragment in the web editor's Data tab the editor brings the
//! luminaire and takes it back when a value was changed.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::{Eulumdat, SymmetryHandler};

use crate::ui::{fill, Column, Cx, Effect, Env, LinkPairs, Row, Screen, Ui};

/// The table's state: the luminaire. A changed value makes it another
/// (`Arc::make_mut`), which is how a host notices.
#[derive(Clone, Default)]
pub struct IntensityTable {
    pub ldt: Option<Arc<Eulumdat>>,
    /// Inside the editor's tab, which has the title.
    pub hosted: bool,
    /// The luminaire shown is the app's: a changed value changes that.
    from_app: bool,
    /// A link asked for a sample: the app's luminaire is not looked at.
    sample: bool,
}

/// A whole number without decimals, else one decimal (angles such as 47.5,
/// intensities as files carry them).
fn short(ui: &Ui<'_, IntensityTable>, v: f64) -> String {
    ui.num(v, usize::from((v - v.round()).abs() >= 0.001))
}

/// The same for text that is copied: always a decimal point.
fn plain(v: f64) -> String {
    if (v - v.round()).abs() < 0.001 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// The luminaire with every plane written out: 24 C-planes of 15°, 73 γ
/// angles of 2.5° (what a full measurement file holds).
fn full_table(ldt: &Eulumdat) -> Eulumdat {
    let mut full = ldt.clone();
    full.symmetry = eulumdat::Symmetry::None;
    full.c_angles = (0..24).map(|i| f64::from(i) * 15.0).collect();
    full.g_angles = (0..73).map(|i| f64::from(i) * 2.5).collect();
    full.num_c_planes = 24;
    full.c_plane_distance = 15.0;
    full.num_g_planes = 73;
    full.g_plane_distance = 2.5;
    full.intensities = full
        .c_angles
        .iter()
        .map(|c| full.g_angles.iter().map(|g| ldt.sample(*c, *g)).collect())
        .collect();
    full
}

impl IntensityTable {
    /// The table as the editor hosts it.
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// The C-planes of the rows the file stores (a symmetric file stores a
    /// part of them).
    fn planes(ldt: &Eulumdat) -> Vec<f64> {
        let stored = SymmetryHandler::stored_c_angles(ldt);
        (0..ldt.intensities.len())
            .map(|i| {
                stored
                    .get(i)
                    .or_else(|| ldt.c_angles.get(i))
                    .copied()
                    .unwrap_or(0.0)
            })
            .collect()
    }

    /// The table as text with tabs, to paste into a spreadsheet.
    pub fn as_text(&self) -> String {
        let Some(ldt) = &self.ldt else {
            return String::new();
        };
        let mut text = String::from("γ\\C");
        for c in Self::planes(ldt) {
            text.push('\t');
            text.push_str(&plain(c));
        }
        text.push('\n');
        for (g, angle) in ldt.g_angles.iter().enumerate() {
            text.push_str(&plain(*angle));
            for plane in &ldt.intensities {
                text.push('\t');
                if let Some(v) = plane.get(g) {
                    text.push_str(&plain(*v));
                }
            }
            text.push('\n');
        }
        text
    }

    /// The value at C-plane `c`, γ angle `g` is now `value` (cd/klm).
    fn set(&mut self, c: usize, g: usize, value: f64) {
        let Some(ldt) = &mut self.ldt else {
            return;
        };
        let known = ldt.intensities.get(c).and_then(|p| p.get(g)).copied();
        if known.is_some_and(|now| now != value) {
            Arc::make_mut(ldt).intensities[c][g] = value;
        }
    }
}

impl Screen for IntensityTable {
    const ROUTE: &'static str = "intensity-table";

    /// By itself: the app's luminaire; without one, or when the link names
    /// it, a sample (`sample=road` for one with many planes, `sample=full`
    /// for a table as large as they come: 24 planes of 73 angles).
    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let named = link.iter().find(|(k, _)| k == "sample");
        let sample = named.map_or("", |(_, v)| v.as_str());
        let wanted = match sample {
            "road" => "Road luminaire",
            "batwing" => "Batwing",
            _ => "Fluorescent",
        };
        let ldt = eulumdat_scene::viewer::SAMPLES
            .iter()
            .find(|s| s.name == wanted)
            .and_then(|s| Eulumdat::parse(s.content).ok())
            .map(|ldt| {
                if sample == "full" {
                    full_table(&ldt)
                } else {
                    ldt
                }
            })
            .map(Arc::new);
        Self {
            ldt,
            hosted: false,
            from_app: false,
            sample: named.is_some(),
        }
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if self.hosted || self.sample {
            return;
        }
        // the app's luminaire, once it has one
        if let Some(ldt) = cx.env.app.ldt().0 {
            if !self
                .ldt
                .as_ref()
                .is_some_and(|mine| Arc::ptr_eq(mine, &ldt))
            {
                self.ldt = Some(ldt);
            }
            self.from_app = true;
        }
    }

    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let locale = ui.locale();
        let l = &locale.ui;
        let ldt = self
            .ldt
            .as_ref()
            .filter(|l| !l.intensities.is_empty() && !l.g_angles.is_empty());
        let Some(ldt) = ldt else {
            ui.hint(&l.data_table.no_data).id("none");
            return;
        };
        let planes = Self::planes(ldt);
        if !self.hosted {
            ui.screen().title(&l.intensity.title);
        }
        ui.row(|ui| {
            if !self.hosted {
                ui.hint(fill(
                    &l.intensity.table_info,
                    &[
                        ("{c_planes}", ldt.c_angles.len().to_string()),
                        ("{g_angles}", ldt.g_angles.len().to_string()),
                    ],
                ))
                .id("info");
            }
            ui.button("copy", &l.data_table.copy_to_clipboard).on_press(
                |m, cx: &mut Cx<'_, Self>| cx.effect(Effect::CopyText { text: m.as_text() }),
            );
        })
        .wrap()
        .id("bar");
        let mut columns = vec![Column::new("g", "γ \\ C")];
        columns.extend(planes.iter().enumerate().map(|(i, c)| {
            Column::new(format!("c{i}"), short(ui, *c))
                .numeric()
                .editable()
        }));
        let rows = ldt
            .g_angles
            .iter()
            .enumerate()
            .map(|(g, angle)| {
                let mut cells = Vec::with_capacity(planes.len() + 1);
                cells.push(short(ui, *angle));
                cells.extend(
                    ldt.intensities
                        .iter()
                        .map(|plane| plane.get(g).map_or(String::new(), |v| short(ui, *v))),
                );
                Row::new(format!("g{g}"), cells)
            })
            .collect();
        ui.table("values", columns, rows)
            .hook("intensity-values")
            .fact("planes", planes.len())
            .fact("angles", ldt.g_angles.len())
            .on_cell(|m, row, column, value, cx| {
                let index = |key: &str, letter: char| {
                    key.strip_prefix(letter)
                        .and_then(|i| i.parse::<usize>().ok())
                };
                let (Some(g), Some(c)) = (index(row, 'g'), index(column, 'c')) else {
                    return;
                };
                // an intensity is a number, and not below zero
                let Some(v) = value.as_f64().filter(|v| *v >= 0.0) else {
                    return;
                };
                if m.from_app {
                    // the app's luminaire: every tool sees the new value
                    cx.env.app.edit_ldt(|ldt| {
                        if let Some(cell) = ldt.intensities.get_mut(c).and_then(|p| p.get_mut(g)) {
                            *cell = v;
                        }
                    });
                } else {
                    m.set(c, g, v);
                }
            });
    }
}

#[cfg(test)]
mod tests;
