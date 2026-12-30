//! The message ids the workspace's code asks for: each `msg-` or `app-` id written in a source
//! file has a Spanish message, and each Spanish `app-` message is written in one; each phrase a
//! plot refusal is written with has one too.

use std::collections::BTreeSet;
use std::path::Path;

use acas_i18n::{Lang, has, ids, prose_id};

/// The `"msg-…"` and `"app-…"` literals of every `.rs` file under `dir`.
fn ids_under(dir: &Path, ids: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            ids_under(&path, ids);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = std::fs::read_to_string(&path).expect("a readable file");
            for prefix in ["msg-", "app-"] {
                for literal in source.split(&format!("\"{prefix}")).skip(1) {
                    if let Some((rest, _)) = literal.split_once('"') {
                        ids.insert(format!("{prefix}{rest}"));
                    }
                }
            }
        }
    }
}

/// The ids written in the sources of every crate.
fn ids_in_the_code() -> BTreeSet<String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut ids = BTreeSet::new();
    for entry in std::fs::read_dir(crates).expect("the crates directory") {
        let path = entry.expect("a directory entry").path();
        ids_under(&path.join("src"), &mut ids);
    }
    ids
}

#[test]
fn every_message_id_in_the_code_has_a_spanish_message() {
    let ids = ids_in_the_code();
    let missing: Vec<&String> = ids.iter().filter(|id| !has(Lang::Es, id)).collect();
    assert!(missing.is_empty(), "no Spanish message for {missing:?}");
}

#[test]
fn every_message_of_the_app_is_written_in_the_code() {
    let written = ids_in_the_code();
    let left_over: Vec<String> = ids(Lang::Es)
        .into_iter()
        .filter(|id| id.starts_with("app-") && !written.contains(id))
        .collect();
    assert!(left_over.is_empty(), "no code shows {left_over:?}");
}

/// The phrases passed as literals to `unsupported(` in the `.rs` files under `dir`. A single
/// word there names a function, which reads the same in every language.
fn refusals_under(dir: &Path, phrases: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            refusals_under(&path, phrases);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = std::fs::read_to_string(&path).expect("a readable file");
            for call in source.split("unsupported(").skip(1) {
                if let Some(literal) = call.trim_start().strip_prefix('"')
                    && let Some((phrase, _)) = literal.split_once('"')
                    && phrase.contains(' ')
                {
                    phrases.insert(phrase.to_owned());
                }
            }
        }
    }
}

#[test]
fn every_phrase_of_a_plot_refusal_has_a_spanish_message() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut phrases = BTreeSet::new();
    for entry in std::fs::read_dir(crates).expect("the crates directory") {
        let path = entry.expect("a directory entry").path();
        refusals_under(&path.join("src"), &mut phrases);
    }
    assert!(phrases.contains("a vector"), "{phrases:?}");
    let missing: Vec<&String> = phrases
        .iter()
        .filter(|phrase| !has(Lang::Es, &prose_id("plot", phrase)))
        .collect();
    assert!(missing.is_empty(), "no Spanish message for {missing:?}");
}
