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
    Move(u32),
    Color(u8),
    SaveSpace,
    SelectGroup(String),
}

impl Panel {
    pub fn organizer(&self) -> bool {
        matches!(
            self,
            Self::Groups(_)
                | Self::CloseGroup(_)
                | Self::DeleteSaved(_)
                | Self::Spaces
                | Self::EditSpace(_)
                | Self::RemoveSpace(_)
        )
    }
    pub fn has_name_field(&self) -> bool {
        matches!(self, Self::Groups(false) | Self::EditSpace(_))
    }
}
impl App {
    pub fn subject_index(&self) -> Option<usize> {
        let Some(id) = self.organizing_tab else {
            return Some(self.sel);
        };
        self.tabs
            .iter()
            .position(|t| t.id == id && t.space == self.current().space)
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
            .filter(|(_, t)| t.space == space)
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
            _ => ("", "New group name"),
        };
        edit::set(hwnd, value, hint);
        if matches!(self.panel, Panel::EditSpace(_)) {
            unsafe {
                let _ = SetFocus(Some(hwnd));
            }
            edit::select_all(hwnd);
        }
    }
    fn read_name(&self) -> Option<String> {
        if !self.panel.has_name_field() {
            return None;
        }
        session::group_name(&edit::submitted_text(self.popup.as_ref()?.entry?)?)
    }
    fn target_tab(&mut self) -> Option<usize> {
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
                if self
                    .tabs
                    .iter()
                    .any(|t| t.id == id && t.space == self.current().space)
                {
                    self.organizing_tab = Some(id);
                    self.set_panel(Panel::Groups(false));
                }
            }
            Pin => {
                let Some(i) = self.target_tab() else { return };
                self.tabs[i].pinned = !self.tabs[i].pinned;
                self.manual_scroll = false;
                self.set_panel(Panel::Page);
            }
            Switch(id) => self.switch_space(id),
            NextSpace => {
                let current = self
                    .spaces
                    .iter()
                    .position(|s| s.id == self.current().space)
                    .unwrap_or(0);
                self.switch_space(self.spaces[(current + 1) % self.spaces.len()].id);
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
            Color(c) if matches!(self.panel, Panel::EditSpace(_)) => self.pending_color = c,
            Color(_) => {}
            SaveSpace => self.save_space(),
            SelectGroup(group) => {
                let Some((i, _)) = self
                    .tabs
                    .iter()
                    .enumerate()
                    .find(|(_, t)| t.group == group && t.space == self.current().space)
                else {
                    return;
                };
                self.select(if group == self.current().group {
                    self.sel
                } else {
                    i
                });
            }
        }
    }
    pub(super) fn create_group(&mut self) {
        if !matches!(self.panel, Panel::Groups(false)) {
            return;
        }
        if let Some(name) = self.read_name() {
            if self.groups().contains(&name) {
                self.notice("That group exists. Choose Move here.");
            } else {
                self.move_group(name);
            }
        } else {
            self.notice("Type a group name first.");
        }
    }
    pub(super) fn move_group(&mut self, group: String) {
        let Some(i) = self.target_tab() else { return };
        self.tabs[i].group = group;
        self.manual_scroll = false;
        self.first = 0;
        self.set_panel(Panel::Page);
    }
    pub(super) fn save_group(&mut self) {
        let Some(i) = self.target_tab() else { return };
        let used = self
            .saved
            .iter()
            .map(|t| t.name.clone())
            .collect::<Vec<_>>();
        let name = session::distinct(
            &used,
            &self
                .read_name()
                .unwrap_or_else(|| self.tabs[i].group.clone()),
        );
        let mut copy = self.session();
        copy.active = i;
        if let Some(snapshot) = copy.snapshot(name.clone()) {
            self.saved.insert(0, snapshot);
            self.set_panel(Panel::Groups(true));
            self.notice(format!("Saved {name}"));
        } else {
            self.notice("Open a page before saving this group.");
        }
    }
    pub(super) fn open_saved_group(&mut self, i: usize) {
        if let Some(snapshot) = self.saved.get(i).cloned() {
            let group = session::distinct(&self.groups(), &snapshot.name);
            let space = self.current().space;
            let active = self.tabs.len() + snapshot.active.min(snapshot.tabs.len() - 1);
            for mut link in snapshot.tabs {
                link.group = group.clone();
                link.space = space;
                self.tabs.push(Tab::from_link(link));
            }
            self.select(active);
        }
    }
    pub(super) fn close_group(&mut self, g: &str) {
        let space = self.current().space;
        let current = self.current().id;
        let tickets: std::collections::HashSet<_> = self
            .tabs
            .iter()
            .filter(|t| t.space == space && t.group == g)
            .map(|t| t.ticket)
            .collect();
        self.pending_windows
            .retain(|_, (source, _)| !tickets.contains(source));
        self.tabs.retain(|t| t.space != space || t.group != g);
        if let Some(i) = self.tabs.iter().position(|t| t.id == current) {
            self.sel = i;
            self.set_panel(Panel::Page);
        } else {
            let i = self.sibling_or_home(space, session::DEFAULT, self.sel);
            self.sel = i;
            self.select(i);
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
        for t in &mut self.tabs {
            if t.space == id {
                t.space = to;
                t.last_in_space = false;
            }
        }
        self.remember_tab();
        self.set_panel(Panel::Page);
        self.notice("Space removed. All tabs have been kept.");
    }
}
