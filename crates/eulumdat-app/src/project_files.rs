//! A project complete, as one zip ("Export all files"): every luminaire,
//! sensor and document as the file it was added as, attached spectra beside
//! their luminaire, each luminaire also as a GLDF (gldf-rs), saved Light
//! scenes and floors as JSON, and the project file itself (which opens the
//! whole project again). Folders by kind; names made safe and unique.

use std::collections::HashSet;

use crate::project::{export_json, ItemKind, Project};

/// A name that is a file name on every system (no folders, no characters
/// Windows refuses).
pub fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let safe: String = last
        .chars()
        .map(|c| match c {
            ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let safe = safe.trim_matches(['.', ' ']).to_string();
    if safe.is_empty() {
        "file".into()
    } else {
        safe
    }
}

/// A project luminaire's file name: its name made safe, with the ending
/// its content shows when it has none.
pub fn luminaire_name(name: &str, content: &str) -> String {
    with_ending(&safe_name(name), content)
}

/// `name` with an ending: a luminaire without one gets the one its
/// content shows (`.ldt`, `.ies`, `.xml`).
fn with_ending(name: &str, content: &str) -> String {
    let lower = name.to_lowercase();
    let known = [".ldt", ".ies", ".xml", ".json"];
    if known.iter().any(|e| lower.ends_with(e)) {
        name.to_string()
    } else {
        format!("{name}.{}", crate::projects::sniff_ending(content))
    }
}

/// `folder/name`, numbered when the name is taken ("x (2).ldt").
fn unique(taken: &mut HashSet<String>, folder: &str, name: &str) -> String {
    let (stem, ending) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            format!("{folder}/{stem}{ending}")
        } else {
            format!("{folder}/{stem} ({n}){ending}")
        };
        if taken.insert(candidate.to_lowercase()) {
            return candidate;
        }
        n += 1;
    }
}

/// The project's files, as (path in the zip, bytes).
pub fn project_files(p: &Project) -> Vec<(String, Vec<u8>)> {
    let mut taken = HashSet::new();
    let mut files = Vec::new();
    let mut put = |folder: &str, name: &str, bytes: Vec<u8>| {
        let path = unique(&mut taken, folder, &safe_name(name));
        files.push((path, bytes));
    };
    for item in &p.items {
        match item.kind {
            ItemKind::Luminaire => {
                let name = with_ending(&safe_name(&item.name), &item.content);
                put("luminaires", &name, item.content.clone().into_bytes());
                if let Some(s) = &item.spectrum {
                    put("luminaires", &s.name, s.text.clone().into_bytes());
                }
                #[cfg(feature = "gldf")]
                if let Ok(gldf) = crate::gldf_export::luminaire_gldf(&name, item.content.as_bytes())
                {
                    put("gldf", &crate::gldf_export::gldf_name(&name), gldf);
                }
            }
            ItemKind::Sensor => put("sensors", &item.name, item.content.clone().into_bytes()),
            ItemKind::Document => {
                if let Some(bytes) = item.document_bytes() {
                    put("documents", &item.name, bytes);
                }
            }
            ItemKind::Scene => put(
                "scenes",
                &format!("{}.json", safe_name(&item.name)),
                item.content.clone().into_bytes(),
            ),
            ItemKind::Floor => put(
                "floors",
                &format!("{}.json", safe_name(&item.name)),
                item.content.clone().into_bytes(),
            ),
        }
    }
    files.push((
        format!("{}.candelabra.json", title_name(&p.name)),
        export_json(p).into_bytes(),
    ));
    files
}

/// The project's files as one zip.
pub fn project_zip(p: &Project) -> Vec<u8> {
    let files = project_files(p);
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    crate::floor_plan::zip_stored(&refs)
}

/// A project's name as a file name ("Office / floor 2" → "Office _ floor 2").
fn title_name(name: &str) -> String {
    safe_name(&name.replace(['/', '\\'], "_"))
}

/// The zip's file name.
pub fn zip_name(p: &Project) -> String {
    format!("{}.zip", title_name(&p.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LibrarySource;
    use crate::project::{AttachedSpectrum, ProjectItem};

    #[test]
    fn every_file_of_a_project() {
        let ldt = crate::screens::luminaire::SAMPLES[0];
        let mut p = Project::new("Office / floor 2", 0.0);
        let mut lum = ProjectItem::new(
            "road",
            ldt.3.to_string(),
            ItemKind::Luminaire,
            LibrarySource::LocalFile,
            0.0,
        );
        lum.spectrum = Some(AttachedSpectrum {
            name: "led.spd".into(),
            text: "380 0.1\n".into(),
        });
        p.add(lum);
        p.add(ProjectItem::document("sheet.pdf", b"%PDF-1.4 x", 0.0));
        let files = project_files(&p);
        let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
        assert!(names.contains(&"luminaires/road.ldt"), "{names:?}");
        assert!(names.contains(&"luminaires/led.spd"), "{names:?}");
        #[cfg(feature = "gldf")]
        assert!(names.contains(&"gldf/road.gldf"), "{names:?}");
        assert!(names.contains(&"documents/sheet.pdf"), "{names:?}");
        assert!(
            names.contains(&"Office _ floor 2.candelabra.json"),
            "{names:?}"
        );
        assert_eq!(zip_name(&p), "Office _ floor 2.zip");
        let pdf = files.iter().find(|f| f.0 == "documents/sheet.pdf").unwrap();
        assert_eq!(pdf.1, b"%PDF-1.4 x");
        // a zip of them
        let zip = project_zip(&p);
        assert!(zip.starts_with(b"PK"));
        // the same name twice is numbered
        let mut taken = HashSet::new();
        assert_eq!(unique(&mut taken, "a", "x.ldt"), "a/x.ldt");
        assert_eq!(unique(&mut taken, "a", "X.ldt"), "a/X (2).ldt");
        assert_eq!(safe_name("x.gldf/ldc/y:z.ldt"), "y_z.ldt");
    }
}
