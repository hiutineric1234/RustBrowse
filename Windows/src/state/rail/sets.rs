//! A split is a temporary view of live tabs, independent of a group's
//! name, collapse state or color. Keep row positions stable on focus swaps.
use super::*;

pub(super) struct Sections<'a> {
    lookup: HashMap<u64, usize>,
    blocks: Vec<(&'a Node, Vec<usize>)>,
}

impl Rail {
    pub(crate) fn play_is_main(&self) -> bool {
        matches!(
            self.rows.get(self.current).and_then(|row| row.split),
            Some(SplitRow::Play { main: true })
        )
    }

    /// Count tabs, never headings. Collapsing a group or adding a split
    /// section cannot turn six open tabs into seven.
    pub(crate) fn compact_position(&self, selected: usize) -> String {
        if self.play_is_main() {
            return "Play".into();
        }
        let count = self.order.len();
        self.order
            .iter()
            .position(|&i| i == selected)
            .map_or_else(|| count.to_string(), |i| format!("{}/{count}", i + 1))
    }

    /// Reveal the heading along with its members when a whole set fits in the
    /// viewport. Manual scrolling and short viewports still follow one row.
    pub(crate) fn reveal(&self, first: usize, slots: usize) -> usize {
        let current = self.current;
        if self.rows.get(current).is_some_and(|r| r.split.is_some()) {
            if let Some((start, count)) =
                self.rows[..=current]
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(i, r)| match r.split {
                        Some(SplitRow::Heading { count, .. }) => Some((i, count)),
                        _ => None,
                    })
            {
                if count < slots {
                    return first
                        .min(start)
                        .max((start + 1 + count).saturating_sub(slots));
                }
            }
        }
        first.min(current).max((current + 1).saturating_sub(slots))
    }
}

impl<'a> Sections<'a> {
    pub(super) fn collect(sets: impl Iterator<Item = &'a Node>) -> Self {
        let mut lookup = HashMap::new();
        let mut blocks = Vec::new();
        for tree in sets {
            for pane in tree.panes() {
                if let Pane::Tab(id) = pane {
                    lookup.insert(id, blocks.len());
                }
            }
            blocks.push((tree, Vec::new()));
        }
        Self { lookup, blocks }
    }
    pub(super) fn include(&mut self, id: u64, index: usize) -> bool {
        let Some(&position) = self.lookup.get(&id) else {
            return false;
        };
        self.blocks[position].1.push(index);
        true
    }
    pub(super) fn append(
        mut self,
        rows: &mut Vec<Row>,
        order: &mut Vec<usize>,
        tabs: &[Tab],
        sel: usize,
        bounds: Area,
    ) -> usize {
        let mut current = 0;
        self.blocks
            .sort_by_key(|(_, members)| members.first().copied());
        for (tree, members) in self.blocks {
            let Some(&first) = members.first() else {
                continue;
            };
            let follows = tree.follows_focus();
            let active = members.contains(&sel);
            let mixed = tree.contains(Pane::Play);
            let main = if follows {
                tree.plan(bounds).main
            } else {
                None
            };
            let anchor = members
                .iter()
                .copied()
                .find(|&i| Some(Pane::Tab(tabs[i].id)) == main)
                .unwrap_or(first);
            let row = |index, split| Row {
                index,
                split: Some(split),
                header: None,
                color: None,
            };
            rows.push(row(
                anchor,
                SplitRow::Heading {
                    count: tree.count(),
                    mixed,
                    follows,
                    active,
                },
            ));
            if mixed {
                if active && main == Some(Pane::Play) {
                    current = rows.len();
                }
                rows.push(row(
                    anchor,
                    SplitRow::Play {
                        main: main == Some(Pane::Play),
                    },
                ));
            }
            for (n, index) in members.into_iter().enumerate() {
                if index == sel && main != Some(Pane::Play) {
                    current = rows.len();
                }
                let is_main = Some(Pane::Tab(tabs[index].id)) == main;
                rows.push(row(
                    index,
                    SplitRow::Member {
                        main: is_main,
                        number: n + 1,
                    },
                ));
                order.push(index);
            }
        }
        current
    }
}
