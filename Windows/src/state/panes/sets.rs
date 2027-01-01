//! Stable split membership is independent of named tab groups. An ordinary
//! tab can be selected without evicting the current pane from its set.
use super::*;
use std::collections::HashSet;

pub(super) fn tab_id(pane: Pane) -> Option<u64> {
    match pane {
        Slot(id) => Some(id),
        Pane::Play => None,
    }
}

pub(super) fn retain_panes(
    active: &mut Layouts,
    others: &mut Vec<(u32, Node)>,
    valid: impl Fn(u32, Pane) -> bool,
) {
    let keep = |space, tree: &mut Node| {
        if tree.panes().into_iter().any(|p| !valid(space, p)) {
            let Some(clean) = tree.remap(&|p| valid(space, p).then_some(p)) else {
                return false;
            };
            *tree = clean;
        }
        tree.count() > 1
    };
    active.retain(|&space, tree| keep(space, tree));
    others.retain_mut(|(space, tree)| keep(*space, tree));
}

impl App {
    pub(in crate::state) fn select_in_split(&mut self, next: usize) {
        if self.player.is_some() || self.tabs[next].parked.is_some() {
            return;
        }
        let space = self.tabs[next].space;
        let pane = Slot(self.tabs[next].id);
        if self.splits.get(&space).is_some_and(|t| t.contains(pane)) {
            return;
        }
        let next_set = self
            .background_splits
            .iter()
            .position(|(s, tree)| *s == space && tree.contains(pane));
        if let Some(tree) = self.splits.remove(&space) {
            self.background_splits.push((space, tree));
        }
        if let Some(position) = next_set {
            let (_, tree) = self.background_splits.remove(position);
            self.splits.insert(space, tree);
        }
    }

    pub(in crate::state) fn background_panes(&self, space: u32) -> HashSet<u64> {
        self.background_splits
            .iter()
            .filter(|(s, _)| *s == space)
            .flat_map(|(_, tree)| tree.panes())
            .filter_map(tab_id)
            .collect()
    }

    pub(crate) fn split_sets(&self) -> impl Iterator<Item = &Node> {
        let space = self.current().space;
        self.splits.get(&space).into_iter().chain(
            self.background_splits
                .iter()
                .filter_map(move |(s, tree)| (*s == space).then_some(tree)),
        )
    }

    pub(in crate::state) fn take_out_of_split(&mut self, id: u64) {
        if self.split_sets().any(|t| t.contains(Slot(id))) {
            retain_panes(&mut self.splits, &mut self.background_splits, |_, p| {
                p != Slot(id)
            });
            self.select_in_split(self.sel);
            self.layout();
        }
    }

    /// Changing rail order must leave every renderer, split slot and named
    /// group intact. Resolve both endpoints again before changing membership.
    pub(in crate::state) fn drop_in_split(&mut self, from: u64, target: u64, after: Option<bool>) {
        let Some(source) = self.rail_index(from) else {
            return;
        };
        if self.tabs[source].parked.is_some() || self.tabs[source].held_for_game {
            return;
        }
        let space = self.current().space;
        let Some(set) = self
            .split_sets()
            .find(|s| s.contains(Slot(target)))
            .cloned()
        else {
            return;
        };
        let mut next = set.clone();
        let joining = !set.contains(Slot(from));
        if joining && !next.split(Slot(target), Slot(from), self.split_axis) {
            return;
        }
        let mut positions: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| next.contains(Slot(t.id)).then_some(i))
            .collect();
        if positions.len() + usize::from(next.contains(Pane::Play)) != next.count() {
            return;
        }
        let mut ids: Vec<_> = positions
            .iter()
            .map(|&i| self.tabs[i].id)
            .filter(|&id| id != from)
            .collect();
        let insert = if let Some(behind) = after {
            let Some(index) = ids.iter().position(|&id| id == target) else {
                return;
            };
            index + usize::from(behind)
        } else {
            ids.len()
        };
        ids.insert(insert, from);
        if joining {
            // Validate the new home before releasing the previous one.
            retain_panes(&mut self.splits, &mut self.background_splits, |_, p| {
                p != Slot(from)
            });
            if self.splits.get(&space) == Some(&set) {
                self.splits.insert(space, next);
            } else if let Some((_, existing)) = self
                .background_splits
                .iter_mut()
                .find(|(s, t)| *s == space && *t == set)
            {
                *existing = next;
            }
        }
        let selected = self.current().id;
        for (i, id) in positions.drain(..).zip(ids) {
            if let Some(j) = self.rail_index(id) {
                self.tabs.swap(i, j);
                if self.sel == i {
                    self.sel = j;
                } else if self.sel == j {
                    self.sel = i;
                }
            }
        }
        debug_assert_eq!(self.current().id, selected);
        self.select_in_split(self.sel);
        self.manual_scroll = false;
        self.hover = None;
        self.pressed = None;
        self.layout();
        self.restore_visible_panes();
    }

    pub(in crate::state) fn has_play_pane(&self) -> bool {
        self.splits
            .values()
            .chain(self.background_splits.iter().map(|(_, tree)| tree))
            .any(|tree| tree.contains(Pane::Play))
    }

    pub(in crate::state) fn remove_play_pane(&mut self) {
        retain_panes(&mut self.splits, &mut self.background_splits, |_, p| {
            p != Pane::Play
        });
    }
}
