use super::*;
use crate::transfer::{Item, Kind as Import};
use std::fs;
mod flow;
mod popular;
mod storage;

#[test]
fn provider_domains_have_real_prefixes_even_without_any_history() {
    let mut pool: Vec<_> = index::providers().collect();
    assert!(results(&pool, "").is_empty());
    pool.push(row(
        "https://www.google.com/search?q=personal",
        "Search",
        Kind::Recent,
        100,
    ));
    for (typed, want) in [
        ("goo", "google.com"),
        ("bin", "bing.com"),
        ("duc", "duckduckgo.com"),
        ("search.b", "search.brave.com"),
    ] {
        let hit = &results(&pool, typed)[0];
        assert_eq!(hit.display, want);
        assert_eq!(
            format!("{typed}{}", index::suffix(typed, hit).unwrap()),
            want
        );
    }
    assert!(results(&pool, "absent.example").is_empty());
    assert_eq!(
        index::suffix("https://Goo", &results(&pool, "goo")[0]),
        Some("gle.com")
    );
}

#[test]
fn tab_only_appends_a_literal_visible_destination() {
    let url = results(
        &[row("https://site.test/Docs", "Title", Kind::Bookmark, 3)],
        "sit",
    )
    .remove(0);
    assert_eq!(index::suffix("sit", &url), Some("e.test/Docs"));
    assert_eq!(index::suffix("site.test/D", &url), Some("ocs"));
    for text in [
        "",
        "title",
        "http://site",
        "www.sit",
        "site.test/d",
        "site.test/Docs",
        "sit ",
        "香港",
    ] {
        assert_eq!(index::suffix(text, &url), None, "{text}");
    }
    for url in ["https://site.test/?q=text", "https://site.test/#fragment"] {
        let link = results(&[row(url, "Title", Kind::Recent, 4)], "sit").remove(0);
        assert_eq!(index::suffix("sit", &link), None);
    }
}

#[test]
fn candidates_only_augment_live_preview_and_respect_hidden_urls() {
    let pool = [
        row("https://library.example/", "香港圖書館", Kind::Recent, 40),
        row("https://map.example/", "香港地圖", Kind::Tab(21), 0),
        row("https://island.example/", "香港渡輪", Kind::Imported, 32),
        row("https://gong.example/", "gong", Kind::Bookmark, 0),
    ];
    let hidden = HashSet::from([store::key("https://island.example/")]);
    let mut q = crate::edit::preedit::Query {
        text: "gong".into(),
        alternatives: vec!["香港".into(), "地圖".into()],
        composing: true,
        has_candidates: true,
    };
    let hits = index::matching(pool.iter(), &q, &hidden, 32, true);
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].url, "https://gong.example/");
    assert!(hits.iter().any(|r| r.kind == Kind::Tab(21)));
    assert_eq!(index::matching(pool.iter(), &q, &hidden, 2, true).len(), 2);
    q.composing = false;
    assert_eq!(index::matching(pool.iter(), &q, &hidden, 32, true).len(), 1);
}

fn row(url: &str, title: &str, kind: Kind, stamp: u64) -> Candidate {
    Candidate::new(url, title, kind, stamp, 1).unwrap()
}
fn results(pool: &[Candidate], input: &str) -> Vec<Row> {
    index::best(pool.iter(), input, &HashSet::new(), MAX_RESULTS, true)
}

#[test]
fn rejects_transient_or_secret_addresses() {
    for url in [
        "about:blank",
        "file:///demo",
        "https://x:y@host.test/",
        "https://host.test/reset-password/123",
        "https://host.test/?access_token=x",
        "https://host.test/#state=abc",
        "https://host.test/oauth/callback",
        "https://host.test/?%74oken=a",
        "https://host.test/login",
        "https://host.test/?sig=x",
        "https://host.test/verify/#s",
        "https://host.test/#route?ticket=demo",
        "https://host.test/?SAMLResponse=demo",
        "https://host.test/\u{202e}demo",
        "https://host.test/\tdemo",
        "https://host.test/#session_id=demo",
        "https://host.test/?X-Amz-Signature=demo",
        "https://x.test\\@y.test/",
    ] {
        assert!(!eligible(url), "{url}");
    }
    assert!(eligible("https://example.org/guide"));
    assert!(!eligible(&format!(
        "https://example.org/{}",
        "文".repeat(300)
    )));
}

#[test]
fn recent_view_does_not_fill_empty_space_with_bookmarks_or_shortcuts() {
    let pool = [
        row("https://a.test", "Sample favourite", Kind::Bookmark, 1000),
        row("https://b.test", "Sample start", Kind::Shortcut, 2000),
        row("https://c.test", "Sample tab", Kind::Tab(93), 999),
        row("https://d.test", "Sample visit", Kind::Recent, 222),
        row("https://e.test", "Sample import", Kind::Imported, 111),
    ];
    let rows = results(&pool, "  ");
    assert_eq!(
        rows.iter().map(|r| r.kind).collect::<Vec<_>>(),
        vec![Kind::Recent, Kind::Imported, Kind::Tab(93)]
    );
    assert_eq!(results(&pool, "sample").len(), 5);
    assert!(results(&pool, "https://").is_empty());
    assert!(results(&pool, &"a".repeat(1025)).is_empty());
}

#[test]
fn matches_mixed_words_and_prioritizes_the_actual_domain() {
    let pool = [
        row(
            "https://maps.test/ferry",
            "Harbour map · 香港",
            Kind::Recent,
            400,
        ),
        row(
            "https://www.Harbour.test/schedule",
            "渡輪\n時間表",
            Kind::Imported,
            10,
        ),
        row("https://journey.test", "Next harbour", Kind::Bookmark, 1),
    ];
    let hits = results(&pool, "  hArBOUr  ");
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].title, "渡輪時間表");
    assert_eq!(hits[0].display, "www.harbour.test/schedule");
    assert_eq!(
        results(&pool, "https://www.HARBOUR.test/")[0].title,
        "渡輪時間表"
    );
    assert_eq!(results(&pool, "香港 ferry")[0].display, "maps.test/ferry");
    assert!(results(&pool, "香港 blog").is_empty());
}

#[test]
fn duplicated_bookmark_and_history_switch_to_the_existing_tab_by_identity() {
    let pool = [
        row("https://a.test", "Prior title", Kind::Recent, 20),
        row("https://A.TEST:443/", "New title", Kind::Tab(31), 0),
        row("https://a.test/", "Saved title", Kind::Bookmark, 10),
        row("https://b.test", "Other", Kind::Recent, 9),
    ];
    for q in ["prior", "saved", "new", "a.test"] {
        let hits = results(&pool, q);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, Kind::Tab(31));
    }
    let suppressed = HashSet::from([store::key("https://a.test/")]);
    let hits = index::best(pool.iter(), "", &suppressed, 7, true);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].url, "https://b.test/");
}

#[test]
fn recognizes_only_known_search_destinations_and_never_lists_raw_parameters() {
    for path in [
        "www.google.com/search",
        "google.com.hk/search",
        "www.bing.com/search",
        "duckduckgo.com/",
        "search.brave.com/search",
    ] {
        let address = format!("https://{path}?q=%E9%A6%99%E6%B8%AF+train&extra=unused#private");
        let pool = [row(&address, &address, Kind::Recent, 1)];
        let results = results(&pool, "香港");
        assert_eq!(results[0].title, "香港 train");
        assert_eq!(results[0].kind, Kind::Search);
        assert!(!results[0].display.contains(['?', '#']));
    }
    let address = "https://google.com.example.test/search?q=noshow#hidden";
    let pool = [row(address, address, Kind::Recent, 1)];
    assert!(results(&pool, "noshow").is_empty());
    assert_eq!(
        results(&pool, "")[0].title,
        "https://google.com.example.test/search"
    );
}

#[test]
fn more_than_one_page_of_duplicate_urls_still_yields_a_full_unique_page() {
    let pool = (0..100)
        .map(|i| row("https://dup.test", "Duplicate", Kind::Recent, i + 100))
        .chain((0..40).map(|i| {
            row(
                &format!("https://example.test/{i}"),
                "Item",
                Kind::Imported,
                i,
            )
        }))
        .collect::<Vec<_>>();
    let rows = results(&pool, "");
    assert_eq!(rows.len(), MAX_RESULTS);
    assert_eq!(rows[0].display, "dup.test");
    assert_eq!(rows[1].display, "example.test/39");
    assert_eq!(rows.last().unwrap().display, "example.test/9");
    assert!(index::best(pool.iter(), "", &HashSet::new(), 0, true).is_empty());
}

#[test]
fn keyboard_scroll_keeps_the_cursor_visible_after_a_resize() {
    let pool = (0..15)
        .map(|i| row(&format!("https://x.test/{i}"), "Sample", Kind::Recent, i))
        .collect::<Vec<_>>();
    let mut list = SessionList {
        rows: results(&pool, ""),
        ..Default::default()
    };
    assert_eq!(list.viewport(7), 0..7);
    list.cursor = Some(9);
    assert_eq!(list.viewport(7), 3..10);
    assert_eq!(list.viewport(3), 7..10);
    assert!(list.viewport(0).is_empty());
    list.first = 12;
    list.cursor = None;
    assert_eq!(list.viewport(7), 8..15);
    list.cursor = Some(1);
    assert_eq!(list.viewport(7), 1..8);
    assert_eq!(list.viewport(16), 0..15);
    list.rows.clear();
    assert!(list.viewport(7).is_empty());
}

#[test]
fn imported_index_is_bounded_filtered_and_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Imported.json");
    let items = (0..(index::IMPORT_LIMIT + 7))
        .map(|i| {
            let mut record = Item::web(
                Import::History,
                &format!("https://example.test/{i}"),
                "Notes",
                "",
            );
            record.stamp = i as u64;
            record
        })
        .chain(
            [Import::Open, Import::Reading, Import::History].map(|kind| {
                let mut item = Item::web(
                    kind,
                    if kind == Import::History {
                        "https://example.test/login"
                    } else {
                        "https://other.test/"
                    },
                    "Exclude",
                    "",
                );
                item.stamp = 20000;
                item
            }),
        )
        .collect::<Vec<_>>();
    let bytes = sable_core::transfer::encode_archive(items.iter().collect()).unwrap();
    fs::write(&path, &bytes).unwrap();
    let candidates = index::imported(dir.path());
    assert_eq!(candidates.len(), index::IMPORT_LIMIT);
    let hits = results(&candidates, "");
    assert_eq!(
        hits[0].display,
        format!("example.test/{}", index::IMPORT_LIMIT + 6)
    );
    assert!(results(&candidates, "exclude").is_empty());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::write(&path, b"broken").unwrap();
    assert!(index::imported(dir.path()).is_empty());
    assert_eq!(fs::read(path).unwrap(), b"broken");
}
