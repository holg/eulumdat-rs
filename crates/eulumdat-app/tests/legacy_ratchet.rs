//! The ratchet that keeps "write a tool once" true.
//!
//! Tools are written as shared screens (`crates/eulumdat-app/src/screens`)
//! and drawn by one renderer per platform. The web's older tools are still
//! Leptos components; they move over tool by tool. Until they are gone this
//! test holds the line:
//!
//! - a source file of the web crates that uses Leptos views (`#[component]`
//!   or `view!`) must be in the baseline (`tests/legacy_baseline.txt`),
//!   unless it belongs to the renderer or the shell
//!   (`eulumdat-wasm/src/screen/`, `…/src/shell/`): no new tool is written
//!   as a component;
//! - a file of the baseline must not grow.
//!
//! A file that shrank or went: lower the baseline with
//! `LEGACY_RATCHET=update cargo test -p eulumdat-app --test legacy_ratchet`
//! (the update never raises a number or adds a file). A fix that really has
//! to add lines to an old component: raise its number by hand, in the same
//! commit, where it is seen.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The web crate's sources, relative to the workspace's `crates/` (the
/// separate quiz app is gone: the quiz is the shared screen `quiz`).
const WEB_SOURCES: [&str; 1] = ["eulumdat-wasm/src"];

/// Where Leptos views belong: the renderer of shared screens and the shell.
const ALLOWED: [&str; 2] = ["eulumdat-wasm/src/screen/", "eulumdat-wasm/src/shell/"];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate lies in crates/")
        .to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Files that use Leptos views, with their line counts.
fn files_with_views(crates: &Path) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for source in WEB_SOURCES {
        let mut files = Vec::new();
        rust_files(&crates.join(source), &mut files);
        for file in files {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            if !(text.contains("#[component]") || text.contains("view!")) {
                continue;
            }
            let rel = file
                .strip_prefix(crates)
                .expect("under crates/")
                .to_string_lossy()
                .replace('\\', "/");
            if ALLOWED.iter().any(|a| rel.starts_with(a)) {
                continue;
            }
            found.insert(rel, text.lines().count());
        }
    }
    found
}

fn baseline_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/legacy_baseline.txt")
}

fn read_baseline() -> BTreeMap<String, usize> {
    fs::read_to_string(baseline_path())
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (path, lines) = l.rsplit_once(' ')?;
            Some((path.trim().to_string(), lines.trim().parse().ok()?))
        })
        .collect()
}

fn write_baseline(files: &BTreeMap<String, usize>) {
    let total: usize = files.values().sum();
    let mut text = format!(
        "# Leptos components still to move into shared screens: {} files, {} lines.\n\
         # Kept by tests/legacy_ratchet.rs; numbers only go down.\n",
        files.len(),
        total
    );
    for (path, lines) in files {
        text.push_str(&format!("{path} {lines}\n"));
    }
    fs::write(baseline_path(), text).expect("the baseline can be written");
}

#[test]
fn no_new_leptos_components_and_the_old_ones_do_not_grow() {
    let crates = crates_dir();
    if !crates.join(WEB_SOURCES[0]).is_dir() {
        // the crate alone (a published package): nothing to hold
        return;
    }
    let now = files_with_views(&crates);
    let mode = std::env::var("LEGACY_RATCHET").unwrap_or_default();
    if mode == "start" {
        write_baseline(&now);
        return;
    }
    // (an empty list is the goal reached: every view is in screen/ or
    // shell/; a missing file is a mistake)
    assert!(
        baseline_path().exists(),
        "tests/legacy_baseline.txt is missing: LEGACY_RATCHET=start writes it"
    );
    let baseline = read_baseline();
    if mode == "update" {
        // only downwards: files that went leave, files that shrank get
        // their new size
        let lowered: BTreeMap<String, usize> = baseline
            .iter()
            .filter_map(|(path, old)| now.get(path).map(|n| (path.clone(), (*n).min(*old))))
            .collect();
        write_baseline(&lowered);
    }
    let baseline = read_baseline();
    let mut problems = Vec::new();
    for (path, lines) in &now {
        match baseline.get(path) {
            None => problems.push(format!(
                "{path}: a new file with Leptos views. Tools are written as shared screens \
                 (crates/eulumdat-app/src/screens) and drawn by crates/eulumdat-wasm/src/screen"
            )),
            Some(old) if lines > old => problems.push(format!(
                "{path}: grew from {old} to {lines} lines. Old components only shrink: \
                 move the tool (or this part of it) into a shared screen"
            )),
            _ => {}
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
    let left: usize = now.values().sum();
    let could: usize = baseline
        .iter()
        .map(|(path, old)| old - now.get(path).copied().unwrap_or(0).min(*old))
        .sum();
    println!(
        "legacy Leptos components: {} files, {left} lines{}",
        now.len(),
        if could > 0 {
            format!(" (the baseline can come down by {could}: LEGACY_RATCHET=update)")
        } else {
            String::new()
        }
    );
}
