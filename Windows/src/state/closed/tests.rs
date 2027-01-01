use super::*;
use crate::session::{GroupStyle, DEFAULT};
use sable_core::split::Axis;

fn tab(space: u32, group: &str, slug: &str) -> Tab {
    Tab {
        space,
        group: group.into(),
        title: slug.into(),
        url: format!("https://example.org/{slug}"),
        ..Tab::home()
    }
}
fn capture(tabs: &[Tab], sel: usize, index: usize, group: bool, split: Option<&Node>) -> Batch {
    let mut style = GroupStyle::initial(tabs[index].space, &tabs[index].group);
    style.color = 4;
    Batch::capture(tabs, sel, index, group, style, split)
}
#[test]
fn group_restore_preserves_order_colour_pins_and_both_panes_with_fresh_ids() {
    let mut tabs = vec![
        tab(0, DEFAULT, "first"),
        tab(0, "Read", "one"),
        tab(3, "Read", "other"),
        tab(0, "Read", "two"),
        tab(0, DEFAULT, "last"),
    ];
    tabs[1].pinned = true;
    tabs[3].engine_choice = Some(Engine::Servo);
    tabs[3].return_to = Some(tabs[1].id);
    let old = (tabs[1].id, tabs[3].id);
    let tree = Node::pair(
        Axis::Down,
        Node::Leaf(Pane::Tab(old.0)),
        Node::Leaf(Pane::Tab(old.1)),
    );
    let mut history = History::default();
    history.push(capture(&tabs, 3, 1, true, Some(&tree)));
    tabs.retain(|t| t.space != 0 || t.group != "Read");
    let mut styles = vec![];
    let mut layouts = Layouts::new();
    let (i, omitted) = history
        .restore(&mut tabs, &mut styles, &mut layouts, &mut vec![], None)
        .unwrap();
    assert!(!omitted);
    assert_eq!(tabs[i].title, "two");
    assert_eq!(tabs[i].engine_choice, Some(Engine::Servo));
    assert!(tabs[1].pinned);
    assert_ne!(tabs[1].id, old.0);
    assert_ne!(tabs[i].id, old.1);
    assert_eq!(tabs[i].return_to, Some(tabs[1].id));
    assert_eq!(styles[0].color, 4);
    assert_eq!(tabs[3].space, 3);
    assert_eq!(
        layouts[&0].panes(),
        vec![Pane::Tab(tabs[1].id), Pane::Tab(tabs[i].id)]
    );
    assert!(history.0.is_empty());
}
#[test]
fn closing_a_group_recovers_all_untouched_split_sets_without_displacing_the_active_set() {
    let mut tabs: Vec<_> = ["a", "b", "c", "d", "e", "f", "g"]
        .iter()
        .map(|t| tab(0, DEFAULT, t))
        .collect();
    tabs[3].group = "Work".into();
    tabs[6].group = "Work".into();
    let leaf = |i: usize| Node::Leaf(Pane::Tab(tabs[i].id));
    let active = Node::pair(Axis::Across, leaf(0), leaf(1));
    let first = Node::pair(Axis::Across, leaf(2), leaf(3));
    let rest = Node::pair(Axis::Across, leaf(4), leaf(5));
    let second = Node::pair(Axis::Down, rest.clone(), leaf(6));
    let mut h = History::default();
    h.push(Batch::capture(
        &tabs,
        0,
        3,
        true,
        GroupStyle::initial(0, "Work"),
        [&active, &first, &second],
    ));
    tabs.retain(|t| t.group != "Work");
    let mut layouts = Layouts::from([(0, active.clone())]);
    let mut others = vec![(0, rest)];
    h.restore(&mut tabs, &mut vec![], &mut layouts, &mut others, None)
        .unwrap();
    assert_eq!(layouts[&0], active);
    assert_eq!(others.len(), 2);
    let id = |title: &str| Pane::Tab(tabs.iter().find(|t| t.title == title).unwrap().id);
    assert_eq!(others[0].1.panes(), [id("e"), id("f"), id("g")]);
    assert_eq!(others[1].1.panes(), [id("c"), id("d")]);
}

#[test]
fn undo_never_takes_a_surviving_tab_out_of_a_newer_split() {
    let mut tabs: Vec<_> = ["a", "b", "c"].iter().map(|t| tab(0, DEFAULT, t)).collect();
    let leaf = |i: usize| Node::Leaf(Pane::Tab(tabs[i].id));
    let old = Node::pair(Axis::Across, leaf(0), leaf(1));
    let new = Node::pair(Axis::Down, leaf(1), leaf(2));
    let mut h = History::default();
    h.push(capture(&tabs, 0, 0, false, Some(&old)));
    tabs.remove(0);
    let mut others = vec![(0, new.clone())];
    let mut active = Layouts::new();
    h.restore(&mut tabs, &mut vec![], &mut active, &mut others, None)
        .unwrap();
    assert!(active.is_empty());
    assert_eq!(others, vec![(0, new)]);
    assert_eq!(tabs.len(), 3);
}
#[test]
fn consecutive_undo_keeps_anchors_and_rejoins_the_recovered_group() {
    let mut tabs = vec![
        tab(2, "Read", "a"),
        tab(2, "Read", "b"),
        tab(2, "Read", "c"),
    ];
    let mut history = History::default();
    history.push(capture(&tabs, 1, 1, false, None));
    tabs.remove(1);
    history.push(capture(&tabs, 0, 0, true, None));
    tabs.clear();
    tabs.push(tab(2, "Read", "separate"));
    let mut styles = vec![];
    let mut layouts = Layouts::new();
    history
        .restore(&mut tabs, &mut styles, &mut layouts, &mut vec![], None)
        .unwrap();
    history
        .restore(&mut tabs, &mut styles, &mut layouts, &mut vec![], None)
        .unwrap();
    assert_eq!(
        tabs.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
        ["a", "b", "c", "separate"]
    );
    assert!(tabs[..3].iter().all(|t| t.group == "Read (2)"));
    assert_eq!(tabs[3].group, "Read");
}
#[test]
fn only_an_untouched_replacement_can_disappear_and_secrets_are_never_replayed() {
    for protect in [false, true] {
        let mut tabs = vec![tab(0, DEFAULT, "auth/callback?code=secret")];
        let mut closed = capture(&tabs, 0, 0, false, None);
        tabs[0] = Tab::home();
        let blank = tabs[0].id;
        closed.placeholder = Some(blank);
        let mut h = History::default();
        h.push(closed);
        let (i, omitted) = h
            .restore(
                &mut tabs,
                &mut vec![],
                &mut Layouts::new(),
                &mut vec![],
                protect.then_some(blank),
            )
            .unwrap();
        assert!(omitted && tabs[i].url.is_empty() && tabs[i].title == "New tab");
        assert_eq!(tabs.iter().any(|t| t.id == blank), protect);
    }
}
#[test]
fn an_individual_drag_does_not_relocate_a_closed_tab_into_an_unrelated_group() {
    let mut tabs = vec![
        tab(0, "Read", "a"),
        tab(0, "Read", "b"),
        tab(0, "Read", "c"),
    ];
    let mut h = History::default();
    h.push(capture(&tabs, 1, 1, false, None));
    tabs.remove(1);
    let moved = tabs[0].id;
    tabs[0].group = "Games".into();
    h.moved(moved, &GroupStyle::initial(0, "Read"), &tabs);
    tabs[1].group = "Research".into();
    let (i, _) = h
        .restore(
            &mut tabs,
            &mut vec![],
            &mut Layouts::new(),
            &mut vec![],
            None,
        )
        .unwrap();
    assert_eq!(
        (tabs[i].title.as_str(), tabs[i].group.as_str()),
        ("b", "Research")
    );
    assert_eq!(tabs[0].group, "Games");
}

#[test]
fn removing_a_space_retargets_undo_even_if_the_old_space_id_is_reused() {
    let mut tabs = vec![tab(0, "Games", "live"), tab(1, "Games", "closed")];
    let mut h = History::default();
    h.push(capture(&tabs, 1, 1, true, None));
    tabs.remove(1);
    h.move_space(1, 0);
    tabs.push(tab(1, DEFAULT, "new space"));
    let (i, _) = h
        .restore(
            &mut tabs,
            &mut vec![],
            &mut Layouts::new(),
            &mut vec![],
            None,
        )
        .unwrap();
    assert_eq!((tabs[i].space, tabs[i].group.as_str()), (0, "Games (2)"));
}
#[test]
fn undo_is_bounded_and_does_not_resurrect_a_docked_game() {
    let tabs = vec![tab(0, "Read", "one")];
    let mut h = History::default();
    let split = Node::pair(
        Axis::Down,
        Node::Leaf(Pane::Play),
        Node::Leaf(Pane::Tab(tabs[0].id)),
    );
    for _ in 0..ACTIONS + 2 {
        h.push(capture(&tabs, 0, 0, false, Some(&split)));
    }
    assert_eq!(h.0.len(), ACTIONS);
    assert!(h.0.back().unwrap().splits.is_empty());
    let huge: Vec<_> = (0..=LINKS).map(|_| tab(0, "Read", "one")).collect();
    h.push(capture(&huge, 0, 0, true, None));
    assert_eq!(h.0.len(), 1);
    assert_eq!(h.0[0].tabs.len(), LINKS + 1);
}
