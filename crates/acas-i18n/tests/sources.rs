//! The message ids the workspace's code asks for: each `msg-` id written in a source file has
//! a Spanish message.

use std::collections::BTreeSet;
use std::path::Path;

use acas_i18n::{Lang, has};

/// The `"msg-…"` literals of every `.rs` file under `dir`.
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
            for literal in source.split("\"msg-").skip(1) {
                if let Some((rest, _)) = literal.split_once('"') {
                    ids.insert(format!("msg-{rest}"));
                }
            }
        }
    }
}

#[test]
fn every_message_id_in_the_code_has_a_spanish_message() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut ids = BTreeSet::new();
    for entry in std::fs::read_dir(crates).expect("the crates directory") {
        let path = entry.expect("a directory entry").path();
        ids_under(&path.join("src"), &mut ids);
    }
    let missing: Vec<&String> = ids.iter().filter(|id| !has(Lang::Es, id)).collect();
    assert!(missing.is_empty(), "no Spanish message for {missing:?}");
}
