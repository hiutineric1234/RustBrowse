//! A pane is a presentation of real tabs. WebView lifetime, opener permissions,
//! editing state and history still belong to the original tab and controller.
use super::*;
use session::CanvasStack as Stack;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct Stacks {
    groups: Vec<Stack>,
    // A single continuation per parent, set only by crossing Back. Never
    // persist this cursor or use it as a WebView window.opener permission.
    forward: HashMap<u64, u64>,
}

fn eligible(tab: &Tab) -> bool {
    !tab.held_for_game && tab.parked.is_none()
}

// Track connected components separately from the real opener edges.
// Compress paths here so even a long popup chain can be saved cheaply.
fn root(roots: &mut HashMap<u64, u64>, mut id: u64) -> u64 {
    while let Some(&next) = roots.get(&id) {
        if let Some(&grandparent) = roots.get(&next) {
            roots.insert(id, grandparent);
        }
        id = next;
    }
    id
}

// Only accept links within this stack. An old or edited file may have
// dangling indices, duplicated members or cycles. Reject those links without
// discarding any of the browser's tabs.
fn remap(source: &[Stack], find: impl Fn(u32, u64) -> Option<u64>) -> Vec<Stack> {
    let mut claimed = HashSet::new();
    let mut groups = Vec::new();
    for group in source {
        let space = group.space;
        let mut members = HashSet::new();
        let tabs: Vec<_> = group
            .tabs
            .iter()
            .filter_map(|&id| find(space, id))
            .filter(|id| !claimed.contains(id) && members.insert(*id))
            .collect();
        if tabs.len() < 2 {
            continue;
        }
        claimed.extend(tabs.iter().copied());
        let active = find(space, group.active)
            .filter(|id| members.contains(id))
            .unwrap_or(tabs[0]);
        let mut roots = HashMap::new();
        let mut parents = Vec::new();
        for &(from, to) in &group.parents {
            let (Some(child), Some(parent)) = (find(space, from), find(space, to)) else {
                continue;
            };
            if !members.contains(&child) || !members.contains(&parent) || roots.contains_key(&child)
            {
                continue;
            }
            let top = root(&mut roots, parent);
            if top != child {
                roots.insert(child, top);
                parents.push((child, parent));
            }
        }
        groups.push(Stack {
            space,
            tabs,
            active,
            parents,
        });
    }
    groups
}

impl Stacks {
    pub(in crate::state) fn restore(saved: &[Stack], tabs: &[Tab]) -> Self {
        let groups = remap(saved, |space, pos| {
            let t = tabs.get(usize::try_from(pos).ok()?)?;
            (t.space == space).then_some(t.id)
        });
        Self {
            groups,
            ..Default::default()
        }
    }

    pub(in crate::state) fn save(&self, tabs: &[Tab]) -> Vec<Stack> {
        if self.groups.is_empty() {
            return Vec::new();
        }
        let positions: HashMap<_, _> = tabs
            .iter()
            .enumerate()
            .map(|(i, t)| ((t.space, t.id), i as u64))
            .collect();
        remap(&self.groups, |space, id| {
            positions.get(&(space, id)).copied()
        })
    }

    pub(crate) fn group(&self, id: u64) -> Option<&Stack> {
        self.groups.iter().find(|g| g.tabs.contains(&id))
    }
    pub(super) fn ranks(&self, order: &[u64]) -> HashMap<u64, usize> {
        let mut ranks: HashMap<_, _> = order
            .iter()
            .copied()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        for group in &self.groups {
            if let Some(rank) = group.tabs.iter().find_map(|id| ranks.get(id).copied()) {
                ranks.extend(group.tabs.iter().map(|&id| (id, rank)));
            }
        }
        ranks
    }
    pub(crate) fn same(&self, a: u64, b: u64) -> bool {
        a == b || self.group(a).is_some_and(|g| g.tabs.contains(&b))
    }
    pub(crate) fn count(&self, id: u64) -> usize {
        self.group(id).map_or(1, |g| g.tabs.len())
    }
    pub(in crate::state) fn parent(&self, id: u64) -> Option<u64> {
        self.group(id)?
            .parents
            .iter()
            .find_map(|&(child, parent)| (child == id).then_some(parent))
    }
    pub(in crate::state) fn continuation(&self, parent: u64) -> Option<u64> {
        let &child = self.forward.get(&parent)?;
        (self.parent(child) == Some(parent)).then_some(child)
    }
    pub(in crate::state) fn clear_forward(&mut self, id: u64) {
        self.forward.remove(&id);
    }
    pub(in crate::state) fn remember_forward(&mut self, parent: u64, child: u64) {
        if self.parent(child) == Some(parent) {
            self.forward.insert(parent, child);
        }
    }

    // Reconcile all spaces, including tabs moved by the ordinary sidebar.
    // An unloaded tab remains in the stack and wakes only when selected.
    pub(in crate::state) fn sync(&mut self, tabs: &[Tab], selected: usize) {
        if self.groups.is_empty() {
            return;
        }
        let live: HashMap<_, _> = tabs.iter().map(|t| (t.id, t.space)).collect();
        let current = tabs.get(selected).map(|t| t.id);
        self.groups.retain_mut(|g| {
            let valid = |id: &u64| live.get(id) == Some(&g.space);
            g.tabs.retain(valid);
            if g.tabs.len() < 2 {
                return false;
            }
            g.parents
                .retain(|(child, parent)| valid(child) && valid(parent));
            if let Some(id) = current.filter(|id| g.tabs.contains(id)) {
                g.active = id;
            } else if !g.tabs.contains(&g.active) {
                g.active = g.tabs[0];
            }
            true
        });
        self.forward
            .retain(|a, b| live.contains_key(a) && live.contains_key(b) && live[a] == live[b]);
    }

    // Return one visible ID per pane in physical tab order. The representative
    // may change without changing pane count, position, pair or neighbours.
    pub(super) fn faces(&self, tabs: &[Tab], space: u32) -> Vec<u64> {
        let mut ids: Vec<_> = tabs
            .iter()
            .filter(|t| t.space == space && eligible(t))
            .map(|t| t.id)
            .collect();
        if self.groups.is_empty() {
            return ids;
        }
        let available: HashSet<_> = ids.iter().copied().collect();
        let mut representatives = HashMap::new();
        for g in self.groups.iter().filter(|g| g.space == space) {
            let mut members = g.tabs.iter().copied().filter(|id| available.contains(id));
            let Some(first) = members.next() else {
                continue;
            };
            let front = if available.contains(&g.active) {
                g.active
            } else {
                first
            };
            representatives.insert(first, front);
            for id in members {
                representatives.insert(id, front);
            }
        }
        let mut emitted = HashSet::new();
        ids.retain_mut(|id| {
            if let Some(&front) = representatives.get(id) {
                *id = front;
                return emitted.insert(front);
            }
            true
        });
        ids
    }

    pub(in crate::state) fn after(&self, tabs: &[Tab], id: u64) -> usize {
        let group = self
            .group(id)
            .map(|g| g.tabs.iter().copied().collect::<HashSet<_>>());
        tabs.iter()
            .rposition(|t| t.id == id || group.as_ref().is_some_and(|g| g.contains(&t.id)))
            .map_or(tabs.len(), |i| i + 1)
    }

    pub(in crate::state) fn attach(&mut self, space: u32, target: u64, id: u64, child: bool) {
        if target == id
            || self.group(id).is_some()
            || self.group(target).is_some_and(|g| g.space != space)
        {
            return;
        }
        let index = self
            .groups
            .iter()
            .position(|g| g.space == space && g.tabs.contains(&target))
            .unwrap_or_else(|| {
                self.groups.push(Stack {
                    space,
                    tabs: vec![target],
                    active: target,
                    parents: vec![],
                });
                self.groups.len() - 1
            });
        let g = &mut self.groups[index];
        g.tabs.push(id);
        if child {
            g.parents.push((id, target));
            self.forward.remove(&target);
        }
    }

    pub(super) fn place_before(&mut self, id: u64, before: Option<u64>) {
        if before == Some(id) {
            return;
        }
        let Some(g) = self.groups.iter_mut().find(|g| g.tabs.contains(&id)) else {
            return;
        };
        if before.is_some_and(|other| !g.tabs.contains(&other)) {
            return;
        }
        g.tabs.retain(|&member| member != id);
        let at = before
            .and_then(|next| g.tabs.iter().position(|&member| member == next))
            .unwrap_or(g.tabs.len());
        g.tabs.insert(at, id);
    }

    // Prefer the actual opener, then the nearest sibling. Reconnect a
    // nested child's return path if its middle tab was removed.
    pub(in crate::state) fn unlink(&mut self, id: u64) -> Option<u64> {
        let index = self.groups.iter().position(|g| g.tabs.contains(&id))?;
        let parent = self.parent(id);
        let g = &mut self.groups[index];
        let old = g.tabs.iter().position(|&member| member == id)?;
        g.tabs.remove(old);
        let next = parent.unwrap_or(g.tabs[old.saturating_sub(1)]);
        if g.active == id {
            g.active = next;
        }
        g.parents.retain_mut(|(child, owner)| {
            if *child == id {
                return false;
            }
            if *owner == id {
                let Some(p) = parent else {
                    return false;
                };
                *owner = p;
            }
            true
        });
        self.forward.retain(|&a, b| a != id && *b != id);
        if g.tabs.len() < 2 {
            self.groups.remove(index);
        }
        Some(next)
    }
}

#[cfg(test)]
mod tests;
