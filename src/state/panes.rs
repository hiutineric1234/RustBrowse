use super::*;
use crate::split::{Axis, Command, Layouts, Node, Pane, Plan, MAX};
use Pane::Tab as Slot;

pub(super) fn restore(stored: &Layouts, tabs: &[Tab]) -> Layouts {
    stored
        .iter()
        .filter_map(|(&space, tree)| {
            if !(2..=MAX).contains(&tree.count()) {
                return None;
            }
            let ids = tree.panes();
            if ids.iter().enumerate().any(|(i, p)| ids[..i].contains(p)) {
                return None;
            }
            let mapped = tree.remap(&|p| match p {
                Slot(i) => tabs
                    .get(usize::try_from(i).ok()?)
                    .filter(|t| t.space == space)
                    .map(|t| Slot(t.id)),
                Pane::Play => None,
            })?;
            (mapped.count() == ids.len()).then_some((space, mapped))
        })
        .collect()
}
pub(super) fn save(layouts: &Layouts, tabs: &[Tab]) -> Layouts {
    layouts
        .iter()
        .filter_map(|(&space, tree)| {
            let mapped = tree.remap(&|p| match p {
                Slot(id) => tabs
                    .iter()
                    .position(|t| t.id == id && t.space == space)
                    .map(|i| Slot(i as u64)),
                // Restoring a browser session never relaunches a separate game.
                Pane::Play => None,
            })?;
            (mapped.count() > 1).then_some((space, mapped))
        })
        .collect()
}
impl App {
    pub fn split_tree(&self) -> Option<&Node> {
        self.splits.get(&self.current().space)
    }
    pub fn splitting(&self) -> bool {
        self.fullscreen.is_none()
            && self.player.is_none()
            && self.panel.shows_page()
            && self.split_tree().is_some()
    }
    pub fn split_plan(&self) -> Option<Plan> {
        if !self.splitting() {
            return None;
        }
        let left = self.rail_width();
        let top = self.header();
        Some(
            self.split_tree()?
                .plan(bx(left, top, (self.w - left).max(1), (self.h - top).max(1))),
        )
    }
    pub fn split_candidates(&self) -> Vec<usize> {
        let space = self.current().space;
        let layout = self.split_tree();
        let mut indices: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                (i != self.sel
                    && t.space == space
                    && t.parked.is_none()
                    && !layout.is_some_and(|tree| tree.contains(Slot(t.id))))
                .then_some(i)
            })
            .collect();
        indices.sort_by_key(|&i| {
            (
                self.tabs[i].group != self.current().group,
                !self.tabs[i].pinned,
            )
        });
        indices
    }
    pub(super) fn trim_splits(&mut self) {
        if self.splits.is_empty() {
            return;
        }
        let tabs = &self.tabs;
        self.splits.retain(|space, tree| {
            let valid = |p| match p {
                Slot(id) => tabs
                    .iter()
                    .any(|t| t.id == id && t.space == *space && t.parked.is_none()),
                Pane::Play => true,
            };
            if tree.panes().iter().any(|&p| !valid(p)) {
                let Some(clean) = tree.remap(&|p| valid(p).then_some(p)) else {
                    return false;
                };
                *tree = clean;
            }
            tree.count() > 1
        });
        self.select_in_split(self.sel);
    }
    pub(super) fn select_in_split(&mut self, next: usize) {
        if self.player.is_some() || self.tabs[next].parked.is_some() {
            return;
        }
        let previous = self.current().id;
        let next = &self.tabs[next];
        if let Some(tree) = self.splits.get_mut(&next.space) {
            if tree.contains(Slot(next.id)) {
                return;
            }
            let old = if tree.contains(Slot(previous)) {
                previous
            } else if let Some(id) = tree.first_tab() {
                id
            } else {
                return;
            };
            tree.replace(old, next.id);
        }
    }
    pub(super) fn restore_visible_panes(&mut self) {
        let Some(tree) = self.split_tree().filter(|_| self.splitting()) else {
            return;
        };
        let panes = tree.panes();
        for id in panes {
            let Some(i) = self.tabs.iter().position(|t| Slot(t.id) == id) else {
                continue;
            };
            let t = &self.tabs[i];
            if i == self.sel
                || t.ticket != 0
                || t.url.is_empty()
                || t.error.is_some()
                || t.parked.is_some()
            {
                continue;
            }
            let url = t.url.clone();
            let choice = self.decision_for(t, &url, self.prefs.mode);
            self.tabs[i].why = choice.reason;
            self.start_view(i, url, choice.engine);
        }
    }
    pub(super) fn focus_pane(&mut self, ticket: u64) {
        let Some(i) = self.tab_index(ticket) else {
            return;
        };
        if i == self.sel
            || !self.splitting()
            || self.minimized
            || !self.tabs[i].page.as_ref().is_some_and(|page| page.visible)
            || !self
                .split_tree()
                .is_some_and(|tree| tree.contains(Slot(self.tabs[i].id)))
        {
            return;
        }
        self.sel = i;
        self.remember_tab();
        self.manual_scroll = false;
        self.top_edit = false;
        self.update_address();
        self.pending_save = Some(Instant::now() + Duration::from_millis(500));
        self.layout();
    }
    pub(super) fn split_command(&mut self, command: Command) {
        let current = self.current().id;
        let space = self.current().space;
        let selected = Slot(current);
        match command {
            Command::Direction(axis) => {
                self.split_axis = axis;
                return;
            }
            Command::Add(id) => {
                if self.split_tree().is_some_and(|tree| tree.count() >= MAX) {
                    self.notice("Four panes are already open.");
                    return;
                }
                let i = if let Some(id) = id {
                    let Some(candidate) = self
                        .split_candidates()
                        .into_iter()
                        .find(|&i| self.tabs[i].id == id)
                    else {
                        self.notice("Choose a tab that is not already in this split.");
                        return;
                    };
                    candidate
                } else {
                    self.tabs.push(Tab {
                        space,
                        group: self.current().group.clone(),
                        ..Tab::home()
                    });
                    self.tabs.len() - 1
                };
                let tree = self.splits.entry(space).or_insert(Node::Leaf(selected));
                if !tree.split(selected, Slot(self.tabs[i].id), self.split_axis) {
                    return;
                }
                self.split_axis = if self.split_axis == Axis::Across {
                    Axis::Down
                } else {
                    Axis::Across
                };
                self.select(i);
                return;
            }
            Command::Focus(id) => {
                if self
                    .split_tree()
                    .is_some_and(|tree| tree.contains(Slot(id)))
                {
                    if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                        self.select(i);
                    }
                }
                return;
            }
            Command::Remove(p) => {
                let Some(tree) = self.split_tree() else {
                    return;
                };
                if !tree.contains(p) {
                    return;
                }
                let rest = tree.remap(&|v| (v != p).then_some(v));
                let next = rest.as_ref().and_then(Node::first_tab);
                if let Some(rest) = rest.filter(|tree| tree.count() > 1) {
                    self.splits.insert(space, rest);
                } else {
                    self.splits.remove(&space);
                }
                if p == selected {
                    if let Some(i) = self.tabs.iter().position(|t| Some(t.id) == next) {
                        self.select(i);
                        return;
                    }
                }
            }
            Command::Exit => {
                self.splits.remove(&space);
                self.split_axis = Axis::Across;
            }
            arrangement => {
                let Some(tree) = self.splits.get_mut(&space) else {
                    return;
                };
                match arrangement {
                    Command::Rotate => tree.rotate(),
                    Command::Balance => tree.balance(),
                    Command::Grid => tree.grid(),
                    Command::Swap => tree.swap(),
                    _ => return,
                }
            }
        }
        self.set_panel(Panel::Page);
        self.restore_visible_panes();
        self.layout();
    }
    pub fn divider_input(&mut self, msg: u32, x: i32, y: i32) -> bool {
        if self.drag.is_none()
            && (self.panel != Panel::Page
                || !matches!(msg, WM_LBUTTONDOWN | WM_MOUSEMOVE)
                || !self.splitting())
        {
            return false;
        }
        let bar = if let Some(drag) = self.drag {
            drag.bar
        } else if let Some(bar) = self.split_plan().and_then(|p| p.hit(x, y)) {
            bar
        } else {
            return false;
        };
        unsafe {
            let cursor = if bar.axis == Axis::Across {
                IDC_SIZEWE
            } else {
                IDC_SIZENS
            };
            SetCursor(LoadCursorW(None, cursor).ok());
            if msg == WM_LBUTTONDOWN {
                self.pressed = None;
                self.drag = Some(bar.grab(x, y));
                let _ = SetCapture(self.hwnd);
            }
            if let Some(drag) = self
                .drag
                .filter(|_| matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP))
            {
                let space = self.current().space;
                if let Some(tree) = self.splits.get_mut(&space) {
                    tree.set_ratio(drag.bar.key, drag.ratio(x, y));
                    self.layout();
                }
                if msg == WM_LBUTTONUP {
                    self.drag = None;
                    let _ = ReleaseCapture();
                    post(self.hwnd, Event::SplitChanged);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts_round_trip_without_trusting_ordinal_or_runtime_id() {
        let tabs = [Tab::home(), Tab::home(), Tab::home()];
        let root = Node::pair(
            Axis::Across,
            Node::Leaf(Slot(tabs[0].id)),
            Node::Leaf(Slot(tabs[2].id)),
        );
        let saved = save(&Layouts::from([(0, root.clone())]), &tabs);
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
