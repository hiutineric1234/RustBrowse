use super::*;
use crate::edit::preedit::Query;

const FB: &str = "https://facebook.com/";
const X: &str = "https://x.com/";

#[test]
fn social_sites_match_on_first_run_without_a_network_or_history_source() {
    let pool: Vec<_> = index::providers().collect();
    for (destination, inputs) in [
        (
            FB,
            &[
                "f",
                "Fa",
                "FACEbook",
                " fb ",
                "FB.com",
                "WWW.FaceBook.com",
                "https://facebook.com/",
                "面書",
                "臉書",
                "脸书",
            ][..],
        ),
        (
            X,
            &[
                "x",
                "X.",
                "X.COM",
                "https://X.com/",
                "twitt",
                "Twitter",
                "twitter.com",
                "推特",
            ][..],
        ),
        ("https://instagram.com/", &["ig", "insta"][..]),
        ("https://lihkg.com/", &["lih", "連登"][..]),
        (
            "https://www.xiaohongshu.com/",
            &["小紅", "小红书", "XHS"][..],
        ),
        ("https://www.hko.gov.hk/", &["天文台", "hko"][..]),
    ] {
        for typed in inputs {
            let hits = results(&pool, typed);
            assert_eq!(hits[0].url, destination, "{typed}");
            assert_eq!(hits[0].kind, Kind::Popular);
            assert_eq!(hits.iter().filter(|r| r.url == destination).count(), 1);
        }
    }
    assert_eq!(
        index::suffix("Fac", &results(&pool, "Fac")[0]),
        Some("ebook.com")
    );
    assert_eq!(index::suffix("x", &results(&pool, "x")[0]), Some(".com"));
    assert_eq!(index::suffix("fb", &results(&pool, "fb")[0]), None);
    let ambiguous = results(&pool, "twi");
    assert_eq!(ambiguous[0].title, "Twitch");
    assert_eq!(ambiguous[1].url, X);
    assert_eq!(
        index::suffix("twitter", &results(&pool, "twitter")[0]),
        None
    );
}

#[test]
fn popular_sites_never_fill_recents_or_match_arbitrary_substrings() {
    for input in [
        "",
        "   ",
        "https://",
        "www.",
        "/",
        "ebook",
        "ook",
        "facebook.com.evil.test",
        "x.com/profile",
        "x.com?param",
        "x.com:444",
        "face book news",
        "https://x.com@other.test/",
    ] {
        assert!(results(&[], input).is_empty(), "{input}");
    }
    let hits = results(&[], "x");
    assert_eq!(hits[0].url, X);
    assert!(!hits.iter().any(|r| r.title == "Netflix"));
    let mut q = Query::committed(String::new());
    q.composing = true;
    assert!(index::matching([].iter(), &q, &HashSet::new(), 32, true).is_empty());
}

#[test]
fn popular_aliases_augment_an_ime_preview_without_becoming_visits() {
    let folder = tempfile::tempdir().unwrap();
    let mut menu = Suggestions::new(folder.path(), true);
    let query = |composing| Query {
        text: "fb".into(),
        alternatives: vec!["臉書".into(), "推特".into(), "x.com".into()],
        composing,
        has_candidates: true,
    };
    menu.filter(query(true));
    assert!(menu.previewing());
    assert_eq!(
        menu.rows()
            .iter()
            .map(|r| r.url.as_str())
            .collect::<Vec<_>>(),
        [FB, X]
    );
    assert_eq!(menu.cursor(), None);
    menu.filter(query(false));
    assert_eq!(menu.rows().len(), 1);
    assert_eq!(menu.count(), 0);
    menu.flush().unwrap();
    assert!(!folder.path().join(store::FILE).exists());
}

#[test]
fn popular_roots_preserve_real_tab_identity_and_distinct_destinations() {
    let pool = [
        row(FB, "Starred", Kind::Bookmark, 300),
        row("https://www.facebook.com/", "My feed", Kind::Tab(420), 0),
        row("https://facebook.com/groups", "Groups", Kind::Recent, 500),
        row(
            "https://facebook.com/?ref=local",
            "Other",
            Kind::Imported,
            1,
        ),
        row(
            "https://facebook.com:8888/",
            "Different port",
            Kind::Tab(88),
            0,
        ),
        row(
            "https://facebook.com.example.test/",
            "Different domain",
            Kind::Tab(99),
            0,
        ),
    ];
    let hits = results(&pool, "fb");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].url, "https://www.facebook.com/");
    assert_eq!(hits[0].kind, Kind::Tab(420));
    assert_eq!(hits[0].title, "My feed");
    let hits = results(&pool, "face");
    assert!(hits.iter().all(|r| r.kind != Kind::Popular || r.url != FB));
    assert!(hits.iter().any(|r| r.url.ends_with("/groups")));
    assert!(hits.iter().any(|r| r.url.ends_with("?ref=local")));
    assert!(hits.iter().any(|r| r.kind == Kind::Tab(88)));
    assert!(hits.iter().any(|r| r.kind == Kind::Tab(99)));
    for kind in [Kind::Shortcut, Kind::Imported, Kind::Recent, Kind::Bookmark] {
        let items = [row("https://www.youtube.com/", "My videos", kind, 1)];
        let found = results(&items, "yt");
        assert_eq!(found[0].kind, kind);
        assert_eq!(
            found
                .iter()
                .filter(|r| r.url == "https://www.youtube.com/")
                .count(),
            1
        );
    }
}

#[test]
fn a_single_x_stays_visible_with_a_full_archive_and_a_prior_search() {
    let mut pool: Vec<_> = (0..index::IMPORT_LIMIT)
        .map(|i| {
            row(
                &format!("https://x{i}.example.test/"),
                "Xylophone",
                Kind::Imported,
                i as u64,
            )
        })
        .collect();
    pool.push(row(
        "https://www.google.com/search?q=x",
        "Search",
        Kind::Recent,
        u64::MAX,
    ));
    let hits = results(&pool, "x");
    assert_eq!(hits.len(), MAX_RESULTS);
    assert_eq!(hits[0].url, X);
    assert_eq!(hits[1].kind, Kind::Search);
    assert_eq!(
        index::best(pool.iter(), "x", &HashSet::new(), 1, true)[0].url,
        X
    );
}

#[test]
fn hiding_a_popular_site_survives_reopen_without_inserting_a_visit() {
    let folder = tempfile::tempdir().unwrap();
    let mut history = store::History::open(folder.path(), true);
    for url in [FB, "https://www.facebook.com/"] {
        history.forget(url).unwrap();
        history = store::History::open(folder.path(), true);
        assert!(index::best([].iter(), "fb", &history.hidden(), 7, history.popular()).is_empty());
        assert!(history.records().is_empty());
        let file = fs::read_to_string(folder.path().join(store::FILE)).unwrap();
        assert!(!file.contains("facebook"));
        history.visit(url, "Known");
        assert!(history.hidden().is_empty());
        history.clear().unwrap();
        assert_eq!(
            index::best([].iter(), "fb", &history.hidden(), 7, history.popular())[0].url,
            FB
        );
    }
}

#[test]
fn optional_source_defaults_on_for_old_profiles_and_can_be_disabled_separately() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(store::FILE);
    let before = br#"{"version":1,"disabled":false,"recent":[],"hidden":[]}"#;
    fs::write(&path, before).unwrap();
    let mut history = store::History::open(folder.path(), true);
    assert!(history.popular());
    assert_eq!(fs::read(&path).unwrap(), before);
    history.toggle_popular().unwrap();
    history.visit("https://work.test/", "Project");
    history.flush().unwrap();
    let mut history = store::History::open(folder.path(), true);
    assert!(history.enabled() && !history.popular());
    assert_eq!(history.records().len(), 1);
    let pool = [row("https://work.test/", "Project", Kind::Recent, 0)];
    let search = |input| index::best(pool.iter(), input, &history.hidden(), 7, history.popular());
    assert!(search("fb").is_empty());
    assert_eq!(search("proj")[0].kind, Kind::Recent);
    history.toggle().unwrap();
    assert!(history.toggle_popular().is_err());
    history.toggle().unwrap();
    assert!(!history.popular());
    history.toggle_popular().unwrap();
    assert!(history.popular());
    assert!(!fs::read_to_string(&path).unwrap().contains("hide_popular"));
    let mut private = store::History::open(folder.path(), false);
    assert!(!private.popular());
    assert!(private.toggle_popular().is_err());
}
