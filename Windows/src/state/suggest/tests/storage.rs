use super::{
    store::{key, History, FILE, LIMIT},
    *,
};
const A: &str = "https://example.test/";
const B: &str = "https://other.test/guide";

#[test]
fn visits_are_debounced_canonicalized_and_reopened_in_order() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILE);
    let mut h = History::open(folder.path(), true);
    h.visit("https://EXAMPLE.test:443", "Renamed");
    let due = h.due.unwrap();
    h.visit(B, "Guide");
    h.visit(A, "");
    assert_eq!(h.due, Some(due));
    assert!(!path.exists());
    assert_eq!(h.records().len(), 2);
    let r = &h.records()[0];
    assert_eq!(r.title, "Renamed");
    assert_eq!(r.url, A);
    assert_eq!(r.visits, 2);
    h.flush().unwrap();
    assert!(h.due.is_none());
    assert_eq!(History::open(folder.path(), true).records(), h.records());
}

#[test]
fn history_capacity_evicts_the_oldest_unique_visit_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(dir.path(), true);
    for i in 0..=LIMIT {
        h.visit(&format!("https://example.test/{i}"), "");
    }
    h.visit("https://example.test/1", "Recently opened");
    assert_eq!(h.records().len(), LIMIT);
    assert_eq!(h.records()[0].visits, 2);
    assert!(h.records().last().unwrap().url.ends_with("/2"));
    assert!(h.records().iter().all(|v| !v.url.ends_with("/0")));
    h.flush().unwrap();
    assert_eq!(History::open(dir.path(), true).records(), h.records());
}

#[test]
fn private_or_play_history_never_reads_or_writes_regular_storage() {
    let dir = tempfile::tempdir().unwrap();
    let mut normal = History::open(dir.path(), true);
    normal.visit(A, "Regular profile");
    normal.flush().unwrap();
    let before = fs::read(dir.path().join(FILE)).unwrap();
    let mut private = History::open(dir.path(), false);
    assert!(!private.enabled());
    assert!(private.records().is_empty());
    assert!(private.toggle().is_err());
    assert!(private.clear().is_err());
    assert!(private.forget(A).is_err());
    private.visit(B, "Should not persist");
    private.flush().unwrap();
    assert!(private.records().is_empty());
    assert_eq!(fs::read(dir.path().join(FILE)).unwrap(), before);
}

#[test]
fn hiding_a_result_saves_only_a_digest_until_explicit_revisit() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(dir.path(), true);
    h.visit(A, "Secret label");
    h.forget("https://EXAMPLE.test").unwrap();
    h.title(A, "Unexpected delayed update");
    h.flush().unwrap();
    let disk = fs::read_to_string(dir.path().join(FILE)).unwrap();
    for text in ["example.test", "Secret", "Unexpected"] {
        assert!(!disk.contains(text));
    }
    let mut h = History::open(dir.path(), true);
    assert!(h.records().is_empty());
    assert!(h.hidden().contains(&key(A)));
    h.visit(A, "New visit");
    assert!(h.hidden().is_empty());
    assert_eq!(h.records()[0].visits, 1);
}

#[test]
fn late_titles_cannot_create_records_change_order_or_override_a_known_title() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(dir.path(), true);
    h.title(A, "Too early");
    assert!(h.records().is_empty());
    h.visit(A, "");
    h.visit(B, "Stable title");
    h.flush().unwrap();
    h.title("https://EXAMPLE.test", "  First\u{202e} label ");
    h.title(B, "Wrong");
    h.title(A, "Duplicate");
    assert!(h.due.is_some());
    assert_eq!(h.records()[0].title, "Stable title");
    assert_eq!(h.records()[1].title, "First label");
    h.flush().unwrap();
    assert_eq!(History::open(dir.path(), true).records(), h.records());
}

#[test]
fn toggle_is_persistent_skips_disabled_visits_and_clearing_keeps_the_preference() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(dir.path(), true);
    h.visit(A, "Keep");
    h.toggle().unwrap();
    let mut h = History::open(dir.path(), true);
    assert!(!h.enabled());
    h.visit(B, "Ignored");
    assert_eq!(h.records().len(), 1);
    h.clear().unwrap();
    let mut h = History::open(dir.path(), true);
    assert!(!h.enabled());
    assert!(h.records().is_empty());
    h.toggle().unwrap();
    assert!(History::open(dir.path(), true).enabled());
}

#[test]
fn invalid_or_newer_history_files_are_preserved_verbatim() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(FILE);
    let future = serde_json::json!({"version":2,"disabled":false,"recent":[],"hidden":[]});
    for original in [
        b"{invalid".to_vec(),
        serde_json::to_vec(&future).unwrap(),
        vec![b' '; 2 * 1024 * 1024 + 1],
    ] {
        fs::write(&file, &original).unwrap();
        let mut h = History::open(dir.path(), true);
        assert!(h.unreadable && !h.enabled());
        h.visit(A, "Never stored");
        assert!(h.toggle().is_err() && h.clear().is_err() && h.forget(A).is_err());
        h.flush().unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
    }
}

#[test]
fn failed_save_keeps_dirty_data_for_shutdown_without_rearming_the_timer() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("profile");
    let mut h = History::open(&nested, true);
    h.visit(A, "Guide");
    fs::write(&nested, b"unavailable").unwrap();
    assert!(h.flush().is_err());
    assert!(h.due.is_none());
    assert!(h.clear().is_err() && h.toggle().is_err() && h.forget(A).is_err());
    assert!(h.enabled());
    assert_eq!(h.records().len(), 1);
    fs::rename(&nested, dir.path().join("saved")).unwrap();
    fs::create_dir(&nested).unwrap();
    h.flush().unwrap();
    assert_eq!(History::open(&nested, true).records(), h.records());
}
