use super::*;

fn tab(id: u64, space: u32) -> Tab {
    Tab {
        id,
        space,
        ..Tab::home()
    }
}

#[test]
fn old_session_can_load_without_any_stack_data() {
    let s: session::Session = serde_json::from_str(r#"{"open":[],"active":0,"saved":[]}"#).unwrap();
    assert!(s.stacks.is_empty());
    assert!(!serde_json::to_string(&s).unwrap().contains("stacks"));
}

#[test]
fn switching_a_child_changes_only_its_pane_and_held_tabs_remain_grouped() {
    let mut tabs = [
        tab(1, 0),
        tab(2, 0),
        tab(3, 0),
        tab(4, 0),
        tab(5, 0),
        tab(6, 1),
    ];
    let mut stacks = Stacks::default();
    stacks.attach(0, 2, 3, true);
    stacks.attach(0, 3, 4, true);
    stacks.sync(&tabs, 3);
    assert_eq!(stacks.faces(&tabs, 0), [1, 4, 5]);
    assert_eq!(stacks.faces(&tabs, 1), [6]);
    assert_eq!(stacks.after(&tabs, 2), 4);
    stacks.sync(&tabs, 4);
    assert_eq!(stacks.faces(&tabs, 0), [1, 4, 5]);
    tabs[3].held_for_game = true;
    assert_eq!(stacks.faces(&tabs, 0), [1, 2, 5]);
    assert_eq!(stacks.count(3), 3);
    tabs[3].held_for_game = false;
    assert_eq!(stacks.faces(&tabs, 0), [1, 4, 5]);
    stacks.sync(&tabs, 1);
    assert_eq!(stacks.faces(&tabs, 0), [1, 2, 5]);
}

#[test]
fn close_middle_reconnects_nested_back_and_clears_torn_off_edges() {
    let tabs = [tab(11, 0), tab(22, 0), tab(33, 0), tab(44, 0)];
    let mut s = Stacks::default();
    s.attach(0, 11, 22, true);
    s.attach(0, 22, 33, true);
    s.sync(&tabs, 2);
    s.remember_forward(22, 33);
    s.remember_forward(11, 22);
    s.remember_forward(11, 33);
    assert_eq!(s.continuation(11), Some(22));
    assert_eq!(s.continuation(22), Some(33));
    assert_eq!(s.unlink(22), Some(11));
    assert_eq!(s.parent(33), Some(11));
    assert_eq!(s.group(11).unwrap().active, 33);
    assert_eq!(s.continuation(11), None);
    s.remember_forward(11, 33);
    assert_eq!(s.unlink(33), Some(11));
    assert!(!s.same(11, 33));
    assert_eq!(s.count(11), 1);
    s.attach(0, 44, 33, false);
    assert_eq!(s.parent(33), None);
    assert!(s.continuation(11).is_none());
    assert_eq!(s.unlink(44), Some(33));
    assert!(s.groups.is_empty());
}

#[test]
fn direct_drag_is_reversible_and_never_creates_an_opener() {
    let tabs = [tab(71, 0), tab(72, 0), tab(73, 0), tab(74, 0)];
    let mut s = Stacks::default();
    s.attach(0, 71, 72, true);
    s.attach(0, 72, 73, false);
    s.attach(0, 74, 72, true);
    s.attach(1, 71, 74, true);
    s.place_before(73, Some(71));
    s.place_before(71, Some(74));
    s.place_before(73, Some(73));
    s.sync(&tabs, 2);
    assert_eq!(s.group(71).unwrap().tabs, [73, 71, 72]);
    assert!(s.parent(73).is_none());
    assert_eq!(s.parent(72), Some(71));
    s.place_before(73, None);
    assert_eq!(s.group(72).unwrap().tabs, [71, 72, 73]);
    assert_eq!(s.faces(&tabs, 0), [73, 74]);
}

#[test]
fn save_uses_positions_and_restore_ignores_duplicates_cycles_and_cross_space_members() {
    let tabs = [
        tab(39, 0),
        tab(61, 0),
        tab(87, 0),
        tab(116, 1),
        tab(200, 1),
        tab(300, 0),
    ];
    let saved = [
        Stack {
            space: 0,
            tabs: vec![1, 0, 2, 0, 3, 45],
            active: 1,
            parents: vec![
                (1, 0),
                (2, 1),
                (0, 2),
                (2, 0),
                (0, 0),
                (0, 3),
                (3, 1),
                (99, 2),
            ],
        },
        Stack {
            space: 0,
            tabs: vec![1, 5],
            active: 1,
            parents: vec![],
        },
        Stack {
            space: 1,
            tabs: vec![4, 3],
            active: 77,
            parents: vec![(4, 3)],
        },
    ];
    let s = Stacks::restore(&saved, &tabs);
    assert_eq!(s.faces(&tabs, 0), [61, 300]);
    assert_eq!(s.faces(&tabs, 1), [200]);
    assert_eq!(s.parent(61), Some(39));
    assert_eq!(s.parent(87), Some(61));
    assert_eq!(s.parent(39), None);
    let disk = s.save(&tabs);
    assert_eq!(disk.len(), 2);
    assert_eq!(disk[0].tabs, [1, 0, 2]);
    assert_eq!(disk[0].parents, [(1, 0), (2, 1)]);
    assert_eq!(disk[1].active, 4);
    let other = [
        tab(7, 0),
        tab(6, 0),
        tab(5, 0),
        tab(4, 1),
        tab(3, 1),
        tab(2, 0),
    ];
    let fresh = Stacks::restore(&disk, &other);
    assert_eq!(fresh.faces(&other, 0), [6, 2]);
    assert_eq!(fresh.parent(5), Some(6));
    assert_eq!(fresh.save(&other), disk);
    assert_eq!(fresh.continuation(6), None);
}

#[test]
fn normal_sidebar_move_and_new_child_invalidate_old_continuations() {
    let mut tabs = [tab(101, 0), tab(102, 0), tab(103, 0)];
    let mut s = Stacks::default();
    s.attach(0, 101, 102, true);
    s.remember_forward(101, 102);
    s.attach(0, 101, 103, true);
    assert_eq!(s.continuation(101), None);
    s.remember_forward(101, 103);
    tabs[2].space = 1;
    s.sync(&tabs, 2);
    assert!(s.continuation(101).is_none());
    assert_eq!(s.count(101), 2);
    assert!(!s.same(101, 103));
    assert_eq!(s.faces(&tabs, 1), [103]);
    tabs[1].space = 1;
    s.sync(&tabs, 0);
    assert!(s.groups.is_empty());
}

#[test]
fn deep_stack_rejects_a_loop_without_recursion_or_changing_immediate_parents() {
    let tabs: Vec<_> = (1..=5000).map(|id| tab(id, 0)).collect();
    let mut links: Vec<_> = (1..5000).rev().map(|i| (i, i - 1)).collect();
    links.push((0, 4999));
    let saved = Stack {
        space: 0,
        tabs: (0..5000).collect(),
        active: 4999,
        parents: links,
    };
    let s = Stacks::restore(&[saved], &tabs);
    assert_eq!(s.faces(&tabs, 0), [5000]);
    assert_eq!(s.parent(1), None);
    assert_eq!(s.parent(5000), Some(4999));
    assert_eq!(s.save(&tabs)[0].parents.len(), 4999);
}
