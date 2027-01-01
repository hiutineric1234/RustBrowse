//! Group editing never navigates a live page. Only creating a blank tab or
//! explicitly opening a saved group selects a new tab.
use super::{
    rail::{Destination, Reorder, Source},
    session::{GroupStyle, DEFAULT},
    *,
};

impl App {
    pub fn groups(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        self.tabs
            .iter()
            .filter(|t| t.space == self.current().space && seen.insert(t.group.as_str()))
            .map(|t| t.group.clone())
            .collect()
    }
    pub fn group_choices(&self) -> Vec<String> {
        let mut groups = self.groups();
        if self.panel == Panel::TabGroups {
            let current = self.subject_index().map(|i| self.tabs[i].group.as_str());
            groups.retain(|name| name != DEFAULT && Some(name.as_str()) != current);
            if current.is_some_and(|name| name != DEFAULT) {
                groups.insert(0, DEFAULT.into());
            }
        }
        groups
    }
    pub fn group_style(&self, name: &str) -> GroupStyle {
        let space = self.current().space;
        self.group_styles
            .iter()
            .find(|g| g.space == space && g.name == name)
            .cloned()
            .unwrap_or_else(|| GroupStyle::initial(space, name))
    }
    pub(super) fn next_group_color(&self) -> u8 {
        let used: std::collections::HashSet<_> = self
            .groups()
            .iter()
            .filter(|name| *name != DEFAULT)
            .map(|n| self.group_style(n).color)
            .collect();
        (0..session::PALETTE_SIZE)
            .find(|c| !used.contains(c))
            .unwrap_or(0)
    }
    pub(super) fn set_group_style(&mut self, style: GroupStyle) {
        if style.name == DEFAULT {
            return;
        }
        if let Some(g) = self
            .group_styles
            .iter_mut()
            .find(|g| g.space == style.space && g.name == style.name)
        {
            *g = style;
        } else {
            self.group_styles.push(style);
        }
    }
    pub(super) fn prune_group_styles(&mut self) {
        if self.group_styles.is_empty() {
            return;
        }
        let groups: std::collections::HashSet<_> = self
            .tabs
            .iter()
            .map(|t| (t.space, t.group.as_str()))
            .collect();
        self.group_styles
            .retain(|g| groups.contains(&(g.space, g.name.as_str())));
    }
    pub(super) fn expand_group(&mut self, group: &str) {
        let space = self.current().space;
        if let Some(style) = self
            .group_styles
            .iter_mut()
            .find(|g| g.space == space && g.name == group)
        {
            style.collapsed = false;
        }
    }
    pub(super) fn toggle_group(&mut self, group: String) {
        if group == DEFAULT || !self.groups().contains(&group) {
            return;
        }
        let mut style = self.group_style(&group);
        style.collapsed = !style.collapsed;
        self.set_group_style(style);
        // Preserve the scroll anchor even when collapsing the selected tab.
        self.manual_scroll = true;
        self.hover = None;
    }
    pub(super) fn edit_group(&mut self, group: String) {
        if group == DEFAULT {
            return;
        }
        let Some(i) = self
            .tabs
            .iter()
            .position(|t| t.space == self.current().space && t.group == group)
        else {
            return;
        };
        self.organizing_tab = Some(if self.current().group == group {
            self.current().id
        } else {
            self.tabs[i].id
        });
        self.set_panel(Panel::EditGroup(Some(group)));
    }
    fn available_group_name(&mut self, original: Option<&str>) -> Option<String> {
        let Some(name) = self.read_name() else {
            self.notice("Type a group name first.");
            return None;
        };
        if name == DEFAULT || (original != Some(&name) && self.groups().contains(&name)) {
            self.notice(if name == DEFAULT {
                "Main is reserved for ungrouped tabs."
            } else {
                "That group already exists. Choose a different name."
            });
            return None;
        }
        Some(name)
    }
    pub(super) fn commit_group(&mut self) {
        let Panel::EditGroup(original) = self.panel.clone() else {
            return;
        };
        let Some(name) = self.available_group_name(original.as_deref()) else {
            return;
        };
        let mut style = self.group_style(&name);
        let editing = original.is_some();
        if let Some(original) = original {
            if !self.groups().contains(&original) {
                self.set_panel(Panel::Page);
                self.notice("The group has already closed.");
                return;
            }
            style.collapsed = self.group_style(&original).collapsed;
            for tab in &mut self.tabs {
                if tab.space == style.space && tab.group == original {
                    tab.group.clone_from(&name);
                }
            }
        }
        style.color = self.pending_color;
        self.set_group_style(style);
        if editing {
            self.set_panel(Panel::Page);
        } else {
            self.new_tab_in_group(name);
        }
    }
    pub(super) fn ungroup(&mut self, group: &str) {
        if group == DEFAULT || self.panel != Panel::EditGroup(Some(group.into())) {
            return;
        }
        self.normalize_space();
        let space = self.current().space;
        for tab in &mut self.tabs {
            if tab.space == space && tab.group == group {
                tab.group = DEFAULT.into();
            }
        }
        self.set_panel(Panel::Page);
    }
    pub(super) fn create_group(&mut self) {
        if !matches!(self.panel, Panel::Groups(false) | Panel::TabGroups) {
            return;
        }
        let Some(i) = self.target_tab() else {
            return;
        };
        let Some(name) = self.available_group_name(None) else {
            return;
        };
        let mut style = self.group_style(&name);
        style.color = self.next_group_color();
        self.set_group_style(style);
        let old = self.group_style(&self.tabs[i].group);
        self.tabs[i].group = name;
        self.closed.moved(self.tabs[i].id, &old, &self.tabs);
        self.manual_scroll = false;
        self.set_panel(Panel::Page);
    }
    pub(super) fn move_group(&mut self, group: String) {
        let Some(i) = self.target_tab() else {
            return;
        };
        if self.tabs[i].group != group {
            self.reorder(Reorder {
                space: self.current().space,
                source: Source::Tab(self.tabs[i].id),
                destination: Destination::Append(group),
            });
        }
        self.manual_scroll = false;
        self.set_panel(Panel::Page);
    }
    pub(super) fn save_group(&mut self) {
        let Some(i) = self.target_tab() else { return };
        let used = self
            .saved()
            .iter()
            .map(|t| t.name.clone())
            .collect::<Vec<_>>();
        let name = session::distinct(
            &used,
            &self
                .read_name()
                .unwrap_or_else(|| self.tabs[i].group.clone()),
        );
        let mut copy = self.live_session();
        copy.active = i;
        if let Some(mut snapshot) = copy.snapshot(name.clone()) {
            if matches!(self.panel, Panel::EditGroup(Some(_))) {
                snapshot.color = Some(self.pending_color);
            }
            self.store.insert(snapshot);
            self.set_panel(Panel::Groups(true));
            self.notice(format!("Saved {name}"));
        } else {
            self.notice("Open a page before saving this group.");
        }
    }
    pub(super) fn open_saved_group(&mut self, i: usize) {
        if let Some(snapshot) = self.saved().get(i).cloned() {
            let mut used = self.groups();
            used.push(DEFAULT.into());
            if snapshot.layout.is_some() {
                used.extend(
                    self.split_sets()
                        .filter_map(|tree| tree.title().map(str::to_owned)),
                );
            }
            let group = session::distinct(&used, &snapshot.name);
            let space = self.current().space;
            if snapshot.tabs.is_empty() {
                return;
            }
            let requested = snapshot.layout.as_ref();
            let mixed = requested.is_some_and(|t| t.contains(split::Pane::Play));
            if mixed && (self.game.opening() || self.game.paired) {
                self.set_panel(Panel::Page);
                self.notice("Pop Play out of its current split before opening this one.");
                return;
            }
            let first = self.tabs.len();
            let active = first + snapshot.active.min(snapshot.tabs.len() - 1);
            for mut link in snapshot.tabs {
                link.group = if requested.is_some() {
                    DEFAULT.to_owned()
                } else {
                    group.clone()
                };
                link.space = space;
                self.tabs.push(Tab::from_link(link));
            }
            if let Some(layout) = requested {
                // A split already has its own name and heading. Creating an
                // additional normal group here would make Close group target
                // panes hidden from that group's visible tab list.
                self.open_saved_split(layout, first, active, group);
            } else {
                let mut style = self.group_style(&group);
                if let Some(color) = snapshot.color {
                    style.color = color;
                }
                style.collapsed = false;
                self.set_group_style(style);
                self.select(active);
            }
        }
    }
    /// The rail lists each tab once. Include hidden split membership in the
    /// confirmation so closing a group cannot surprise the user.
    pub(crate) fn group_close_counts(&self, name: &str) -> (usize, usize) {
        let space = self.current().space;
        let other = self.background_panes(space);
        let main = self.split_tree();
        self.tabs
            .iter()
            .filter(|t| t.space == space && t.group == name)
            .fold((0, 0), |(count, shown), t| {
                let split = other.contains(&t.id)
                    || main.is_some_and(|tree| tree.contains(split::Pane::Tab(t.id)));
                (count + 1, shown + usize::from(split))
            })
    }
    pub(super) fn close_group(&mut self, g: &str) {
        let space = self.current().space;
        let Some(first) = self
            .tabs
            .iter()
            .position(|t| t.space == space && t.group == g)
        else {
            self.set_panel(Panel::Page);
            return;
        };
        let closed = self.capture_close(first, true);
        let current = self.current().id;
        let tickets: std::collections::HashSet<_> = self
            .tabs
            .iter()
            .filter(|t| t.space == space && t.group == g)
            .map(|t| t.ticket)
            .collect();
        self.renderer
            .pending_windows
            .retain(|_, (source, _, _)| !tickets.contains(source));
        self.tabs.retain(|t| t.space != space || t.group != g);
        if let Some(i) = self.tabs.iter().position(|t| t.id == current) {
            self.sel = i;
            self.set_panel(Panel::Page);
        } else {
            let i = self.sibling_or_home(space, session::DEFAULT, self.sel);
            self.sel = i;
            self.select(i);
        }
        self.finish_close(closed);
    }
}
