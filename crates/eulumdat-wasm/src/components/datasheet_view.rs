//! "Data" in the chart dialog: the luminaire data a datasheet PDF states,
//! read from its text by `eulumdat_digitize::datasheet` (deterministic: the
//! units and labels decide). Values are grouped by field; the best ranked
//! candidate of each field is chosen, a click on another chooses it and
//! shows where it stands on its page. The chosen values fill the light
//! distribution (name, manufacturer, flux, power, CCT, CRI, dimensions,
//! article) and the spectrum (name, manufacturer).

use crate::i18n::use_locale;
use eulumdat_digitize::chart::Rect;
use eulumdat_digitize::datasheet::{Fact, Field, INFO};
use leptos::prelude::*;
use std::collections::BTreeMap;

/// The field's name in the UI language.
pub fn field_name(t: &eulumdat_i18n::UiDigitize, f: Field) -> String {
    match f {
        Field::ProductName => &t.field_name,
        Field::Manufacturer => &t.field_manufacturer,
        Field::ArticleNumber => &t.field_article,
        Field::LuminousFlux => &t.field_flux,
        Field::Power => &t.field_power,
        Field::Efficacy => &t.field_efficacy,
        Field::Cct => &t.field_cct,
        Field::Cri => &t.field_cri,
        Field::BeamAngle => &t.field_beam,
        Field::Length => &t.field_length,
        Field::Width => &t.field_width,
        Field::Height => &t.field_height,
        Field::Diameter => &t.field_diameter,
        Field::Weight => &t.field_weight,
        Field::IpCode => &t.field_ip,
        Field::IkCode => &t.field_ik,
        Field::ProtectionClass => &t.field_class,
        Field::Voltage => &t.field_voltage,
        Field::Lifetime => &t.field_lifetime,
        Field::Ugr => &t.field_ugr,
        Field::LampBase => &t.field_base,
        Field::LampCount => &t.field_lamps,
        Field::SpecialCri(n) => return t.field_ri.replace("{n}", &n.to_string()),
        Field::Rf => &t.field_rf,
        Field::Rg => &t.field_rg,
        Field::ChromaticityX => &t.field_x,
        Field::ChromaticityY => &t.field_y,
        Field::Duv => &t.field_duv,
        Field::PeakWavelength => &t.field_peak,
        Field::DominantWavelength => &t.field_dominant,
        Field::Fwhm => &t.field_fwhm,
        Field::SpRatio => &t.field_sp,
        Field::RadiantFlux => &t.field_radiant,
        Field::Current => &t.field_current,
        Field::PowerFactor => &t.field_pf,
    }
    .clone()
}

/// The first candidate of each field (the extractor ranks them).
pub fn default_choice(facts: &[Fact]) -> BTreeMap<Field, usize> {
    let mut out = BTreeMap::new();
    for (i, f) in facts.iter().enumerate() {
        out.entry(f.field).or_insert(i);
    }
    out
}

/// What the chosen values give the LDT beyond name, manufacturer, flux
/// and power.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LdtExtras {
    pub cct: Option<f64>,
    pub cri: Option<f64>,
    /// length, width, height in mm (a round luminaire: diameter, 0, height)
    pub dims_mm: Option<[f64; 3]>,
    pub article: Option<String>,
}

/// The chosen value of a field.
pub fn chosen<'a>(
    facts: &'a [Fact],
    choice: &BTreeMap<Field, usize>,
    f: Field,
) -> Option<&'a Fact> {
    choice.get(&f).and_then(|i| facts.get(*i))
}

/// The extras of a choice.
pub fn extras(facts: &[Fact], choice: &BTreeMap<Field, usize>) -> LdtExtras {
    let num = |f: Field| chosen(facts, choice, f).and_then(|x| x.value.number());
    let dims = match (num(Field::Diameter), num(Field::Length), num(Field::Width)) {
        (Some(d), _, _) => Some([d, 0.0, num(Field::Height).unwrap_or(0.0)]),
        (None, Some(l), w) => Some([l, w.unwrap_or(0.0), num(Field::Height).unwrap_or(0.0)]),
        _ => None,
    };
    LdtExtras {
        cct: num(Field::Cct),
        cri: num(Field::Cri),
        dims_mm: dims,
        article: chosen(facts, choice, Field::ArticleNumber).map(|x| x.value.text()),
    }
}

/// The list of fields and their candidates, and the two "use" actions.
#[component]
pub fn DatasheetPanel(
    facts: Signal<Vec<Fact>>,
    choice: RwSignal<BTreeMap<Field, usize>>,
    /// Pages read.
    pages: Signal<usize>,
    /// Show a value where it stands: (page, box).
    on_show: Callback<(usize, Rect)>,
    on_use_ldc: Callback<()>,
    on_use_spectrum: Callback<()>,
) -> impl IntoView {
    let locale = use_locale();
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    move || {
        let t = locale.get().ui.digitize.clone();
        let all = facts.get();
        if all.is_empty() {
            return view! { <p class="chart-import-data-none" style=muted>{t.data_none.clone()}</p> }
                .into_any();
        }
        // fields in the extractor's order, each with its candidates
        let mut groups: Vec<(Field, Vec<usize>)> = Vec::new();
        for (i, f) in all.iter().enumerate() {
            match groups.last_mut() {
                Some((g, v)) if *g == f.field => v.push(i),
                _ => groups.push((f.field, vec![i])),
            }
        }
        let found = t
            .data_found
            .replace("{n}", &all.len().to_string())
            .replace("{pages}", &pages.get().to_string());
        let rows = groups
            .into_iter()
            .map(|(field, idx)| {
                let name = field_name(&t, field);
                let buttons = idx
                    .into_iter()
                    .map(|i| {
                        let f = all[i].clone();
                        let unit = field.unit();
                        let label = if unit.is_empty() {
                            f.value.text()
                        } else {
                            format!("{} {unit}", f.value.text())
                        };
                        let title = format!(
                            "{}{}« {} » · p. {}",
                            f.context,
                            if f.context.is_empty() { "" } else { " · " },
                            f.source,
                            f.page + 1
                        );
                        let context = (!f.context.is_empty() && f.context != INFO).then(|| f.context.clone());
                        let (page, rect, from_info) = (f.page, f.rect, f.context == INFO);
                        view! {
                            <button class="chart-import-data-value" data-field=field.key() data-value=f.value.text()
                                title=title
                                style=move || format!(
                                    "display: inline-flex; flex-direction: column; align-items: flex-start; padding: 2px 8px; border-radius: 5px; cursor: pointer; font-size: 0.82rem; text-align: left; background: var(--surface, transparent); color: var(--text, inherit); border: {};",
                                    if choice.get().get(&field) == Some(&i) { "2px solid var(--accent, #2563eb)" } else { "1px solid var(--border, #30363d)" })
                                on:click=move |_| {
                                    choice.update(|c| { c.insert(field, i); });
                                    if !from_info {
                                        on_show.run((page, rect));
                                    }
                                }>
                                <span style="font-weight: 600;">{label}</span>
                                {context.map(|c| view! { <span style="font-size: 0.72rem; opacity: 0.75;">{c}</span> })}
                            </button>
                        }
                    })
                    .collect_view();
                view! {
                    <div class="chart-import-data-field" data-field=field.key()
                        style="display: grid; grid-template-columns: 9.5em 1fr; gap: 6px; align-items: start; padding: 3px 0; border-bottom: 1px solid var(--border, #30363d);">
                        <span style="font-size: 0.85rem; padding-top: 3px;">{name}</span>
                        <div style="display: flex; gap: 4px; flex-wrap: wrap;">{buttons}</div>
                    </div>
                }
            })
            .collect_view();
        view! {
            <div class="chart-import-data" style="display: flex; flex-direction: column; gap: 6px;">
                <p style=format!("{muted} margin: 0;")>{t.data_hint.clone()}</p>
                <p class="chart-import-data-count" style=format!("{muted} margin: 0;")>{found}</p>
                <div style="max-height: 52vh; overflow-y: auto;">{rows}</div>
                <p style=format!("{muted} margin: 0;")>{t.data_note.clone()}</p>
                <div class="modal-actions" style="flex-wrap: wrap; justify-content: flex-start; gap: 6px;">
                    <button class="btn btn-primary chart-import-data-use-ldc" on:click=move |_| on_use_ldc.run(())>{t.data_use_ldc.clone()}</button>
                    <button class="btn btn-secondary chart-import-data-use-spectrum" on:click=move |_| on_use_spectrum.run(())>{t.data_use_spectrum.clone()}</button>
                </div>
            </div>
        }
        .into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eulumdat_digitize::datasheet::Value;

    fn fact(field: Field, value: Value) -> Fact {
        Fact {
            field,
            value,
            source: String::new(),
            context: String::new(),
            page: 0,
            rect: Rect::new((0.0, 0.0), (1.0, 1.0)),
            labelled: true,
        }
    }

    /// The first candidate of each field is chosen; a diameter makes the
    /// luminaire round (width 0).
    #[test]
    fn choice_and_extras() {
        let facts = vec![
            fact(Field::Cct, Value::Number(3000.0)),
            fact(Field::Cct, Value::Number(4000.0)),
            fact(Field::Cri, Value::Number(90.0)),
            fact(Field::Diameter, Value::Number(120.0)),
            fact(Field::Height, Value::Number(80.0)),
        ];
        let c = default_choice(&facts);
        assert_eq!(c.get(&Field::Cct), Some(&0));
        let e = extras(&facts, &c);
        assert_eq!(e.cct, Some(3000.0));
        assert_eq!(e.cri, Some(90.0));
        assert_eq!(e.dims_mm, Some([120.0, 0.0, 80.0]));
        let mut c2 = c.clone();
        c2.insert(Field::Cct, 1);
        assert_eq!(extras(&facts, &c2).cct, Some(4000.0));
    }
}
