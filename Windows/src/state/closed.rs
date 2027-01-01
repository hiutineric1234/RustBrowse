//! Undo is window-local. Keep ordinary link metadata and a few stable
//! anchors, never a renderer, POST body, form data or a browsing history.
use super::*;
use sable_core::split::{Layouts, Node, Pane};
use std::collections::{HashMap, VecDeque};

const ACTIONS: usize = 32;
const LINKS: usize = 512;

#[derive(Default)]
pub(super) struct History(VecDeque<Batch>);

struct Record {
    id: u64,
    link: Link,
    parent: Option<u64>,
}

pub(super) struct Batch {
    tabs: Vec<Record>,
    selected: usize,
    group: bool,
    style: session::GroupStyle,
    sibling: Option<u64>,
    preceding: Option<u64>,
    following: Option<u64>,
    index: usize,
    remaining: usize,
    placeholder: Option<u64>,
    splits: Vec<Node>,
    omitted: bool,
}

impl Batch {
    fn capture<'a>(
        tabs: &[Tab],
        selected: usize,
        index: usize,
        group: bool,
        style: session::GroupStyle,
        layouts: impl IntoIterator<Item = &'a Node>,
    ) -> Self {
        let subject = &tabs[index];
        let space = subject.space;
        let mut omitted = false;
        let mut records = Vec::new();
        let mut sibling = None;
        let mut preceding = None;
        let mut following = None;
        for (i, t) in tabs.iter().enumerate().filter(|(_, t)| t.space == space) {
            if i == index || (group && t.group == subject.group) {
                let mut link = Link::from_tab(t);
                if !t.url.is_empty() && (link.url.is_empty() || sensitive(&link.url)) {
                    link.url = String::new();
                    link.title = "New tab".into();
                    omitted = true;
                }
                records.push(Record {
                    id: t.id,
                    link,
                    parent: t.return_to,
                });
            } else {
                if i < index {
                    preceding = Some(t.id);
                } else if following.is_none() {
                    following = Some(t.id);
                }
                if t.group == subject.group && t.group != session::DEFAULT && sibling.is_none() {
                    sibling = Some(t.id);
                }
            }
        }
        // Never rebuild a game attachment. Only restore ordinary split trees
        // that actually lost a pane in this close.
        let splits: Vec<_> = layouts
            .into_iter()
            .filter(|s| {
                !s.contains(Pane::Play) && records.iter().any(|r| s.contains(Pane::Tab(r.id)))
            })
            .cloned()
            .collect();
        let selected = records
            .iter()
            .position(|r| r.id == tabs[selected].id)
            .or_else(|| {
                records
                    .iter()
                    .position(|r| splits.iter().any(|s| s.contains(Pane::Tab(r.id))))
            })
            .unwrap_or(0);
        Self {
            selected,
            group,
            style,
            sibling,
            preceding,
            following,
            index,
            remaining: tabs.len() - records.len(),
            tabs: records,
            placeholder: None,
            splits,
            omitted,
        }
    }
    fn insertion(&self, tabs: &[Tab]) -> usize {
        let find = |id| {
            tabs.iter()
                .position(|t| t.space == self.style.space && t.id == id)
        };
        // Other Spaces can occupy slots between these two anchors.
        // Keep the original slot when it is still between them.
        let before = self.following.and_then(find);
        let after = self.preceding.and_then(find).map(|n| n + 1);
        match (after, before) {
            (Some(lo), Some(hi)) if lo <= hi => self.index.clamp(lo, hi),
            (_, Some(hi)) => hi,
            (Some(lo), None) => lo,
            _ => self.index.min(tabs.len()),
        }
    }
    fn name(&self, tabs: &[Tab]) -> String {
        if self.style.name == session::DEFAULT {
            return session::DEFAULT.into();
        }
        let mut used = Vec::new();
        for t in tabs.iter().filter(|t| t.space == self.style.space) {
            if Some(t.id) == self.sibling && t.group != session::DEFAULT {
                return t.group.clone();
            }
            used.push(t.group.clone());
        }
        if self.sibling.is_some() && used.contains(&self.style.name) {
            return self.style.name.clone();
        }
        // A group with the same name could have been created since closing.
        session::distinct(&used, &self.style.name)
    }
    fn recover_split(
        &self,
        original: &Node,
        tabs: &[Tab],
        layouts: &mut Layouts,
        others: &mut Vec<(u32, Node)>,
        ids: &HashMap<u64, u64>,
    ) {
        let space = self.style.space;
        let surviving = original.remap(&|pane| match pane {
            Pane::Tab(id) if !ids.contains_key(&id) => Some(pane),
            _ => None,
        });

        let tree = original.remap(&|pane| match pane {
            Pane::Tab(id) => {
                let new = *ids.get(&id).unwrap_or(&id);
                tabs.iter()
                    .any(|t| t.id == new && t.space == space && t.parked.is_none())
                    .then_some(Pane::Tab(new))
            }
            Pane::Play => None,
        });
        let Some(tree) = tree.filter(|tree| tree.count() == original.count()) else {
            return;
        };
        // Replace only the exact layout left by this close. A resize,
        // regroup or manual exit since then takes precedence over undo.
        if let Some(rest) = surviving.filter(|t| t.count() > 1) {
            if let Some(existing) = layouts
                .get_mut(&space)
                .into_iter()
                .chain(
                    others
                        .iter_mut()
                        .filter_map(|(s, t)| (*s == space).then_some(t)),
                )
                .find(|other| **other == rest)
            {
                *existing = tree;
            }
            return;
        }
        // All but one (or all) were closed. Never take a survivor out of
        // another split the user has created in the meantime.
        if layouts
            .get(&space)
            .into_iter()
            .chain(
                others
                    .iter()
                    .filter_map(|(s, t)| (*s == space).then_some(t)),
            )
            .any(|other| other.panes().iter().any(|p| tree.contains(*p)))
        {
            return;
        }
        match layouts.entry(space) {
            std::collections::btree_map::Entry::Vacant(slot) => {
                slot.insert(tree);
            }
            std::collections::btree_map::Entry::Occupied(_) => others.push((space, tree)),
        }
    }
    fn remap(&mut self, ids: &HashMap<u64, u64>) {
        let new_id = |id: u64| ids.get(&id).copied().unwrap_or(id);
        for id in [
            &mut self.sibling,
            &mut self.preceding,
            &mut self.following,
            &mut self.placeholder,
        ] {
            *id = id.map(new_id);
        }
        for t in &mut self.tabs {
            t.parent = t.parent.map(new_id);
        }
        self.splits.retain_mut(|s| {
            let Some(mapped) = s.remap(&|pane| match pane {
                Pane::Tab(id) => Some(Pane::Tab(new_id(id))),
                Pane::Play => None,
            }) else {
                return false;
            };
            *s = mapped;
            true
        });
    }
}

impl History {
    fn push(&mut self, batch: Batch) {
        self.0.push_back(batch);
        // A single large group remains one complete undo, never a partial one.
        while self.0.len() > 1
            && (self.0.len() > ACTIONS
                || self.0.iter().map(|e| e.tabs.len()).sum::<usize>() > LINKS)
        {
            self.0.pop_front();
        }
    }
    /// An anchor follows whole-group renames, never an individual tab dragged
    /// into another group. Re-anchor to a member left behind after a move.
    pub(super) fn moved(&mut self, id: u64, old: &session::GroupStyle, tabs: &[Tab]) {
        for batch in self.0.iter_mut().filter(|e| e.sibling == Some(id)) {
            batch.style.clone_from(old);
            batch.sibling = tabs
                .iter()
                .find(|t| t.id != id && t.space == old.space && t.group == old.name)
                .map(|t| t.id);
        }
    }
    pub(super) fn move_space(&mut self, from: u32, to: u32) {
        for batch in self.0.iter_mut().filter(|e| e.style.space == from) {
            batch.style.space = to;
            batch.splits.clear();
        }
    }
    fn restore(
        &mut self,
        tabs: &mut Vec<Tab>,
        styles: &mut Vec<session::GroupStyle>,
        layouts: &mut Layouts,
        others: &mut Vec<(u32, Node)>,
        protect: Option<u64>,
    ) -> Option<(usize, bool)> {
        let mut batch = self.0.pop_back()?;
        let space = batch.style.space;
        if let Some(blank) = batch.placeholder.filter(|&id| Some(id) != protect) {
            // Remove only the untouched replacement manufactured on last close.
            // A page typed into it, a pin or a new pane makes it user-owned.
            tabs.retain(|t| {
                !(t.id == blank
                    && t.space == space
                    && t.url.is_empty()
                    && t.ticket == 0
                    && t.group == session::DEFAULT
                    && !t.pinned
                    && t.engine_choice.is_none()
                    && !layouts
                        .get(&space)
                        .is_some_and(|s| s.contains(Pane::Tab(blank)))
                    && !others
                        .iter()
                        .any(|(s, t)| *s == space && t.contains(Pane::Tab(blank))))
            });
        }
        let pos = batch.insertion(tabs);
        let name = batch.name(tabs);
        if name != session::DEFAULT {
            if let Some(style) = styles
                .iter_mut()
                .find(|s| s.space == space && s.name == name)
            {
                style.collapsed = false;
            } else {
                let mut style = batch.style.clone();
                style.name.clone_from(&name);
                if !batch.group {
                    style.collapsed = false;
                }
                styles.push(style);
            }
        }
        let mut ids = HashMap::with_capacity(batch.tabs.len());
        let mut restored = Vec::with_capacity(batch.tabs.len());
        for record in std::mem::take(&mut batch.tabs) {
            let mut t = Tab::from_link(record.link);
            t.space = space;
            t.group.clone_from(&name);
            t.return_to = record.parent;
            ids.insert(record.id, t.id);
            restored.push(t);
        }
        tabs.splice(pos..pos, restored);
        // Use fresh IDs so queued pointer/close events cannot hit reopened tabs.
        // Only intentional links between tabs and older undo entries follow them.
        for tab in tabs.iter_mut() {
            if let Some(&id) = tab.return_to.as_ref().and_then(|id| ids.get(id)) {
                tab.return_to = Some(id);
            }
        }
        for entry in &mut self.0 {
            entry.remap(&ids);
        }
        for original in &batch.splits {
            batch.recover_split(original, tabs, layouts, others, &ids);
        }
        Some((pos + batch.selected, batch.omitted))
    }
}

impl App {
    pub fn can_reopen(&self) -> bool {
        !self.private && !self.isolated && !self.closed.0.is_empty()
    }
    pub fn reopen_label(&self) -> &'static str {
        match self.closed.0.back() {
            Some(b) if b.group => "Reopen closed group",
            Some(_) => "Reopen closed tab",
            None => "Reopen last closed",
        }
    }
    pub(super) fn capture_close(&self, i: usize, group: bool) -> Option<Batch> {
        if self.private || self.isolated {
            return None;
        }
        let tab = self.tabs.get(i)?;
        if !group
            && tab.url.is_empty()
            && !tab.pinned
            && tab.group == session::DEFAULT
            && tab.engine_choice.is_none()
            && !self
                .split_sets()
                .any(|tree| tree.contains(Pane::Tab(tab.id)))
        {
            return None;
        }
        Some(Batch::capture(
            &self.tabs,
            self.sel,
            i,
            group,
            self.group_style(&tab.group),
            self.split_sets(),
        ))
    }
    pub(super) fn finish_close(&mut self, entry: Option<Batch>) {
        if let Some(mut batch) = entry {
            if self.tabs.len() > batch.remaining {
                batch.placeholder = Some(self.current().id);
            }
            self.closed.push(batch);
        }
    }
    pub(super) fn user_close_tab(&mut self, i: usize) {
        let entry = self.capture_close(i, false);
        self.close_tab(i);
        self.finish_close(entry);
    }
    pub(super) fn reopen_closed(&mut self) {
        if self.can_reopen() {
            self.leave_inline_game();
        }
        let current = self.current().id;
        let protect = edit::modified(self.edit).then_some(current);
        let Some((next, omitted)) = self.closed.restore(
            &mut self.tabs,
            &mut self.group_styles,
            &mut self.splits,
            &mut self.background_splits,
            protect,
        ) else {
            self.notice("No recently closed tabs or groups in this window.");
            return;
        };
        self.sel = self
            .tabs
            .iter()
            .position(|t| t.id == current)
            .unwrap_or(next);
        self.select(next);
        if omitted {
            self.notice("Temporary or sign-in links were restored as blank tabs.");
        }
    }
}

#[cfg(test)]
mod tests;
