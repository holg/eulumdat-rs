//! What a build's owner changes without its code stays whole: the app's
//! stylesheet names every colour as a token a theme file can set anew, the
//! files shipped beside the build are the usual values, and the page that
//! describes all this (docs/theming.md) lists every name.

use std::collections::BTreeSet;
use std::path::PathBuf;

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const STYLES: &str = "crates/eulumdat-wasm/src/static/styles.css";
const END: &str = "/* tokens:end */";
/// Values the renderer sets on single elements (a handle's size and colour,
/// a picture's shape, a grid's column width): no theme's business.
const SET_BY_THE_RENDERER: &[&str] = &["--r", "--c", "--ui-ar", "--ui-min"];

/// The names after `prefix` in `text`: `--name`.
fn names(text: &str, prefix: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(i) = rest.find(prefix) {
        let after = &rest[i + prefix.len()..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
            .collect();
        if name.starts_with("--") {
            found.insert(name);
        }
        rest = after;
    }
    found
}

/// The tokens the stylesheet defines (`--name:` at the start of a line).
fn defined(tokens: &str) -> BTreeSet<String> {
    tokens
        .lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let name = l.split(':').next()?;
            (l.starts_with("--") && l.contains(':')).then(|| name.trim().to_string())
        })
        .collect()
}

fn split() -> (String, String) {
    let css = read(STYLES);
    let end = css
        .rfind(END)
        .expect("the stylesheet marks where its tokens end");
    (css[..end].to_string(), css[end..].to_string())
}

#[test]
fn nothing_below_the_tokens_names_a_colour() {
    let (_, body) = split();
    let mut found = Vec::new();
    for (n, line) in body.lines().enumerate() {
        let l = line.trim();
        if l.starts_with("/*") || l.starts_with('*') {
            continue;
        }
        let hex = l.match_indices('#').any(|(i, _)| {
            let digits = l[i + 1..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .count();
            // (a colour, not an id selector: a value comes after a colon)
            matches!(digits, 3 | 4 | 6 | 8) && l[..i].contains(':')
        });
        let function = ["rgb(", "rgba(", "hsl(", "hsla("]
            .iter()
            .any(|f| l.contains(f));
        let word = [": white", ": black", " white;", " black;"]
            .iter()
            .any(|w| l.contains(w));
        if hex || function || word {
            found.push(format!("{}: {l}", n + 1));
        }
    }
    assert!(
        found.is_empty(),
        "{STYLES} names colours below its tokens; give each a token above \
         `{END}` (and a line in docs/theming.md) and use `var(--…)`:\n{}",
        found.join("\n")
    );
}

#[test]
fn every_token_used_is_defined() {
    let (tokens, body) = split();
    let defined = defined(&tokens);
    let missing: Vec<String> = names(&body, "var(")
        .into_iter()
        .chain(names(&tokens, "var("))
        .filter(|n| !defined.contains(n) && !SET_BY_THE_RENDERER.contains(&n.as_str()))
        .collect();
    assert!(missing.is_empty(), "used but not defined: {missing:?}");
}

#[test]
fn the_page_lists_every_name() {
    let page = read("docs/theming.md");
    let (tokens, _) = split();
    let unlisted: Vec<String> = defined(&tokens)
        .into_iter()
        .filter(|n| !page.contains(&format!("`{n}`")))
        .collect();
    assert!(
        unlisted.is_empty(),
        "docs/theming.md does not list these tokens: {unlisted:?}"
    );
    for name in eulumdat::report_style::NAMES {
        assert!(
            page.contains(&format!("`{name}`")),
            "docs/theming.md does not list the report style's `{name}`"
        );
    }
    let config: serde_json::Value =
        serde_json::from_str(&eulumdat_app::config::Config::default_text()).unwrap();
    for (key, value) in config.as_object().unwrap() {
        assert!(
            page.contains(&format!("`{key}`")),
            "docs/theming.md does not describe the config key `{key}`"
        );
        for inner in value.as_object().into_iter().flatten() {
            let name = format!("`{key}.{}`", inner.0);
            assert!(
                page.contains(&name),
                "docs/theming.md does not describe the config key {name}"
            );
        }
    }
}

#[test]
fn the_files_beside_the_build_are_the_usual_values() {
    assert_eq!(
        read("crates/eulumdat-wasm/src/static/candelabra.config.json"),
        eulumdat_app::config::Config::default_text(),
        "run: cargo run -p eulumdat-app --example default_config > \
         crates/eulumdat-wasm/src/static/candelabra.config.json"
    );
    assert_eq!(
        read("crates/eulumdat-wasm/src/static/report-style.typ"),
        eulumdat::report_style::DEFAULT,
        "copy crates/eulumdat/data/report-style.typ to crates/eulumdat-wasm/src/static/"
    );
    // (the shipped theme sets nothing: it is the owner's to fill)
    let theme = read("crates/eulumdat-wasm/src/static/theme.css");
    let outside_comments: String = {
        let mut out = String::new();
        let mut rest = theme.as_str();
        while let Some(i) = rest.find("/*") {
            out.push_str(&rest[..i]);
            rest = rest[i..].find("*/").map_or("", |j| &rest[i + j + 2..]);
        }
        out.push_str(rest);
        out
    };
    assert!(outside_comments.trim().is_empty(), "{outside_comments}");
}

/// The theme editor offers the names of the stylesheet: its copy is current.
#[test]
fn the_editors_copy_of_the_tokens_is_current() {
    let (tokens, _) = split();
    assert_eq!(
        read("crates/eulumdat-app/data/theme_tokens.css"),
        format!("{tokens}{END}\n"),
        "copy the stylesheet up to tokens:end into crates/eulumdat-app/data/theme_tokens.css"
    );
    // and the optional data colours are in the page
    let page = read("docs/theming.md");
    for (name, _) in eulumdat_app::picture_theme::FAMILIES {
        assert!(
            page.contains(&format!("`{name}`")),
            "docs/theming.md does not list `{name}`"
        );
    }
}

/// The theme editor says what each name is used for, in the page's words.
#[test]
fn the_editors_notes_are_the_pages() {
    let page = read("docs/theming.md");
    for token in eulumdat_app::theme_tokens::tokens() {
        let note = eulumdat_app::theme_tokens::note(&token.name);
        assert!(!note.is_empty(), "no note for {}", token.name);
        assert!(
            page.contains(&format!("| `{}` | {note} |", token.name)),
            "docs/theming.md says something else about `{}` than the editor (\"{note}\")",
            token.name
        );
    }
}
