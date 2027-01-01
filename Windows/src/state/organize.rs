//! An organizer popup targets a stable tab, even when another page closes
//! while it is open. Groups are local to a space. A saved group is a copy.
use super::*;
use session::Space;

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Organize {
    Tab(u64),
    Pin,
    Switch(u32),
    NextSpace,
    PreviousSpace,
    Move(u32),
    Color(u8),
    SaveSpace,
    SelectGroup(String),
    ToggleGroup(String),
    EditGroup(String),
    NewTabIn(String),
    CommitGroup,
    Ungroup(String),
    Reorder(rail::Reorder),
}

impl Panel {
    pub(crate) fn tab_menu(&self) -> bool {
        matches!(self, Self::TabGroups | Self::TabSpaces)
    }
    pub fn organizer(&self) -> bool {
        matches!(
            self,
            Self::Groups(_)
                | Self::TabGroups
                | Self::TabSpaces
                | Self::EditGroup(_)
                | Self::SaveSplit
                | Self::CloseGroup(_)
                | Self::DeleteSaved(_)
                | Self::Spaces
                | Self::EditSpace(_)
                | Self::RemoveSpace(_)
        )
    }
    pub fn has_name_field(&self) -> bool {
        matches!(
            self,
            Self::FindTabs
                | Self::Groups(false)
                | Self::TabGroups
                | Self::EditSpace(_)
                | Self::EditGroup(_)
                | Self::SaveSplit
        )
    }
}
impl App {
    pub(super) fn rail_index(&self, id: u64) -> Option<usize> {
        self.tabs
            .iter()
            .position(|t| t.id == id && t.space == self.current().space)
    }
    pub fn subject_index(&self) -> Option<usize> {
        let Some(id) = self.organizing_tab else {
            return Some(self.sel);
        };
        self.rail_index(id)
    }
    pub(crate) fn space_index(&self) -> usize {
        self.spaces
            .iter()
            .position(|s| s.id == self.current().space)
            .unwrap_or(0)
    }
    /// One source of truth for arrow actions and the destination in their tooltip.
    pub(crate) fn adjacent_space(&self, previous: bool) -> Option<&Space> {
        let n = self.spaces.len();
        if n < 2 {
            return None;
        }
        let offset = if previous { n - 1 } else { 1 };
        self.spaces.get((self.space_index() + offset) % n)
    }
    pub fn current_space(&self) -> &Space {
        self.spaces
            .iter()
            .find(|s| s.id == self.current().space)
            .unwrap_or(&self.spaces[0])
    }
    pub(super) fn remember_tab(&mut self) {
        let space = self.current().space;
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            if tab.space == space {
                tab.last_in_space = index == self.sel;
            }
        }
    }
    pub(super) fn sibling_or_home(&mut self, space: u32, group: &str, index: usize) -> usize {
        if let Some((i, _)) = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.space == space && t.parked.is_none() && !t.held_for_game)
            .min_by_key(|(i, t)| (t.group != group, i.abs_diff(index)))
        {
            return i;
        }
        self.tabs.push(Tab {
            space,
            ..Tab::home()
        });
        self.tabs.len() - 1
    }
    pub(super) fn prepare_name_field(&mut self) {
        let Some(hwnd) = self.popup.as_ref().and_then(|p| p.entry) else {
            self.notice("Could not open the name field.");
            return;
        };
        let (value, hint) = match self.panel {
            Panel::EditSpace(id) => (
                self.spaces
                    .iter()
                    .find(|s| Some(s.id) == id)
                    .map_or("", |s| s.name.as_str()),
                "Space name",
            ),
            Panel::FindTabs => ("", "Search open tabs"),
            Panel::SaveSplit => (
                self.split_tree()
                    .and_then(|tree| tree.title())
                    .unwrap_or("Split view"),
                "Split name",
            ),
            Panel::EditGroup(ref name) => (name.as_deref().unwrap_or(""), "Group name"),
            _ => ("", "New group name"),
        };
        edit::set(hwnd, value, hint);
        if matches!(
            self.panel,
            Panel::EditSpace(_) | Panel::EditGroup(_) | Panel::SaveSplit | Panel::FindTabs
        ) {
            unsafe {
                let _ = SetFocus(Some(hwnd));
            }
            edit::select_all(hwnd);
        }
    }
    pub(super) fn read_name(&self) -> Option<String> {
        if !self.panel.has_name_field() || self.panel == Panel::FindTabs {
            return None;
        }
        session::group_name(&edit::submitted_text(self.popup.as_ref()?.entry?)?)
    }
    pub(super) fn target_tab(&mut self) -> Option<usize> {
        let target = self.subject_index();
        if target.is_none() {
            self.set_panel(Panel::Page);
            self.notice("This tab has already closed.");
        }
        target
    }
    pub(super) fn organize(&mut self, op: Organize) {
        use Organize::*;
        match op {
            Tab(id) => {
                if self.panel.tab_menu() && self.organizing_tab == Some(id) {
                    self.do_action(Action::ExitPanel);
                } else if self.rail_index(id).is_some() {
                    self.organizing_tab = Some(id);
                    self.set_panel(Panel::TabGroups);
                }
            }
            Pin => {
                let Some(i) = self.target_tab() else { return };
                self.tabs[i].pinned = !self.tabs[i].pinned;
                self.manual_scroll = false;
                self.set_panel(Panel::Page);
            }
            Switch(id) => self.switch_space(id),
            NextSpace | PreviousSpace => {
                if let Some(space) = self.adjacent_space(op == PreviousSpace) {
                    self.switch_space(space.id);
                }
            }
            Move(space) => {
                let Some(i) = self.target_tab() else { return };
                if self.current().space == space {
                    return;
                }
                let Some(dest) = self.spaces.iter().find(|s| s.id == space) else {
                    return;
                };
                let name = dest.name.clone();
                let from = self.tabs[i].space;
                let group = self.tabs[i].group.clone();
                // Copy the accent to a newly created destination group. An
                // existing group in that space keeps its own settings.
                if group != session::DEFAULT
                    && !self
                        .tabs
                        .iter()
                        .any(|t| t.space == space && t.group == group)
                {
                    let mut style = self.group_style(&group);
                    style.space = space;
                    style.collapsed = false;
                    self.set_group_style(style);
                }
                self.closed
                    .moved(self.tabs[i].id, &self.group_style(&group), &self.tabs);
                self.tabs[i].space = space;
                self.tabs[i].last_in_space = !self
                    .tabs
                    .iter()
                    .any(|t| t.space == space && t.last_in_space && t.id != self.tabs[i].id);
                if i == self.sel {
                    let next = self.sibling_or_home(from, &group, i);
                    self.select(next);
                } else {
                    self.set_panel(Panel::Page);
                }
                self.notice(format!("Moved tab to {name}."));
            }
            Color(c) if matches!(self.panel, Panel::EditSpace(_) | Panel::EditGroup(_)) => {
                self.pending_color = c
            }
            Color(_) => {}
            SaveSpace => self.save_space(),
            ToggleGroup(group) => self.toggle_group(group),
            NewTabIn(group) => {
                if self.groups().contains(&group) {
                    self.new_tab_in_group(group);
                }
            }
            EditGroup(group) => self.edit_group(group),
            CommitGroup => self.commit_group(),
            Ungroup(group) => self.ungroup(&group),
            Reorder(change) => self.reorder(change),
            SelectGroup(group) => {
                let Some((i, _)) = self
                    .tabs
                    .iter()
                    .enumerate()
                    .find(|(_, t)| t.group == group && t.space == self.current().space)
                else {
                    return;
                };
                self.expand_group(&group);
                self.select(if group == self.current().group {
                    self.sel
                } else {
                    i
                });
            }
        }
    }
    fn switch_space(&mut self, id: u32) {
        if !self.spaces.iter().any(|s| s.id == id) {
            return;
        }
        let target = self
            .tabs
            .iter()
            .position(|t| t.space == id && t.last_in_space)
            .unwrap_or_else(|| self.sibling_or_home(id, session::DEFAULT, 0));
        self.select(target);
    }
    fn save_space(&mut self) {
        let Panel::EditSpace(id) = self.panel else {
            return;
        };
        let Some(name) = self.read_name() else {
            self.notice("Enter a name for this space.");
            return;
        };
        if self
            .spaces
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(&name) && Some(s.id) != id)
        {
            self.notice("Choose a different space name.");
            return;
        }
        let color = self.pending_color;
        if let Some(id) = id {
            if let Some(s) = self.spaces.iter_mut().find(|s| s.id == id) {
                s.name = name;
                s.color = color;
            }
            self.set_panel(Panel::Spaces);
        } else {
            // Existing identifiers never change, including when deleting Personal.
            let id = self
                .spaces
                .iter()
                .map(|s| s.id)
                .max()
                .and_then(|n| n.checked_add(1))
                .unwrap_or_else(|| {
                    (0..u32::MAX)
                        .find(|id| !self.spaces.iter().any(|s| s.id == *id))
                        .unwrap()
                });
            self.spaces.push(Space { id, name, color });
            self.switch_space(id);
        }
    }
    pub fn space_destination(&self, id: u32) -> Option<&Space> {
        self.spaces
            .iter()
            .find(|s| s.id == self.current().space && s.id != id)
            .or_else(|| self.spaces.iter().find(|s| s.id != id))
    }
    pub(super) fn remove_space(&mut self, id: u32) {
        let Some(to) = self.space_destination(id).map(|s| s.id) else {
            return;
        };
        if !self.spaces.iter().any(|s| s.id == id) {
            return;
        }
        self.spaces.retain(|s| s.id != id);
        self.canvas_views.remove(&id);
        self.closed.move_space(id, to);
        merge_space(&mut self.tabs, &mut self.group_styles, id, to);
        self.remember_tab();
        self.set_panel(Panel::Page);
        self.notice("Space removed. All tabs have been kept.");
    }
}

/// When a space is removed, two independently named groups must not
/// silently become a single group just because they shared a label.
fn merge_space(tabs: &mut [Tab], styles: &mut Vec<session::GroupStyle>, from: u32, to: u32) {
    use std::collections::{HashMap, HashSet};
    let mut used: HashSet<String> = tabs
        .iter()
        .filter(|t| t.space == to)
        .map(|t| t.group.clone())
        .collect();
    let mut moved = HashMap::<String, String>::new();
    for t in tabs.iter_mut().filter(|t| t.space == from) {
        t.space = to;
        t.last_in_space = false;
        if t.group != session::DEFAULT {
            let original = &t.group;
            let name = moved.entry(original.clone()).or_insert_with(|| {
                let name = session::reserve_name(&mut used, original);
                let mut style = styles
                    .iter()
                    .find(|s| s.space == from && s.name == *original)
                    .cloned()
                    .unwrap_or_else(|| session::GroupStyle::initial(from, original));
                style.name.clone_from(&name);
                style.space = to;
                styles.push(style);
                name
            });
            t.group.clone_from(name);
        }
    }
    styles.retain(|s| s.space != from);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removing_a_space_preserves_both_same_named_groups_and_their_colors() {
        let mut tabs = [
            (0, "Reading"),
            (1, "Reading"),
            (1, "Reading"),
            (0, "Reading (2)"),
            (1, session::DEFAULT),
        ]
        .map(|(space, name)| Tab {
            space,
            group: name.into(),
            ..Tab::home()
        });
        let style = |space, color| session::GroupStyle {
            space,
            color,
            name: "Reading".into(),
            collapsed: space == 1,
        };
        let mut styles = vec![style(0, 2), style(1, 4)];
        merge_space(&mut tabs, &mut styles, 1, 0);
        assert!(tabs.iter().all(|t| t.space == 0));
        assert_eq!(tabs[0].group, "Reading");
        assert_eq!(tabs[1].group, "Reading (3)");
        assert_eq!(tabs[2].group, "Reading (3)");
        assert_eq!(tabs[3].group, "Reading (2)");
        assert_eq!(tabs[4].group, session::DEFAULT);
        assert_eq!(styles.len(), 2);
        assert!(styles
            .iter()
            .any(|g| g.space == 0 && g.name == "Reading (3)" && g.collapsed && g.color == 4));
        assert_eq!(styles[0], style(0, 2));
    }
}
