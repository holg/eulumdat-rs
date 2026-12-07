//! Validation: what is wrong or missing in the luminaire's data.
//!
//! The checks are the core's: the EULUMDAT / IES rules
//! (`eulumdat::validate`), and the document against the schemas it can be
//! saved in (ATLA S001, IES TM-33-23, TM-32-24 BIM). This screen lists what
//! they find, in the user's language.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::atla::validate::{validate_with_schema, ValidationSchema};
use eulumdat::atla::LuminaireOpticalData;
use eulumdat::Eulumdat;

use crate::ui::{Column, Cx, Env, LinkPairs, Row, Screen, Tone, Ui};

/// One finding: its code, what it says, how bad it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub code: String,
    pub message: String,
    pub error: bool,
}

/// How a schema's check came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Valid,
    /// Usable, with remarks.
    Warnings,
    /// Fields the schema asks for are missing.
    Missing,
    Invalid,
}

/// What the checks found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Findings {
    /// EULUMDAT / IES: errors first, then warnings.
    pub ldt: Vec<Finding>,
    pub s001_errors: usize,
    pub tm33: Vec<Finding>,
    pub tm32: Vec<Finding>,
}

impl Findings {
    pub fn of(ldt: &Eulumdat, env: &Env) -> Self {
        let warnings = eulumdat::validate_with_locale(ldt, &env.locale);
        let errors = eulumdat::validate_strict_with_locale(ldt, &env.locale)
            .err()
            .unwrap_or_default();
        let mut found: Vec<Finding> = errors
            .iter()
            .map(|e| Finding {
                code: e.code.to_string(),
                message: e.message.clone(),
                error: true,
            })
            .collect();
        found.extend(warnings.iter().map(|w| Finding {
            code: w.code.to_string(),
            message: w.message.clone(),
            error: false,
        }));
        let doc = LuminaireOpticalData::from_eulumdat(ldt);
        let s001 = validate_with_schema(&doc, ValidationSchema::AtlaS001);
        let tm33 = validate_with_schema(&doc, ValidationSchema::Tm3323);
        let tm32 = validate_with_schema(&doc, ValidationSchema::Tm3224);
        let of_tm32 = |code: &str| code.starts_with("TM32-");
        Self {
            ldt: found,
            s001_errors: s001.errors.len(),
            tm33: tm33
                .errors
                .iter()
                .map(|e| Finding {
                    code: e.code.clone(),
                    message: e.message.clone(),
                    error: true,
                })
                .collect(),
            tm32: tm32
                .errors
                .iter()
                .filter(|e| of_tm32(&e.code))
                .map(|e| (e.code.clone(), e.message.clone(), true))
                .chain(
                    tm32.warnings
                        .iter()
                        .filter(|w| of_tm32(&w.code))
                        .map(|w| (w.code.clone(), w.message.clone(), false)),
                )
                .map(|(code, message, error)| Finding {
                    code,
                    message,
                    error,
                })
                .collect(),
        }
    }

    pub fn s001(&self) -> Verdict {
        if self.s001_errors == 0 {
            Verdict::Valid
        } else {
            Verdict::Invalid
        }
    }

    pub fn tm33_verdict(&self) -> Verdict {
        if self.tm33.is_empty() {
            Verdict::Valid
        } else {
            Verdict::Missing
        }
    }

    pub fn tm32_verdict(&self) -> Verdict {
        if self.tm32.iter().any(|f| f.error) {
            Verdict::Invalid
        } else if !self.tm32.is_empty() {
            Verdict::Warnings
        } else if self.tm33.is_empty() {
            Verdict::Valid
        } else {
            // (BIM data rests on a valid TM-33 document)
            Verdict::Missing
        }
    }

    /// (errors, warnings) of the EULUMDAT / IES rules.
    pub fn counts(&self) -> (usize, usize) {
        let errors = self.ldt.iter().filter(|f| f.error).count();
        (errors, self.ldt.len() - errors)
    }
}

/// The screen's state.
#[derive(Clone, Default)]
pub struct Validation {
    ldt: Option<Arc<Eulumdat>>,
    /// The luminaire is the host's, not the app's.
    pub hosted: bool,
    /// What the checks found for the luminaire shown, in the language
    /// shown.
    found: Option<(String, Arc<Findings>)>,
}

impl Validation {
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// The luminaire to check (a host's; the app's comes by itself).
    pub fn show(&mut self, ldt: Option<Arc<Eulumdat>>) {
        let same = match (&self.ldt, &ldt) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.ldt = ldt;
            self.found = None;
        }
    }

    pub fn luminaire(&self) -> Option<&Arc<Eulumdat>> {
        self.ldt.as_ref()
    }

    pub fn findings(&self) -> Option<&Findings> {
        self.found.as_ref().map(|(_, f)| &**f)
    }
}

/// Findings as a table's rows: errors in the error tone, the rest as
/// warnings.
fn rows(found: &[Finding]) -> Vec<Row> {
    found
        .iter()
        .enumerate()
        .map(|(i, f)| {
            Row::new(format!("f{i}"), vec![f.code.clone(), f.message.clone()]).tone(if f.error {
                Tone::Error
            } else {
                Tone::Warning
            })
        })
        .collect()
}

impl Screen for Validation {
    const ROUTE: &'static str = "validation";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            self.show(cx.env.app.ldt().0);
        }
        // checked once per luminaire and language
        let lang = &cx.env.lang;
        if self.found.as_ref().is_none_or(|(l, _)| l != lang) {
            self.found = self
                .ldt
                .as_ref()
                .map(|ldt| (lang.clone(), Arc::new(Findings::of(ldt, cx.env))));
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let t = ui.locale();
        let v = &t.ui.validation_panel;
        if !self.hosted {
            ui.screen().title(&t.ui.tabs.validation);
        }
        let Some(found) = self.findings() else {
            ui.notice("empty", &t.goniosim.select_luminaire);
            return;
        };
        let errors = |n: usize| v.n_errors.replace("{0}", &n.to_string());
        let verdict = |verdict: Verdict| match verdict {
            Verdict::Valid => (format!("✓ {}", v.valid), Tone::Good),
            Verdict::Warnings => (format!("⚠ {}", v.warnings), Tone::Warning),
            Verdict::Missing => (format!("⚠ {}", v.missing_fields), Tone::Warning),
            Verdict::Invalid => (format!("✗ {}", v.invalid), Tone::Error),
        };
        ui.section("schemas", &v.schema_validation, |ui| {
            ui.grid(170.0, |ui| {
                let (text, tone) = verdict(found.s001());
                let card = ui.value("s001", "ATLA S001", text).card().tone(tone);
                if found.s001_errors > 0 {
                    card.detail(errors(found.s001_errors));
                }
                let (text, tone) = verdict(found.tm33_verdict());
                let card = ui.value("tm33", "TM-33-23", text).card().tone(tone);
                if !found.tm33.is_empty() {
                    card.detail(errors(found.tm33.len()));
                }
                let (mut text, tone) = verdict(found.tm32_verdict());
                // (nothing of its own is wrong: what is missing is TM-33's)
                if found.tm32.is_empty() && found.tm32_verdict() == Verdict::Missing {
                    text = format!("⚠ {}", v.see_tm33);
                }
                let card = ui.value("tm32", "TM-32-24 BIM", text).card().tone(tone);
                if !found.tm32.is_empty() {
                    let n = found.tm32.iter().filter(|f| f.error).count();
                    card.detail(
                        v.error_count
                            .replace("{errors}", &n.to_string())
                            .replace("{warnings}", &(found.tm32.len() - n).to_string()),
                    );
                }
            })
            .id("cards");
            let columns = || vec![Column::new("code", ""), Column::new("message", "")];
            if !found.tm33.is_empty() {
                ui.section("tm33_issues", &v.tm33_issues, |ui| {
                    ui.table("list", columns(), rows(&found.tm33));
                })
                .collapsible();
            }
            if !found.tm32.is_empty() {
                ui.section("tm32_issues", &v.tm32_issues, |ui| {
                    ui.table("list", columns(), rows(&found.tm32));
                })
                .collapsible();
            }
        });
        ui.section("ldt", &v.ldt_validation, |ui| {
            if found.ldt.is_empty() {
                ui.notice("passed", format!("✓ {}", v.all_passed))
                    .tone(Tone::Good);
                return;
            }
            ui.table(
                "list",
                vec![Column::new("code", ""), Column::new("message", "")],
                rows(&found.ldt),
            );
            let (errors, warnings) = found.counts();
            ui.hint(
                v.error_count
                    .replace("{errors}", &errors.to_string())
                    .replace("{warnings}", &warnings.to_string()),
            )
            .id("summary");
        })
        .fact("errors", found.counts().0)
        .fact("warnings", found.counts().1);
    }
}

#[cfg(test)]
mod tests;
