//! Undo is window-local. Keep ordinary link metadata and a few stable
//! anchors, never a renderer, POST body, form data or a browsing history.
use super::*;
use crate::split::{Layouts, Node, Pane};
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
    split: Option<Node>,
    omitted: bool,
}

impl Batch {
    fn capture(
        tabs: &[Tab],
        selected: usize,
        index: usize,
        group: bool,
        style: session::GroupStyle,
        split: Option<&Node>,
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
        let split = split
            .filter(|s| {
                !s.contains(Pane::Play) && records.iter().any(|r| s.contains(Pane::Tab(r.id)))
            })
            .cloned();
        let selected = records
            .iter()
            .position(|r| r.id == tabs[selected].id)
            .or_else(|| {
                records
                    .iter()
                    .position(|r| split.as_ref().is_some_and(|s| s.contains(Pane::Tab(r.id))))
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
            split,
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
    fn recover_split(&self, tabs: &[Tab], layouts: &mut Layouts, ids: &HashMap<u64, u64>) {
        let Some(original) = &self.split else { return };
        let space = self.style.space;
        let surviving = original.remap(&|pane| match pane {
            Pane::Tab(id) if !ids.contains_key(&id) => Some(pane),
            _ => None,
        });
        if surviving.as_ref().filter(|tree| tree.count() > 1) != layouts.get(&space) {
            return;
        }
        let tree = original.remap(&|pane| match pane {
            Pane::Tab(id) => {
                let new = *ids.get(&id).unwrap_or(&id);
                tabs.iter()
                    .any(|t| t.id == new && t.space == space && t.parked.is_none())
                    .then_some(Pane::Tab(new))
            }
            Pane::Play => None,
        });
        if let Some(tree) = tree.filter(|tree| tree.count() == original.count()) {
            layouts.insert(space, tree);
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
        self.split = self.split.as_ref().and_then(|s| {
            s.remap(&|pane| match pane {
                Pane::Tab(id) => Some(Pane::Tab(new_id(id))),
                Pane::Play => None,
            })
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
            batch.split = None;
        }
    }
    fn restore(
        &mut self,
        tabs: &mut Vec<Tab>,
        styles: &mut Vec<session::GroupStyle>,
        layouts: &mut Layouts,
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
                        .is_some_and(|s| s.contains(Pane::Tab(blank))))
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
        batch.recover_split(tabs, layouts, &ids);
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
        {
            return None;
        }
        Some(Batch::capture(
            &self.tabs,
            self.sel,
            i,
            group,
            self.group_style(&tab.group),
            self.splits.get(&tab.space),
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
mod tests {
    use super::*;
    use crate::{
        session::{GroupStyle, DEFAULT},
        split::Axis,
    };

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
            .restore(&mut tabs, &mut styles, &mut layouts, None)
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
            .restore(&mut tabs, &mut styles, &mut layouts, None)
            .unwrap();
        history
            .restore(&mut tabs, &mut styles, &mut layouts, None)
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
            .restore(&mut tabs, &mut vec![], &mut Layouts::new(), None)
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
            .restore(&mut tabs, &mut vec![], &mut Layouts::new(), None)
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
        assert!(h.0.back().unwrap().split.is_none());
        let huge: Vec<_> = (0..=LINKS).map(|_| tab(0, "Read", "one")).collect();
        h.push(capture(&huge, 0, 0, true, None));
        assert_eq!(h.0.len(), 1);
        assert_eq!(h.0[0].tabs.len(), LINKS + 1);
    }
}
