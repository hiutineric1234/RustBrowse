//! Public contracts used by saved Windows sessions and the Android library.
use sable_core::{
    address::{HomeSite, Search},
    engine::{Engine, Mode, SitePolicy},
    geometry::bx,
    library::Data,
    split::{Layouts, Pane},
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

fn persisted<T: DeserializeOwned + Serialize>(fixture: Value) -> T {
    let value: T = serde_json::from_value(fixture.clone()).unwrap();
    assert_eq!(serde_json::to_value(&value).unwrap(), fixture);
    value
}

#[test]
fn stored_preferences_and_split_positions_keep_their_wire_names() {
    assert_eq!(persisted::<Mode>(json!("Lite")), Mode::Lite);
    assert_eq!(persisted::<Engine>(json!("Chromium")), Engine::Chromium);
    assert_eq!(persisted::<Search>(json!("DuckDuckGo")), Search::DuckDuckGo);
    let site: HomeSite = persisted(json!({"title":"閱讀","url":"https://example.org/"}));
    assert_eq!(site.title, "閱讀");
    let layouts: Layouts = persisted(json!({"3":{"Branch":{
        "axis":"Across","share":3600,
        "first":{"Leaf":{"Tab":1}},"second":{"Leaf":{"Tab":0}}
    }}}));
    assert_eq!(layouts[&3].panes(), [Pane::Tab(1), Pane::Tab(0)]);
    let plan = layouts[&3].plan(bx(0, 0, 1440, 900));
    assert!(plan.content(1).unwrap().w < plan.content(0).unwrap().w);
}

#[test]
fn library_v1_keeps_tombstones_separate_by_record_kind() {
    let data: Data = persisted(json!({"version":1,"items":[
        {"kind":"tab","url":"https://example.org/","title":"遊戲","stamp":42,"deleted":false},
        {"kind":"bookmark","url":"https://example.org/","title":"遊戲","stamp":42,"deleted":false}
    ]}));
    let change: Data = persisted(json!({"version":1,"items":[
        {"kind":"tab","url":"https://example.org/","title":"","stamp":42,"deleted":true}
    ]}));
    let merged = data.merged(&change).unwrap();
    assert_eq!(merged.active("bookmark").len(), 1);
    assert!(merged.active("tab").is_empty());
    assert_eq!(merged.merged(&data).unwrap(), merged);
    assert_eq!(merged, change.merged(&data).unwrap());
}

#[test]
fn tab_overrides_are_local_and_chromium_off_remains_global() {
    use Engine::{Chromium, Servo};
    for rule in [None, Some(Chromium), Some(Servo)] {
        let site = SitePolicy {
            rule,
            has_extensions: true,
            prefer_chromium: true,
            servo_failed: true,
        };
        for mode in [Mode::Auto, Mode::Chromium] {
            assert_eq!(site.for_tab(mode, None, false).engine, Chromium);
            assert_eq!(site.for_tab(mode, Some(Servo), false).engine, Servo);
            assert_eq!(site.for_tab(mode, Some(Servo), true).engine, Chromium);
            assert_eq!(site.for_tab(mode, Some(Chromium), true).engine, Chromium);
        }
        for choice in [None, Some(Chromium), Some(Servo)] {
            assert_eq!(site.for_tab(Mode::Lite, choice, true).engine, Servo);
        }
    }
    let forced = SitePolicy {
        rule: Some(Servo),
        has_extensions: true,
        ..Default::default()
    };
    assert_eq!(forced.for_tab(Mode::Auto, None, true).engine, Servo);
    assert_eq!(forced.decide(Mode::Chromium).engine, Chromium);
}
