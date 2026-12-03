//! The Demo project's luminaires: the app's own samples
//! ([`SAMPLES`](crate::screens::luminaire::SAMPLES)), and with the feature
//! `templates` (the native apps) every template the web editor's Demo
//! project shows, read from `eulumdat-wasm-templates` (the vendor templates
//! stay on the deployed web). Grouped by kind for menus; the samples first
//! in each group, then the web's order.

use std::sync::OnceLock;

use eulumdat_i18n::UiAppBar;

use crate::app::Luminaire;
use crate::screens::luminaire::SAMPLES;
use crate::ui::Opt;

/// What kind of file a Demo luminaire is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// EULUMDAT and IES light distributions.
    Luminaires,
    /// IES TM-33 / ATLA documents (spectra, grow lights, lamps).
    Documents,
    /// TM-32-24 documents with BIM data.
    Bim,
    /// The symmetry and type test files.
    Tests,
}

impl Group {
    /// The group a file belongs to (by its id and file name).
    pub fn of(id: &str, file: &str) -> Self {
        let lower = file.to_ascii_lowercase();
        let test = id.len() == 5
            && id.chars().enumerate().all(|(i, c)| {
                if i % 2 == 1 {
                    c == '-'
                } else {
                    c.is_ascii_digit()
                }
            });
        if test {
            Self::Tests
        } else if id.starts_with("tm-32-24") {
            Self::Bim
        } else if lower.ends_with(".xml") || lower.ends_with(".json") {
            Self::Documents
        } else {
            Self::Luminaires
        }
    }

    /// Its heading.
    pub fn title(self, t: &UiAppBar) -> &str {
        match self {
            Self::Luminaires => &t.demo_luminaires,
            Self::Documents => &t.demo_documents,
            Self::Bim => &t.demo_bim,
            Self::Tests => &t.demo_tests,
        }
    }
}

/// A luminaire of the Demo project.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Its id in links (`sample=…`): the web's template id.
    pub id: &'static str,
    pub title: &'static str,
    /// Its file name: the ending says how to read it.
    pub file: &'static str,
    pub text: &'static str,
    pub group: Group,
}

impl Sample {
    /// The luminaire it is (`None` when the file cannot be read).
    pub fn luminaire(&self) -> Option<Luminaire> {
        Luminaire::from_file(self.file, self.text.as_bytes()).ok()
    }
}

/// Every Demo luminaire, grouped (made once).
pub fn samples() -> &'static [Sample] {
    static ALL: OnceLock<Vec<Sample>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Sample> = SAMPLES
            .iter()
            .map(|(id, title, file, text)| Sample {
                id,
                title,
                file,
                text,
                group: Group::of(id, file),
            })
            .collect();
        #[cfg(feature = "templates")]
        for t in eulumdat_wasm_templates::TEMPLATES {
            if all.iter().any(|s| s.id == t.id) {
                continue;
            }
            if let Some(text) = eulumdat_wasm_templates::content(t.id) {
                all.push(Sample {
                    id: t.id,
                    title: t.name,
                    file: t.file,
                    text,
                    group: Group::of(t.id, t.file),
                });
            }
        }
        // (a stable sort: each group keeps its order)
        all.sort_by_key(|s| s.group);
        all
    })
}

/// The Demo luminaire with this id.
pub fn find(id: &str) -> Option<&'static Sample> {
    samples().iter().find(|s| s.id == id)
}

/// The Demo luminaire a luminaire was made from (by its file name).
pub fn of_file(name: &str) -> Option<&'static Sample> {
    samples().iter().find(|s| s.file == name)
}

/// The Demo luminaire with this id, read.
pub fn luminaire(id: &str) -> Option<Luminaire> {
    find(id)?.luminaire()
}

/// The Demo luminaires as options of a choice or menu, under their groups'
/// headings (`key` makes each option's key from the sample's id).
pub fn options(t: &UiAppBar, key: impl Fn(&str) -> String) -> Vec<Opt> {
    samples()
        .iter()
        .map(|s| Opt::new(key(s.id), s.title).group(s.group.title(t)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every Demo luminaire reads, ids and files are unique, the groups
    /// come in order and the app's own samples lead their groups.
    #[test]
    fn every_demo_luminaire_reads() {
        let all = samples();
        for s in all {
            let l = s
                .luminaire()
                .unwrap_or_else(|| panic!("{} does not read", s.id));
            assert!(!l.ldt.intensities.is_empty(), "{}", s.id);
            assert_eq!(all.iter().filter(|o| o.id == s.id).count(), 1, "{}", s.id);
            assert_eq!(
                all.iter().filter(|o| o.file == s.file).count(),
                1,
                "{}",
                s.file
            );
        }
        assert!(all.windows(2).all(|w| w[0].group <= w[1].group));
        assert_eq!(all[0].id, SAMPLES[0].0);
        if cfg!(feature = "templates") {
            // the web's Demo project (its vendor templates are the web's)
            assert_eq!(all.len(), eulumdat_wasm_templates_len());
            assert_eq!(find("0-2-1").map(|s| s.group), Some(Group::Tests));
            assert_eq!(
                find("tm-32-24-road-luminaire-bim").map(|s| s.group),
                Some(Group::Bim)
            );
            assert_eq!(
                find("atla-fluorescent-json").map(|s| s.group),
                Some(Group::Documents)
            );
        } else {
            assert_eq!(all.len(), SAMPLES.len());
        }
        assert_eq!(
            find("road-luminaire").map(|s| s.group),
            Some(Group::Luminaires)
        );
        assert!(of_file("road_luminaire.ldt").is_some());
    }

    #[cfg(feature = "templates")]
    fn eulumdat_wasm_templates_len() -> usize {
        eulumdat_wasm_templates::TEMPLATES.len()
    }

    #[cfg(not(feature = "templates"))]
    fn eulumdat_wasm_templates_len() -> usize {
        SAMPLES.len()
    }
}
