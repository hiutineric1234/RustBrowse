use super::*;

fn fixture() -> Vec<Tab> {
    [
        (0, "News"),
        (1, "News"),
        (0, DEFAULT),
        (0, "Code"),
        (0, "News"),
        (0, DEFAULT),
        (1, DEFAULT),
        (0, "Code"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (space, group))| Tab {
        space,
        group: group.into(),
        ticket: i as u64 + 1,
        last_in_space: i == 1 || i == 4,
        ..Tab::home()
    })
    .collect()
}
fn tickets(tabs: &[Tab]) -> Vec<u64> {
    tabs.iter().map(|t| t.ticket).collect()
}

#[test]
fn mixed_sets_and_collapsed_groups_have_distinct_rows_and_no_duplicate_links() {
    let tabs = fixture();
    let mut news = GroupStyle::initial(0, "News");
    news.collapsed = true;
    let styles = [news];
    let bounds = sable_core::geometry::bx(0, 0, 840, 500);
    let mut tree = Node::pair(
        sable_core::split::Axis::Across,
        Node::Leaf(Pane::Play),
        Node::Leaf(Pane::Tab(tabs[0].id)),
    );
    tree.arrange_main(Pane::Play);
    tree.split(
        Pane::Play,
        Pane::Tab(tabs[7].id),
        sable_core::split::Axis::Down,
    );
    let build = |tree: &Node| Rail::with_sets(&tabs, 7, &styles, std::iter::once(tree), bounds);
    let view = build(&tree);
    assert_eq!(view.order, [0, 7, 2, 3, 4, 5]);
    assert_eq!(
        view.rows[0].split,
        Some(SplitRow::Heading {
            count: 3,
            mixed: true,
            follows: true,
            active: true
        })
    );
    assert!(view.rows[0].header.is_none());
    assert_eq!(view.rows[1].split, Some(SplitRow::Play { main: true }));
    assert_eq!(
        view.rows[2].split,
        Some(SplitRow::Member {
            main: false,
            number: 1
        })
    );
    assert_eq!(view.current, 1);
    assert_eq!(view.compact_position(7), "Play");
    assert_eq!(view.reveal(3, 4), 0);
    assert_eq!(view.reveal(0, 2), 0);
    assert_eq!(
        view.rows.iter().filter(|row| row.header.is_some()).count(),
        2
    );
    assert!(view
        .rows
        .iter()
        .any(|row| row.index == 4 && row.header.is_some_and(|h| h.collapsed && h.count == 1)));
    tree.promote(Pane::Tab(tabs[7].id), bounds);
    let updated = build(&tree);
    let a = Pane::Tab(tabs[0].id);
    let b = Pane::Tab(tabs[7].id);
    for rail in [&view, &updated] {
        assert_eq!(rail.next_pane(&tabs, Pane::Play, true), Some(a));
        assert_eq!(rail.next_pane(&tabs, a, true), Some(b));
        assert_eq!(rail.next_pane(&tabs, b, true), Some(Pane::Play));
        assert_eq!(rail.next_pane(&tabs, Pane::Play, false), Some(b));
        assert_eq!(rail.next_pane(&tabs, a, false), Some(Pane::Play));
        assert_eq!(rail.next_pane(&tabs, Pane::Tab(tabs[1].id), true), None);
    }
    assert_eq!(updated.order, view.order);
    assert_eq!(updated.current, 3);
    assert_eq!(updated.compact_position(7), "2/6");
    assert_eq!(updated.reveal(0, 2), 2);
    assert_eq!(
        updated.rows[3].split,
        Some(SplitRow::Member {
            main: true,
            number: 2
        })
    );
    let original = Rail::build(&tabs, 7, &styles);
    assert_eq!(original.order, [0, 4, 2, 3, 7, 5]);
    assert!(original.rows.iter().all(|row| row.split.is_none()));
}

#[test]
fn interleaved_groups_and_pins_have_one_header_per_space() {
    let mut tabs = fixture();
    tabs[4].pinned = true;
    tabs[5].pinned = true;
    let view = Rail::build(&tabs, 4, &[]);
    assert_eq!(view.order, [5, 4, 0, 2, 3, 7]);
    assert_eq!(view.rows.len(), 8);
    assert_eq!(view.current, 2);
    assert_eq!(view.rows[1].header.unwrap().count, 2);
    assert_eq!(view.rows[5].header.unwrap().count, 2);
    let style = GroupStyle {
        space: 0,
        name: "News".into(),
        collapsed: true,
        color: 4,
    };
    let view = Rail::build(&tabs, 4, std::slice::from_ref(&style));
    assert_eq!(view.rows.len(), 6);
    assert_eq!(view.current, 1);
    assert_eq!(view.rows[1].color, Some(4));
    assert_eq!(view.order, [5, 4, 0, 2, 3, 7]);
    assert_eq!(view.at_slot(TabSlot::Number(2)), Some(4));
    assert_eq!(view.at_slot(TabSlot::Last), Some(7));
    assert_eq!(view.at_slot(TabSlot::Number(0)), None);
    assert_eq!(view.at_slot(TabSlot::Number(7)), None);
    for index in &view.order {
        assert_eq!(view.at_slot(view.slot_for(*index).unwrap()), Some(*index));
    }
    let other = Rail::build(&tabs, 1, &[style]);
    assert_eq!(other.order, [1, 6]);
    assert_eq!(other.rows.len(), 3);
    assert!(!other.rows[0].header.unwrap().collapsed);
}

#[test]
fn entire_group_moves_as_one_without_merging_or_switching_space() {
    let mut tabs = fixture();
    let mut sel = 4;
    let op = Reorder {
        space: 0,
        source: Source::Group("News".into()),
        destination: Destination::Near {
            id: tabs[3].id,
            after: true,
        },
    };
    Rail::build(&tabs, sel, &[])
        .relocate(&mut tabs, &mut sel, &op)
        .unwrap();
    assert_eq!(tickets(&tabs), [3, 2, 4, 8, 1, 5, 7, 6]);
    assert_eq!(sel, 5);
    assert!(tabs[sel].last_in_space);
    assert_eq!(tabs[sel].group, "News");
    assert_eq!(tabs[1].space, 1);
}

#[test]
fn only_member_can_leave_above_its_own_header() {
    let mut tabs = [
        Tab::home(),
        Tab {
            group: "Video".into(),
            ..Tab::home()
        },
        Tab::home(),
    ];
    let mut sel = 1;
    let id = tabs[1].id;
    let op = Reorder {
        space: 0,
        source: Source::Tab(id),
        destination: Destination::BeforeGroup("Video".into()),
    };
    Rail::build(&tabs, sel, &[])
        .relocate(&mut tabs, &mut sel, &op)
        .unwrap();
    assert_eq!(tabs[1].group, DEFAULT);
    assert_eq!(tabs[sel].id, id);
    assert_eq!(Rail::build(&tabs, sel, &[]).rows.len(), 3);
}

#[test]
fn stale_drops_never_apply_to_an_adjacent_or_foreign_tab() {
    let mut tabs = fixture();
    let before = tickets(&tabs);
    let mut sel = 4;
    let id = tabs[4].id;
    for (space, source, destination) in [
        (0, Source::Tab(id), Destination::Near { id, after: false }),
        (
            0,
            Source::Tab(id),
            Destination::Near {
                id: tabs[1].id,
                after: true,
            },
        ),
        (1, Source::Tab(id), Destination::Append(DEFAULT.into())),
        (
            0,
            Source::Tab(u64::MAX),
            Destination::Append(DEFAULT.into()),
        ),
        (
            0,
            Source::Group("News".into()),
            Destination::Append("Code".into()),
        ),
        (
            0,
            Source::Group(DEFAULT.into()),
            Destination::Append(DEFAULT.into()),
        ),
        (0, Source::Tab(id), Destination::Append("Closed".into())),
    ] {
        let op = Reorder {
            space,
            source,
            destination,
        };
        assert!(Rail::build(&tabs, sel, &[])
            .relocate(&mut tabs, &mut sel, &op)
            .is_none());
        assert_eq!(tickets(&tabs), before);
        assert_eq!(sel, 4);
        assert_eq!(tabs[4].group, "News");
    }
}

#[test]
fn repeated_moves_preserve_all_view_identities_and_one_selection() {
    let mut tabs = fixture();
    tabs[4].pinned = true;
    tabs[4].engine_choice = Some(crate::model::Engine::Servo);
    tabs[4].opener = Some(1);
    let mut sel = 4;
    let ids: Vec<_> = tabs.iter().map(|t| t.id).collect();
    for source in ids.iter().copied() {
        for anchor in ids.iter().copied() {
            for after in [true, false] {
                let op = Reorder {
                    space: 0,
                    source: Source::Tab(source),
                    destination: Destination::Near { id: anchor, after },
                };
                Rail::build(&tabs, sel, &[]).relocate(&mut tabs, &mut sel, &op);
                assert_eq!(tabs[sel].id, ids[4]);
                assert!(tabs[sel].pinned);
                assert_eq!(tabs[sel].opener, Some(1));
                assert_eq!(tabs[sel].engine_choice, Some(crate::model::Engine::Servo));
                assert_eq!((tabs[1].id, tabs[6].id), (ids[1], ids[6]));
                let mut all = tickets(&tabs);
                all.sort();
                assert_eq!(all, [1, 2, 3, 4, 5, 6, 7, 8]);
                assert!(tabs.iter().all(|t| ids[t.ticket as usize - 1] == t.id));
            }
        }
    }
}
