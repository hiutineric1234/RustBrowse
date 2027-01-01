use super::*;

fn selected(text: &str, lo: usize, hi: usize) -> Anchor {
    Anchor::at(&text.encode_utf16().collect::<Vec<_>>(), lo, hi).unwrap()
}
#[test]
fn floating_ime_can_match_even_when_the_editor_is_empty() {
    let anchor = selected("", 0, 0);
    let input = anchor.query(
        "",
        ImeText {
            composition: "hoeng".into(),
            reading: "hoeng1".into(),
            candidates: vec!["香".into(), "鄉".into()],
        },
    );
    assert!(input.composing);
    assert_eq!(input.text, "hoeng");
    assert_eq!(input.alternatives, ["hoeng1", "香", "鄉"]);
}
#[test]
fn selecting_the_original_url_does_not_prefix_an_ime_query() {
    let before = "https://example.test/guide";
    let a = selected(before, 0, before.len());
    for editor in [before, "", "香"] {
        let query = a.query(
            editor,
            ImeText {
                composition: "香".into(),
                ..Default::default()
            },
        );
        assert_eq!(query.text, "香");
        assert!(query.alternatives.is_empty());
    }
}
#[test]
fn inline_preedit_and_candidates_do_not_duplicate_a_partial_commit() {
    let a = selected("去🚢行", 3, 3);
    assert!(Anchor::at(&"去🚢行".encode_utf16().collect::<Vec<_>>(), 2, 2).is_none());
    let mut ime = ImeText {
        composition: "gong".into(),
        ..Default::default()
    };
    ime.candidate("港".into());
    let q = a.query("去🚢香gong行", ime);
    assert_eq!(q.text, "去🚢香gong行");
    assert_eq!(q.alternatives, ["去🚢香港行"]);
}
#[test]
fn opaque_ime_keeps_unselected_prefix_or_recent_results_available() {
    let q = selected("香港", 1, 2).query("香港", ImeText::default());
    assert_eq!(q.text, "香");
    assert!(q.composing);
    let q = selected("", 0, 0).query("", ImeText::default());
    assert!(q.text.is_empty() && q.composing);
    assert_ne!(q.composing, Query::committed(String::new()).composing);
}
#[test]
fn tentative_strings_are_clean_bounded_and_unique() {
    let mut text = ImeText::default();
    for s in [
        "",
        "a\nb",
        "a\u{202e}b",
        &"a".repeat(MAX + 1),
        "港",
        "港",
        "香",
        "島",
        "路",
    ] {
        text.candidate(s.into())
    }
    assert_eq!(text.candidates, ["港", "香", "島"]);
    let q = Anchor::default().query("港", text);
    assert_eq!(q.text, "港");
    assert_eq!(q.alternatives, ["香", "島"]);
}
