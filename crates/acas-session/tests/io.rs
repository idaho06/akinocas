//! Files on disk (implementation-plan P8.1a; ADR 0029 §6, §16): atomic writes, save and load,
//! and the revision counter behind the dirty flag.

use std::fs;
use std::path::Path;

use acas_expr::build::*;
use acas_session::{FileError, PanePlace, PlotView, Provenance, Session, write_atomic};

fn sample() -> Session {
    let mut s = Session::new();
    s.append(add(vec![sym("x"), int(1)]), None, Provenance::Authored);
    s.append_comment("a note".into());
    s
}

/// The files in `dir`, by name.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("readable dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// ---- write_atomic ----

#[test]
fn write_atomic_creates_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    write_atomic(&path, b"hello").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"hello");
    assert_eq!(names(dir.path()), ["a.txt"], "no temporary file is left");
}

#[test]
fn write_atomic_replaces_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    fs::write(&path, b"a much longer old content").unwrap();
    write_atomic(&path, b"new").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
    assert_eq!(names(dir.path()), ["a.txt"]);
}

#[cfg(unix)]
#[test]
fn write_atomic_keeps_the_permissions_of_the_file_it_replaces() {
    // P9.7 (code-review follow-up): the new file used to get the default mode, so a private
    // session (0600) became readable by others after a save.
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.acas");
    fs::write(&path, b"old").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    write_atomic(&path, b"new").unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert_eq!(fs::read(&path).unwrap(), b"new");
}

#[cfg(unix)]
#[test]
fn write_atomic_does_not_follow_a_symlink_where_its_temporary_file_goes() {
    // P9.7 (code-review follow-up): the temporary file is created exclusively, so a symlink
    // planted at a temporary name is not written through. Every candidate name of this process
    // is not knowable, so the test plants links at the names the next writes would use and
    // checks that their targets are untouched and the write still succeeds.
    let dir = tempfile::tempdir().unwrap();
    let victim = dir.path().join("victim.txt");
    fs::write(&victim, b"keep").unwrap();
    let path = dir.path().join("a.txt");
    // The temporary names are `.a.txt.<pid>.<n>.tmp` for a process-wide counter `n`: plant a
    // link for a range of `n` ahead.
    for n in 0..4096 {
        let temp = dir
            .path()
            .join(format!(".a.txt.{}.{n}.tmp", std::process::id()));
        std::os::unix::fs::symlink(&victim, temp).unwrap();
    }
    write_atomic(&path, b"new").unwrap();
    assert_eq!(fs::read(&victim).unwrap(), b"keep");
    assert_eq!(fs::read(&path).unwrap(), b"new");
}

#[test]
fn write_atomic_into_a_missing_directory_fails_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing").join("a.txt");
    assert!(write_atomic(&path, b"x").is_err());
    assert!(names(dir.path()).is_empty());
}

#[test]
fn write_atomic_over_a_directory_fails_and_leaves_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub");
    fs::create_dir(&path).unwrap();
    assert!(write_atomic(&path, b"x").is_err());
    assert!(path.is_dir());
    assert_eq!(names(dir.path()), ["sub"], "the temporary file is removed");
}

// ---- save_to / load_from ----

#[test]
fn save_then_load_gives_the_same_session() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    let mut s = sample();
    s.set_pane(PanePlace::Under);
    s.save_to(&path).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), s.to_json());
    let loaded = Session::load_from(&path).unwrap();
    assert_eq!(loaded, s);
    assert_eq!(loaded.pane(), PanePlace::Under);
    assert_eq!(loaded.last_pane(), PanePlace::Under);
}

#[test]
fn the_fixtures_load_and_save_back_unchanged() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dir = tempfile::tempdir().unwrap();
    for name in ["v1-basic.acas", "v1-plot.acas"] {
        let s = Session::load_from(&fixtures.join(name)).unwrap();
        let out = dir.path().join(name);
        s.save_to(&out).unwrap();
        assert_eq!(Session::load_from(&out).unwrap(), s, "{name}");
        assert_eq!(fs::read_to_string(&out).unwrap(), s.to_json(), "{name}");
    }
}

#[test]
fn loading_a_missing_file_is_an_io_error() {
    let dir = tempfile::tempdir().unwrap();
    let err = Session::load_from(&dir.path().join("none.acas")).unwrap_err();
    assert!(matches!(err, FileError::Io(_)), "{err:?}");
}

#[test]
fn loading_a_file_that_is_not_json_is_invalid() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.acas");
    fs::write(&path, "not json").unwrap();
    let err = Session::load_from(&path).unwrap_err();
    assert!(matches!(err, FileError::Invalid(_)), "{err:?}");
}

#[test]
fn saving_into_a_missing_directory_is_an_io_error() {
    let dir = tempfile::tempdir().unwrap();
    let err = sample()
        .save_to(&dir.path().join("missing").join("s.acas"))
        .unwrap_err();
    assert!(matches!(err, FileError::Io(_)), "{err:?}");
}

// ---- revision (ADR 0029 §6) ----

#[test]
fn a_new_session_starts_at_some_revision_and_reads_do_not_change_it() {
    let s = sample();
    let r = s.revision();
    let _ = (
        s.entries(),
        s.to_json(),
        s.plot_view(),
        s.pane(),
        s.by_position(1),
    );
    assert_eq!(s.revision(), r);
}

#[test]
fn every_recorded_change_bumps_the_revision() {
    let mut s = sample();
    let mut last = s.revision();
    let mut bumped = |s: &Session, what: &str| {
        assert!(s.revision() > last, "{what} must bump the revision");
        last = s.revision();
    };
    let id = s.append(int(2), None, Provenance::Authored);
    bumped(&s, "append");
    s.insert_comment_at(1, "c".into()).unwrap();
    bumped(&s, "insert");
    s.move_to(id, 1).unwrap();
    bumped(&s, "move");
    s.delete(id).unwrap();
    bumped(&s, "delete");
    let mut settings = s.settings().clone();
    settings.angle_unit = acas_session::AngleUnit::Degree;
    s.set_settings(settings);
    bumped(&s, "settings");
    assert!(s.undo());
    bumped(&s, "undo");
    assert!(s.redo());
    bumped(&s, "redo");
    s.replace_all(sample());
    bumped(&s, "replace_all");
    s.set_plot_view(PlotView {
        x: (-1.0, 1.0),
        ..PlotView::default()
    });
    bumped(&s, "plot view");
    s.set_pane(PanePlace::Beside);
    bumped(&s, "pane");
}

#[test]
fn refused_and_empty_changes_keep_the_revision() {
    let mut s = Session::new();
    let r = s.revision();
    assert!(!s.undo(), "nothing to undo");
    assert!(!s.redo(), "nothing to redo");
    assert!(s.move_to(acas_session::EntryId(99), 1).is_err());
    s.clear_curves();
    s.set_plot_view(*s.plot_view());
    s.set_pane(s.pane());
    assert_eq!(s.revision(), r);
}

#[test]
fn undoing_back_to_a_saved_state_still_differs_from_its_revision() {
    let mut s = sample();
    let saved = s.revision();
    s.append(int(3), None, Provenance::Authored);
    assert!(s.undo());
    assert_ne!(
        s.revision(),
        saved,
        "undo back counts as a change (ADR 0029 §6)"
    );
}

#[test]
fn a_loaded_session_keeps_counting_from_its_own_revision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    sample().save_to(&path).unwrap();
    let mut s = Session::load_from(&path).unwrap();
    let r = s.revision();
    s.append(int(4), None, Provenance::Authored);
    assert!(s.revision() > r);
}
