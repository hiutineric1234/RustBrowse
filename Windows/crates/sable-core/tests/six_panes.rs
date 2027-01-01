//! Layout invariants apply to both engines and the independently docked game.
use sable_core::geometry::{bx, Area};
use sable_core::split::{
    content_area, Axis, Node,
    Pane::{self, Play, Tab},
    Plan, CAPTION, MAX,
};

fn build(n: usize, follow: bool, play: bool) -> Node {
    let mut tree = Node::Leaf(Tab(0));
    for i in 1..n {
        let pane = if play && i == n - 1 {
            Play
        } else {
            Tab(i as u64)
        };
        assert!(tree.split(Tab(0), pane, Axis::Across));
        if follow {
            tree.arrange_main(Tab(0));
        }
    }
    tree
}

fn same_members(tree: &Node, expected: &[Pane]) {
    assert_eq!(tree.count(), expected.len());
    for &p in expected {
        assert!(tree.contains(p), "missing {p:?} from {tree:?}");
    }
}

fn check(plan: &Plan, bounds: Area) {
    assert_eq!(plan.dividers.len() + 1, plan.panes.len());
    let cells: Vec<_> = plan
        .panes
        .iter()
        .map(|(_, r)| *r)
        .chain(plan.dividers.iter().map(|d| d.area))
        .collect();
    let mut total = 0_i64;
    for (i, r) in cells.iter().enumerate() {
        assert!(r.w >= 0 && r.h >= 0 && r.x >= bounds.x && r.y >= bounds.y);
        assert!(r.x + r.w <= bounds.x + bounds.w && r.y + r.h <= bounds.y + bounds.h);
        for b in &cells[..i] {
            assert!(
                r.w == 0
                    || r.h == 0
                    || b.w == 0
                    || b.h == 0
                    || r.x >= b.x + b.w
                    || r.y >= b.y + b.h
                    || r.x + r.w <= b.x
                    || r.y + r.h <= b.y,
                "overlap between {r:?} and {b:?}"
            );
        }
        total += i64::from(r.w) * i64::from(r.h);
    }
    assert_eq!(total, i64::from(bounds.w) * i64::from(bounds.h));
    for d in &plan.dividers {
        if d.area.w > 0 && d.area.h > 0 {
            assert_eq!(plan.hit(d.area.mid(), d.area.cy()), Some(*d));
        }
    }
    for (_, r) in &plan.panes {
        if let Some(body) = content_area(*r) {
            assert!(
                body.h >= 1
                    && body.y + body.h == r.y + r.h
                    && r.y <= body.y
                    && body.y <= r.y + CAPTION
            );
        } else {
            assert!(r.h == 0 || r.w == 0);
        }
    }
}

#[test]
fn each_layout_preserves_every_member_and_rejects_extras() {
    assert_eq!(MAX, 6);
    for n in 2..=MAX {
        for play in [false, true] {
            for follow in [false, true] {
                let mut tree = build(n, follow, play);
                let original = tree.clone();
                let panes = tree.panes();
                assert!(!tree.split(Tab(0), *panes.last().unwrap(), Axis::Down));
                assert!(!tree.split(Tab(90), Tab(91), Axis::Across));
                if n == MAX {
                    assert!(!tree.split(Tab(0), Tab(80), Axis::Down));
                }
                assert_eq!(tree, original);
                for change in [
                    Node::balance,
                    Node::swap,
                    Node::rotate,
                    Node::grid,
                    Node::balance,
                ] {
                    change(&mut tree);
                    same_members(&tree, &panes);
                    check(&tree.plan(bx(55, 97, 883, 604)), bx(55, 97, 883, 604));
                }
            }
        }
    }
}

#[test]
fn a_focus_swap_changes_only_two_ids_even_when_the_largest_slot_is_not_first() {
    for n in 2..=MAX {
        for rect in [bx(12, 90, 1456, 721), bx(55, 86, 418, 1069)] {
            let mut tree = build(n, true, true);
            assert_eq!(tree.plan(rect).main, Some(Tab(0)));
            for share in [6100, 800, 9291, 5000] {
                tree.set_ratio(1, share);
                for pane in tree.panes() {
                    let old = tree.plan(rect);
                    let main = old.main.unwrap();
                    let main_box = old.cell(main).unwrap();
                    assert!(old
                        .panes
                        .iter()
                        .all(|(_, b)| b.w * b.h <= main_box.w * main_box.h));
                    assert_eq!(tree.promote(pane, rect), main != pane);
                    let updated = tree.plan(rect);
                    assert_eq!(updated.main, Some(pane));
                    assert_eq!(updated.dividers, old.dividers);
                    for (id, r) in old.panes {
                        let now = if id == main {
                            pane
                        } else if id == pane {
                            main
                        } else {
                            id
                        };
                        assert_eq!(updated.cell(now), Some(r));
                    }
                }
                assert!(!tree.promote(Tab(66), rect));
            }
        }
    }
}

#[test]
fn tiny_bounds_and_independent_drag_extremes_never_cross_the_gutter() {
    for follow in [false, true] {
        let mut tree = build(MAX, follow, true);
        for (w, h) in [
            (0, 0),
            (1, 2),
            (6, 6),
            (36, 23),
            (87, 180),
            (300, 150),
            (1577, 325),
            (358, 1333),
            (3840, 2160),
        ] {
            let rect = bx(61, 85, w, h);
            for _ in 0..2 {
                tree.rotate();
                let plan = tree.plan(rect);
                check(&plan, rect);
                for bar in plan.dividers {
                    for stop in [-20000, 122, 200, 1500, 19000] {
                        let drag = bar.grab(bar.area.mid(), bar.area.cy());
                        tree.set_ratio(bar.key, drag.ratio(stop, stop));
                        check(&tree.plan(rect), rect);
                    }
                }
            }
        }
    }
}

#[test]
fn portrait_freeze_preserves_dragged_geometry_and_old_sessions_remain_manual() {
    let mut tree = build(6, true, false);
    let portrait = bx(22, 33, 490, 1020);
    let landscape = bx(22, 33, 1020, 490);
    let initial = tree.plan(portrait);
    assert_eq!(initial.cell(Tab(0)).unwrap().w, portrait.w);
    assert_eq!(tree.plan(landscape).cell(Tab(0)).unwrap().h, landscape.h);
    let d = initial.dividers[0];
    assert_eq!(d.axis, Axis::Down);
    let drag = d.grab(d.area.mid(), d.area.cy());
    tree.set_ratio(d.key, drag.ratio(d.area.mid(), d.area.cy() + 80));
    let changed = tree.plan(portrait);
    assert_eq!(
        changed.cell(Tab(0)).unwrap().h,
        initial.cell(Tab(0)).unwrap().h + 80
    );
    let encoded = serde_json::to_string(&tree).unwrap();
    assert_eq!(serde_json::from_str::<Node>(&encoded).unwrap(), tree);
    tree.freeze(portrait);
    assert_eq!(tree.plan(portrait).panes, changed.panes);
    assert!(!tree.promote(Tab(3), portrait));
    let old = serde_json::to_string(&tree).unwrap();
    assert!(!old.contains("follow"));
    let restored: Node = serde_json::from_str(&old).unwrap();
    assert!(!restored.follows_focus());
    assert_eq!(tree, restored);
}

#[test]
fn closing_the_main_game_keeps_a_working_main_among_all_five_survivors() {
    let mut tree = build(MAX, true, true);
    let area = bx(0, 0, 1200, 720);
    tree.set_title(Some("Work and game".into()));
    tree.set_ratio(1, 7340);
    assert!(tree.promote(Play, area));
    let largest = tree.plan(area).cell(Play).unwrap();
    let mut closed = tree.remap(&|p| (p != Play).then_some(p)).unwrap();
    assert!(closed.follows_focus());
    assert_eq!(closed.count(), MAX - 1);
    assert!(!closed.contains(Play));
    assert_eq!(closed.title(), Some("Work and game"));
    assert_eq!(
        closed.plan(area).cell(closed.plan(area).main.unwrap()),
        Some(largest)
    );
    for pane in closed.panes() {
        closed.promote(pane, area);
        assert_eq!(closed.plan(area).main, Some(pane));
    }
}
