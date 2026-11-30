//! Tests of `result_cache`.

use camino::Utf8PathBuf;

use super::{directory, fingerprint, key, passed, record};

#[test]
fn the_cache_lives_in_the_build_directory_unless_switched_off() {
    assert_eq!(
        directory(Some("/build"), None),
        Some(Utf8PathBuf::from("/build/result-cache"))
    );
    assert_eq!(
        directory(Some("/build"), Some("on")),
        Some(Utf8PathBuf::from("/build/result-cache"))
    );
    assert_eq!(directory(Some("/build"), Some("off")), None);
    assert_eq!(directory(None, None), None);
}

#[test]
fn a_key_changes_with_any_part_and_not_with_how_parts_join() {
    let base = key(&[b"debug ir", b"release ir"]);
    assert_eq!(base, key(&[b"debug ir", b"release ir"]));
    assert_eq!(base.len(), 64);
    assert_ne!(base, key(&[b"debug ir", b"release IR"]));
    assert_ne!(base, key(&[b"debug irr", b"elease ir"]));
    assert_ne!(base, key(&[b"debug ir"]));
}

#[test]
fn a_pass_is_found_once_it_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let cache = Utf8PathBuf::from_path_buf(root.path().join("cache")).unwrap();
    let found = key(&[b"program"]);
    assert!(!passed(&cache, &found));
    record(&cache, &found);
    assert!(passed(&cache, &found));
    assert!(!passed(&cache, &key(&[b"another program"])));
}

#[test]
fn the_fingerprint_follows_the_runtime_and_needs_every_part() {
    let root = tempfile::tempdir().unwrap();
    let workspace = Utf8PathBuf::from_path_buf(root.path().to_owned()).unwrap();
    for directory in super::LATER_STAGES {
        std::fs::create_dir_all(workspace.join(directory).join("inner")).unwrap();
        std::fs::write(workspace.join(directory).join("inner/lib.rs"), "fn f() {}").unwrap();
    }
    std::fs::write(workspace.join("Cargo.lock"), "lock").unwrap();
    let archive = workspace.join("libtypy_runtime.a");
    std::fs::write(&archive, "first").unwrap();
    let first = fingerprint(&archive, &workspace).unwrap();
    assert_eq!(fingerprint(&archive, &workspace).unwrap(), first);
    std::fs::write(&archive, "second").unwrap();
    assert_ne!(fingerprint(&archive, &workspace).unwrap(), first);
    std::fs::write(
        workspace.join("crates/typy-build/src/inner/lib.rs"),
        "fn g() {}",
    )
    .unwrap();
    let changed = fingerprint(&archive, &workspace).unwrap();
    assert_ne!(changed, first);
    std::fs::remove_file(workspace.join("Cargo.lock")).unwrap();
    assert_eq!(fingerprint(&archive, &workspace), None);
    assert_eq!(fingerprint(&workspace.join("missing.a"), &workspace), None);
}
