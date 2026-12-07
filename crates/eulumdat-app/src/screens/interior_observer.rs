//! The observer comparison of an interior design: what the installation
//! means when its light is rated with the CIE 10° observer V10(λ) instead
//! of the normative 2° observer (gross and net scenarios, the
//! flux-equivalent count, the smallest whole layout, the dimming fraction,
//! the change of the consumption). The arithmetic and the wording are
//! [`crate::observer`]; compliance stays on V(λ).
//!
//! A fragment. Inside the Interior designer it is the panel under the
//! results: the designer brings the luminaire, the room and its design, and
//! keeps the panel's settings in its own link. By itself it designs the
//! room of a link (the Interior designer's keys) with the app's luminaire.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::zonal::{Room, RoomParams, ZonalResult};
use eulumdat::{CuTable, Eulumdat};
use eulumdat_spectrum::observer::{NetReference, Observer};
use eulumdat_spectrum::spd::Spd;

use crate::observer::{interior_comparison, luminaire_spectrum, InteriorComparison, DOI_URL};
use crate::ui::{key_of, Column, Cx, Effect, Env, LinkPairs, Opt, Row, Screen, Ui};

/// The annual operating time and the required U₀ a comparison starts with.
pub const DEFAULT_HOURS: f64 = 2250.0;
pub const DEFAULT_U0: f64 = 0.60;

#[derive(Clone, Default)]
struct Computed {
    /// What the comparison was made for.
    key: u64,
    cmp: Option<Arc<InteriorComparison>>,
    /// By itself: the luminaire the room was designed with.
    designed_for: usize,
}

/// The panel's state.
#[derive(Clone)]
pub struct InteriorObserver {
    /// Inside the Interior designer: it brings the design ([`Self::show`]).
    pub hosted: bool,
    /// The luminaire, the room and its design.
    pub ldt: Option<Arc<Eulumdat>>,
    pub room: Option<Room>,
    pub design: Option<Arc<ZonalResult>>,
    // ---- the user's
    /// Annual operating time (h/yr).
    pub hours: f64,
    /// The reference source of the net scenario.
    pub reference: NetReference,
    /// U₀ required of the whole-luminaire layouts.
    pub u0: f64,
    /// The comparison goes into the host's report.
    pub include: bool,
    pub open: bool,
    /// By itself: the room (the Interior designer's link).
    params: RoomParams,
    /// Counts the designs shown (a key of the comparison).
    shown: u64,
    /// The app's luminaire's spectrum (`Some(cct)`: synthesized from its
    /// colour temperature) and the document it is of.
    spectrum: Option<(Arc<Spd>, Option<f64>)>,
    spectrum_of: usize,
    observer: Observer,
    computed: Computed,
}

impl Default for InteriorObserver {
    fn default() -> Self {
        Self {
            hosted: false,
            ldt: None,
            room: None,
            design: None,
            hours: DEFAULT_HOURS,
            reference: NetReference::default(),
            u0: DEFAULT_U0,
            include: false,
            open: true,
            params: RoomParams::of_preset(eulumdat::zonal::RoomPreset::Classroom),
            shown: 0,
            spectrum: None,
            spectrum_of: 0,
            observer: Observer::V2,
            computed: Computed::default(),
        }
    }
}

impl InteriorObserver {
    /// The panel of a host that brings the design; closed until opened.
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            open: false,
            ..Self::default()
        }
    }

    /// The design to compare (a host's).
    pub fn show(&mut self, ldt: Arc<Eulumdat>, room: Room, design: Arc<ZonalResult>) {
        self.ldt = Some(ldt);
        self.room = Some(room);
        self.design = Some(design);
        self.shown += 1;
    }

    /// The comparison, while the panel is open or goes into the report.
    pub fn comparison(&self) -> Option<&InteriorComparison> {
        self.computed.cmp.as_deref()
    }

    /// The settings as link keys (`obsh`, `obsref`, `obsu0` when they are
    /// not the usual ones, `obs=1` while open), after the app's observer
    /// (`observer=v10` when it is not the 2° one: a link that opens the
    /// design opens with it).
    pub fn setting_pairs(&self) -> LinkPairs {
        let mut pairs = Vec::new();
        if self.observer != Observer::V2 {
            pairs.push(("observer".to_string(), self.observer.id().to_string()));
        }
        if self.hours != DEFAULT_HOURS {
            pairs.push(("obsh".to_string(), format!("{:.0}", self.hours)));
        }
        if self.reference != NetReference::default() {
            pairs.push(("obsref".to_string(), self.reference.id().to_string()));
        }
        if (self.u0 - DEFAULT_U0).abs() > 1e-9 {
            pairs.push(("obsu0".to_string(), format!("{:.2}", self.u0)));
        }
        if self.open {
            pairs.push(("obs".to_string(), "1".to_string()));
        }
        pairs
    }

    /// The settings a link carries.
    pub fn take_settings(&mut self, link: &LinkPairs) {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        if let Some(hours) = get("obsh").and_then(|v| v.parse::<f64>().ok()) {
            self.hours = hours.clamp(1.0, 8760.0);
        }
        if let Some(reference) = get("obsref").and_then(NetReference::from_id) {
            self.reference = reference;
        }
        if let Some(u0) = get("obsu0").and_then(|v| v.parse::<f64>().ok()) {
            self.u0 = u0.clamp(0.0, 1.0);
        }
        if let Some(open) = get("obs") {
            self.open = open == "1";
        }
    }

    fn compute(&mut self, env: &Env) {
        if !(self.open || self.include) {
            return;
        }
        let key = key_of(&(
            self.shown,
            self.spectrum_of,
            self.hours.to_bits(),
            self.reference.id(),
            self.u0.to_bits(),
            &env.lang,
        )) | 1;
        if key == self.computed.key {
            return;
        }
        self.computed.key = key;
        self.computed.cmp = match (&self.ldt, &self.room, &self.design, &self.spectrum) {
            (Some(ldt), Some(room), Some(design), Some((spd, synthesized))) => interior_comparison(
                ldt,
                room,
                design,
                spd,
                *synthesized,
                self.hours,
                self.reference,
                self.u0,
                &env.locale.ui.observer,
            )
            .map(Arc::new),
            _ => None,
        };
    }
}

impl Screen for InteriorObserver {
    const ROUTE: &'static str = "interior-observer";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let query: Vec<String> = link.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut panel = Self {
            params: RoomParams::from_query(&query.join("&")),
            ..Self::default()
        };
        panel.take_settings(link);
        panel
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        let (luminaire, observer) = cx.env.app.read(|app| (app.luminaire.clone(), app.observer));
        self.observer = observer;
        // the spectrum is the app's luminaire's
        match &luminaire {
            Some(l) => {
                let of = Arc::as_ptr(&l.doc) as usize;
                if of != self.spectrum_of {
                    self.spectrum =
                        luminaire_spectrum(&l.doc).map(|(spd, cct)| (Arc::new(spd), cct));
                    self.spectrum_of = of;
                }
            }
            None => {
                self.spectrum = None;
                self.spectrum_of = 0;
            }
        }
        // by itself: the link's room, lit by the app's luminaire
        if !self.hosted {
            match &luminaire {
                Some(l) => {
                    let of = Arc::as_ptr(&l.ldt) as usize;
                    if of != self.computed.designed_for {
                        let cu = CuTable::calculate(&l.ldt);
                        let design = self.params.compute(&l.ldt, &cu, false);
                        self.show(l.ldt.clone(), self.params.room(), Arc::new(design));
                        self.computed.designed_for = of;
                    }
                }
                None => {
                    self.design = None;
                    self.computed.designed_for = 0;
                    self.shown += 1;
                }
            }
        }
        self.compute(cx.env);
    }

    fn link(&self) -> LinkPairs {
        // (a host keeps the settings in its own link)
        if self.hosted {
            return Vec::new();
        }
        let mut pairs: LinkPairs = self
            .params
            .to_query()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        pairs.extend(self.setting_pairs());
        pairs
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let t = &ui.locale().ui.observer;
        if !self.hosted {
            ui.screen().title(&t.panel_title);
        }
        ui.section("observer", &t.panel_title, |ui| {
            // (folded: nothing to draw, and nothing to send when the design
            // changes)
            if !self.open {
                return;
            }
            // the comparison always names the paper it follows
            ui.button("method", &t.method)
                .link()
                .hook("observer-citation")
                .on_press(|_, cx| {
                    cx.effect(Effect::OpenUrl {
                        url: DOI_URL.to_string(),
                    })
                });
            let cmp = self.comparison();
            // under the 10° setting the illuminance is shown for it too;
            // the compliance marks of the design stay on the 2° observer
            if let (true, Some(c)) = (self.observer != Observer::V2, cmp) {
                ui.label(format!(
                    "{} · {}",
                    t.em10
                        .replace("{e}", &format!("{:.0}", c.achieved_lux * c.ratio)),
                    t.compliance_note
                ))
                .id("em10")
                .hook("observer-em10");
            }
            ui.grid(230.0, |ui| {
                ui.number("hours", &t.hours, self.hours)
                    .range(1.0..=8760.0)
                    .step(50.0)
                    .decimals(0)
                    .on_change(|m, hours, _| m.hours = hours);
                ui.choice(
                    "reference",
                    &t.reference,
                    self.reference.id(),
                    vec![
                        Opt::new(NetReference::IlluminantA.id(), &t.ref_a),
                        Opt::new(NetReference::Fluorescent.id(), &t.ref_fl),
                        Opt::new(NetReference::None.id(), &t.ref_none),
                    ],
                )
                .on_change(|m, id, _| {
                    if let Some(reference) = NetReference::from_id(id) {
                        m.reference = reference;
                    }
                });
                ui.number("u0", &t.u0_req, self.u0)
                    .range(0.0..=1.0)
                    .step(0.05)
                    .decimals(2)
                    .on_change(|m, u0, _| m.u0 = u0);
                if self.hosted {
                    ui.toggle("include", &t.report_include, self.include)
                        .on_change(|m, on, _| m.include = on);
                }
            })
            .id("settings");
            let Some(c) = cmp else {
                ui.hint(&t.no_spectrum).id("none");
                return;
            };
            if let Some(cct) = c.synthesized_cct {
                ui.hint(t.synthesized.replace("{cct}", &format!("{cct:.0}")))
                    .id("synthesized");
            }
            ui.label(c.baseline_text(t)).id("baseline");
            ui.hint(c.em10_text(t)).id("ratio");
            let columns = vec![
                Column::new("scenario", &t.col_scenario),
                Column::new("delta", &t.col_delta).end(),
                Column::new("equivalent", &t.col_equiv).end(),
                Column::new("layout", &t.col_layout),
                Column::new("dimming", &t.col_dim).end(),
                Column::new("aecld", &t.col_aecld).end(),
            ];
            let keys = ["gross", "net"];
            let rows = c
                .rows
                .iter()
                .enumerate()
                .map(|(i, row)| {
                    let mut cells = vec![row.label.clone()];
                    cells.extend(row.cells(c, t));
                    Row::new(keys.get(i).copied().unwrap_or("more"), cells)
                })
                .collect();
            let mut table = ui.table("scenarios", columns, rows);
            for (key, row) in keys.iter().zip(&c.rows) {
                table = table
                    .fact(&format!("delta-{key}"), format!("{:.4}", row.delta_phi))
                    .fact(&format!("daecld-{key}"), format!("{:.4}", row.delta_aecld));
            }
            table.hook("observer-table");
            if let Some(note) = c.u0_note(t) {
                ui.hint(note).id("u0_note").hook("observer-u0-note");
            }
            for (id, note) in [
                ("equiv_note", &t.equiv_note),
                ("dim_note", &t.dim_note),
                ("bounds", &t.bounds),
                ("calc_note", &t.calc_note),
                ("compliance_note", &t.compliance_note),
            ] {
                ui.hint(note).id(id);
            }
        })
        .collapsible()
        .open(self.open)
        .on_open(|m, open, _| m.open = open)
        .hook("observer-panel");
    }
}

#[cfg(test)]
mod tests;
