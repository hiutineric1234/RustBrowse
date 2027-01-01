//! Session layouts store local ordinals, never process IDs. All active
//! and background layouts in a snapshot use the same view of tab order.
use super::sets::tab_id;
use super::*;
use std::collections::{HashMap, HashSet};

/// A single split has at most six lookups. With multiple sets build one
/// temporary index for the operation. Never cache positions across moves.
pub(super) struct Positions<'a> {
    tabs: &'a [Tab],
    by_id: Option<HashMap<u64, usize>>,
}
impl<'a> Positions<'a> {
    pub(super) fn for_sets(tabs: &'a [Tab], active: &Layouts, others: &[(u32, Node)]) -> Self {
        let by_id = (active.len() + others.len() > 1).then(|| {
            tabs.iter()
                .enumerate()
                .map(|(index, t)| (t.id, index))
                .collect()
        });
        Self { tabs, by_id }
    }

    pub(super) fn get(&self, space: u32, id: u64) -> Option<usize> {
        let i = match &self.by_id {
            Some(map) => *map.get(&id)?,
            None => self.tabs.iter().position(|t| t.id == id)?,
        };
        (self.tabs[i].space == space).then_some(i)
    }
    fn save_tree(&self, space: u32, tree: &Node) -> Option<Node> {
        let mapped = tree.remap(&|p| match p {
            Slot(id) => self.get(space, id).map(|i| Slot(i as u64)),
            // A session restore never launches another process.
            Pane::Play => None,
        })?;
        (mapped.count() > 1).then_some(mapped)
    }
}

pub(in crate::state) fn save_sets(
    active: &Layouts,
    others: &[(u32, Node)],
    tabs: &[Tab],
) -> (Layouts, Vec<(u32, Node)>) {
    let positions = Positions::for_sets(tabs, active, others);
    let save = |space: u32, tree: &Node| {
        positions
            .save_tree(space, tree)
            .map(|mapped| (space, mapped))
    };
    (
        active.iter().filter_map(|(&s, t)| save(s, t)).collect(),
        others.iter().filter_map(|(s, t)| save(*s, t)).collect(),
    )
}

fn restore(stored: &Layouts, tabs: &[Tab]) -> Layouts {
    stored
        .iter()
        .filter_map(|(&space, tree)| restore_tree(space, tree, tabs).map(|mapped| (space, mapped)))
        .collect()
}

fn restore_tree(space: u32, tree: &Node, tabs: &[Tab]) -> Option<Node> {
    if !(2..=MAX).contains(&tree.count()) {
        return None;
    }
    let ids = tree.panes();
    if ids.iter().enumerate().any(|(i, p)| ids[..i].contains(p)) {
        return None;
    }
    let mut mapped = tree.remap(&|p| match p {
        Slot(i) => tabs
            .get(usize::try_from(i).ok()?)
            .filter(|t| t.space == space)
            .map(|t| Slot(t.id)),
        Pane::Play => None,
    })?;
    mapped.set_title(tree.title().and_then(session::group_name));
    (mapped.count() == ids.len()).then_some(mapped)
}

pub(in crate::state) fn restore_sets(
    previous: &Session,
    tabs: &[Tab],
) -> (Layouts, Vec<(u32, Node)>) {
    let active = restore(&previous.layouts, tabs);
    let mut seen: HashSet<u64> = active
        .values()
        .flat_map(Node::panes)
        .filter_map(tab_id)
        .collect();
    let mut others = Vec::new();
    for (space, stored) in &previous.background_layouts {
        let Some(tree) = restore_tree(*space, stored, tabs) else {
            continue;
        };
        let ids = tree.panes();
        if ids
            .iter()
            .copied()
            .filter_map(tab_id)
            .any(|id| seen.contains(&id))
        {
            continue;
        }
        seen.extend(ids.into_iter().filter_map(tab_id));
        others.push((*space, tree));
    }
    (active, others)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_confines_sets_to_disjoint_tabs_in_the_right_space() {
        let pair = |a, b| Node::pair(Axis::Across, Node::Leaf(Slot(a)), Node::Leaf(Slot(b)));
        let mut tabs: Vec<_> = (0..7).map(|_| Tab::home()).collect();
        tabs[6].space = 1;
        let mut background = pair(2, 3);
        background.set_title(Some("  Second set   ".into()));
        let data = Session {
            layouts: Layouts::from([(0, pair(0, 1))]),
            background_layouts: vec![
                (0, pair(0, 2)),
                (0, background),
                (0, pair(2, 4)),
                (0, pair(4, 6)),
                (0, pair(4, 4)),
                (1, pair(4, 5)),
                (0, pair(4, 5)),
            ],
            ..Session::default()
        };
        let json = serde_json::to_string(&data).unwrap();
        let (active, others) = restore_sets(&serde_json::from_str(&json).unwrap(), &tabs);
        assert_eq!(active[&0].panes(), [Slot(tabs[0].id), Slot(tabs[1].id)]);
        assert_eq!(others.len(), 2);
        assert_eq!(others[0].1.title(), Some("Second set"));
        assert_eq!(others[0].1.panes(), [Slot(tabs[2].id), Slot(tabs[3].id)]);
        assert_eq!(others[1].1.panes(), [Slot(tabs[4].id), Slot(tabs[5].id)]);
    }

    #[test]
    fn four_pane_file_keeps_its_layout_and_regular_group_through_a_cold_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Session.json");
        let original = include_bytes!("../../../tests/session-four.json");
        std::fs::write(&path, original).unwrap();
        let mut session = Session::open_profile(dir.path()).unwrap();
        assert!(session.background_layouts.is_empty());
        assert!(session.saved[0].layout.is_none());
        let tabs: Vec<_> = session.open.iter().cloned().map(Tab::from_link).collect();
        assert_eq!(tabs[session.active].title, "Materials");
        assert!(tabs.iter().all(|tab| !tab.live()));

        let (layouts, others) = restore_sets(&session, &tabs);
        assert!(others.is_empty());
        let tree = &layouts[&0];
        assert_eq!(tree.panes(), [1, 3, 0, 2].map(|i| Slot(tabs[i].id)));
        assert!(!tree.follows_focus());
        assert!(tree.title().is_none());
        (session.layouts, session.background_layouts) = save_sets(&layouts, &others, &tabs);
        session.open = tabs.iter().map(session::Link::from_tab).collect();
        session.write(&path).unwrap();
        let value = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).unwrap();
        assert_eq!(value(&std::fs::read(&path).unwrap()), value(original));
    }

    #[test]
    fn regular_restart_does_not_launch_play() {
        let tabs = [Tab::home(), Tab::home()];
        let mut pair = Node::pair(
            Axis::Down,
            Node::Leaf(Pane::Play),
            Node::Leaf(Slot(tabs[0].id)),
        );
        let positions = Positions::for_sets(&tabs, &Layouts::new(), &[]);
        assert!(positions.save_tree(0, &pair).is_none());
        pair.arrange_main(Pane::Play);
        pair.set_title(Some("Play and work".into()));
        pair.split(Pane::Play, Slot(tabs[1].id), Axis::Across);
        let regular = positions.save_tree(0, &pair).unwrap();
        assert_eq!(regular.panes(), [Slot(0), Slot(1)]);
        assert_eq!(regular.title(), Some("Play and work"));
        assert!(regular.follows_focus());
        assert!(!regular.contains(Pane::Play));
        assert!(restore_tree(
            0,
            &Node::pair(Axis::Across, Node::Leaf(Slot(0)), Node::Leaf(Pane::Play)),
            &tabs
        )
        .is_none());
    }

    #[test]
    fn many_reordered_splits_match_the_original_mapping_and_recover_fresh_ids() {
        let mut tabs = Vec::new();
        let mut active = Layouts::new();
        let mut others = Vec::new();
        for batch in 0..96 {
            let space = batch % 3;
            let panes: Vec<_> = (0..MAX)
                .map(|_| {
                    let tab = Tab {
                        space,
                        ..Tab::home()
                    };
                    let pane = Slot(tab.id);
                    tabs.push(tab);
                    pane
                })
                .collect();
            let mut layout = Node::Leaf(panes[0]);
            for &p in &panes[1..] {
                assert!(layout.split(panes[0], p, Axis::Across));
            }
            layout.set_title(Some(format!("Layout {batch}")));
            layout.set_ratio(1, 3200 + batch as u16);
            if batch < 3 {
                active.insert(space, layout);
            } else {
                others.push((space, layout));
            }
        }
        tabs.rotate_left(7);
        tabs.reverse();
        let (layouts, background_layouts) = save_sets(&active, &others, &tabs);
        let reference = |space: u32, tree: &Node| {
            tree.remap(&|p| match p {
                Slot(id) => tabs
                    .iter()
                    .position(|t| t.id == id && t.space == space)
                    .map(|i| Slot(i as u64)),
                Pane::Play => None,
            })
            .unwrap()
        };
        assert_eq!(layouts.len(), active.len());
        for (space, tree) in &active {
            assert_eq!(layouts[space], reference(*space, tree));
        }
        let expected = others
            .iter()
            .map(|(s, t)| (*s, reference(*s, t)))
            .collect::<Vec<_>>();
        assert_eq!(background_layouts, expected);
        let previous = Session {
            layouts,
            background_layouts,
            ..Session::default()
        };
        let fresh = tabs
            .iter()
            .map(|t| Tab {
                space: t.space,
                ..Tab::home()
            })
            .collect::<Vec<_>>();
        let (opened, rest) = restore_sets(&previous, &fresh);
        assert_eq!(
            save_sets(&opened, &rest, &fresh),
            (previous.layouts, previous.background_layouts)
        );
        let positions = Positions::for_sets(&fresh, &opened, &rest);
        assert!(positions.get(fresh[0].space, tabs[0].id).is_none());
        assert!(positions.get(fresh[0].space + 1, fresh[0].id).is_none());
        assert_eq!(positions.get(fresh[0].space, fresh[0].id), Some(0));
    }
    #[test]
    fn layouts_round_trip_without_trusting_ordinal_or_runtime_id() {
        let tabs = [Tab::home(), Tab::home(), Tab::home()];
        let root = Node::pair(
            Axis::Across,
            Node::Leaf(Slot(tabs[0].id)),
            Node::Leaf(Slot(tabs[2].id)),
        );
        let (saved, _) = save_sets(&Layouts::from([(0, root.clone())]), &[], &tabs);
        assert_eq!(saved[&0].panes(), [Slot(0), Slot(2)]);
        let mut reopened = [Tab::home(), Tab::home(), Tab::home()];
        assert_eq!(
            restore(&saved, &reopened)[&0].panes(),
            [Slot(reopened[0].id), Slot(reopened[2].id)]
        );
        reopened[2].space = 2;
        assert!(restore(&saved, &reopened).is_empty());
        assert!(restore(&saved, &tabs[..2]).is_empty());
        let bad = Node::pair(Axis::Across, Node::Leaf(Slot(1)), Node::Leaf(Slot(1)));
        assert!(restore(&Layouts::from([(0, bad)]), &tabs).is_empty());
    }
}
