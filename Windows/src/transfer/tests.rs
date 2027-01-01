//! Archive and library transactions using temporary directories.
use super::*;
#[test]
fn failed_library_copy_commits_archive_once_without_a_stale_preview() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();
    let path = base.join("Library.json");
    let mut lib = Library::open(path.clone()).unwrap();
    let mut archive = Archive::default();
    archive
        .prepare(Path::new("tests/transfer-sample.json"), &lib.data)
        .unwrap();
    // Simulate an unavailable library destination without touching the archive.
    fs::create_dir(path).unwrap();
    let mut saved = vec![];
    let result = archive.apply(base, &mut lib, &mut saved).unwrap();
    assert_eq!(result.shared, None);
    assert_eq!(result.groups, 2);
    assert_eq!(session::Session::open_profile(base).unwrap().saved, saved);
    assert!(lib.data.items.is_empty());
    assert!(archive.preview.is_none());
    assert!(archive.apply(base, &mut lib, &mut saved).is_err());
    assert_eq!(saved.len(), 2);
    archive.load(base).unwrap();
    assert_eq!(archive.items.len(), result.links);
}
#[test]
fn selective_transfer_keeps_local_history_private_and_deduplicates() {
    let base = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("archive-{}-{}", std::process::id(), model::now()));
    fs::create_dir_all(&base).unwrap();
    let mut lib = Library::open(base.join("Library.json")).unwrap();
    let file = Path::new("tests/transfer-sample.json");
    let mut archive = Archive::default();
    archive.load(&base).unwrap();
    archive.prepare(file, &lib.data).unwrap();
    let mut saved = vec![];
    assert_eq!(archive.preview.as_ref().unwrap().counts, [1, 2, 1, 1, 1, 1]);
    archive.preview.as_mut().unwrap().chosen[2] = false;
    let result = archive.apply(&base, &mut lib, &mut saved).unwrap();
    assert_eq!(
        (result.links, result.groups, result.shared),
        (6, 1, Some(1))
    );
    assert_eq!(saved[0].active, 1);
    assert_eq!(saved[0].color, Some(0));
    assert!(saved[0].tabs[0].pinned);
    assert!(!saved[0].tabs[1].pinned);
    assert_eq!(session::Session::open_profile(&base).unwrap().saved, saved);
    assert_eq!(lib.data.items.len(), 1);
    assert!(!lib.data.items[0].url.contains("wiki"));
    archive.load(&base).unwrap();
    archive.search(4, "science");
    assert_eq!(archive.visible.len(), 1);
    archive.prepare(file, &lib.data).unwrap();
    assert_eq!(archive.preview.as_ref().unwrap().selected(), 1);
    archive.apply(&base, &mut lib, &mut saved).unwrap();
    archive.load(&base).unwrap();
    assert!(archive.prepare(file, &lib.data).is_err());
    assert!(archive.clear(&base).is_err());
    assert_eq!(
        session::Session::open_profile(&base).unwrap().saved.len(),
        2
    );
    archive.clear(&base).unwrap();
    archive.load(&base).unwrap();
    assert!(archive.items.is_empty());
    assert_eq!(lib.data.items.len(), 1);
    assert_eq!(saved.len(), 2);
}
