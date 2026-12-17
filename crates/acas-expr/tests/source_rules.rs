//! The workspace sources follow the comment rules: no other program's name, no references to
//! decision records, plans or documentation files, and no project history or future tense in a
//! comment. The scan covers `crates/`, `justfile`, `.cargo/` and `packaging/`.

use std::fs;
use std::path::{Path, PathBuf};

/// This file spells the banned patterns, so the scan skips it.
const THIS_FILE: &str = "source_rules.rs";

/// Spellings banned anywhere in a source file, code and strings included.
const BANNED_ANYWHERE: &[&str] = &[
    "Derive",
    "derive_check",
    "derive_s_",
    "derive-reference",
    "_derives",
    "derives_",
    "every_derive_",
    ".docs",
    "implementation-plan",
    "§",
];

/// Spellings banned in a comment (the text after `//`), case-insensitively.
const BANNED_IN_COMMENTS: &[&str] = &[
    "previously",
    "no longer",
    "used to ",
    "for now",
    "so far",
    "as before",
    " will ",
    "todo",
    "fixme",
    "today only",
    "ported from",
    "later phase",
    "in v1",
    "v1 can",
];

/// A decision-record or phase reference: the word, a space and a digit (`ADR 0030`, `Phase 7`).
const NUMBERED_REFERENCES: &[&str] = &["ADR ", "Phase "];

/// The files the scan reads: Rust sources, manifests, fixtures, scripts and packaging files.
fn is_scanned(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name == THIS_FILE {
        return false;
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    matches!(
        extension,
        "rs" | "toml" | "txt" | "acas" | "iss" | "hbs" | "svg" | "md"
    ) || name == "justfile"
}

/// Every scanned file under `dir`, skipping build output.
fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "target" && name != ".git" {
                collect(&path, files);
            }
        } else if is_scanned(&path) {
            files.push(path);
        }
    }
}

/// The comment part of `line`: the text after the first `//` that is not part of a URL.
fn comment_of(line: &str) -> Option<&str> {
    let mut from = 0;
    while let Some(found) = line[from..].find("//") {
        let at = from + found;
        if at == 0 || !line[..at].ends_with(':') {
            return Some(&line[at..]);
        }
        from = at + 2;
    }
    None
}

/// Whether `text` holds `word` followed by an ASCII digit.
fn has_numbered_reference(text: &str, word: &str) -> bool {
    text.match_indices(word)
        .any(|(at, _)| text[at + word.len()..].starts_with(|c: char| c.is_ascii_digit()))
}

/// Every violation of the rules in the workspace, as `path:line: text`.
fn violations() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for top in ["crates", ".cargo", "packaging"] {
        collect(&root.join(top), &mut files);
    }
    files.push(root.join("justfile"));
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let shown = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string()
            .replace("/./", "/");
        for (index, line) in text.lines().enumerate() {
            let in_comment = comment_of(line).map(str::to_lowercase);
            let banned = BANNED_ANYWHERE.iter().any(|b| line.contains(b))
                || NUMBERED_REFERENCES
                    .iter()
                    .any(|word| has_numbered_reference(line, word))
                || in_comment
                    .as_deref()
                    .is_some_and(|c| BANNED_IN_COMMENTS.iter().any(|b| c.contains(b)));
            if banned {
                found.push(format!("{shown}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    found
}

#[test]
fn the_sources_follow_the_comment_rules() {
    let found = violations();
    assert!(
        found.is_empty(),
        "{} lines break the comment rules:\n{}",
        found.len(),
        found.join("\n")
    );
}
