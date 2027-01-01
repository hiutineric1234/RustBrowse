//! The tab's menu always acts on its stable ID. Opening it on a background
//! tab must not select the tab or start a suspended browser engine.
use super::organizer::{accent, ROW, TAB_SPLIT_ROW};
use super::*;
use crate::state::Organize as O;
use sable_core::split::{Command as Split, Pane, MAX};

impl App {
    /// A background tab is identified by ID, independent of the selected
    /// one. The split command revalidates membership and capacity on click.
    fn tab_split_offer(&self, i: usize) -> (&'static str, Option<Action>) {
        let tab = &self.tabs[i];
        let pane = Pane::Tab(tab.id);
        let active = self.split_tree();
        let (label, cmd) = if active.is_some_and(|tree| tree.contains(pane)) {
            ("Remove from split", Split::Remove(pane))
        } else if self.split_sets().any(|tree| tree.contains(pane)) {
            ("Open this tab’s split", Split::OpenSet(tab.id))
        } else if self.sel == i {
            return ("Split view…", Some(Action::Show(Panel::Split)));
        } else if tab.held_for_game || tab.parked.is_some() {
            return ("Return this tab from Play to split it", None);
        } else if active.is_some_and(|tree| tree.count() >= MAX) {
            return ("This split is full", None);
        } else {
            (
                if active.is_some() {
                    "Add to split"
                } else {
                    "Split with current tab"
                },
                Split::Add(Some(tab.id)),
            )
        };
        (label, Some(Action::Split(cmd)))
    }
    fn tab_split_button(&mut self, p: &mut Canvas, w: i32, i: usize) {
        let (label, action) = self.tab_split_offer(i);
        let rect = bx(14, 122, w - 28, TAB_SPLIT_ROW - 7);
        let enabled = action.is_some();
        let keep_open = matches!(action, Some(Action::Split(Split::Remove(_))));
        let hot = action.is_some_and(|op| self.target(rect, op));
        if hot {
            p.rounded(rect, 8, self.colors.hover);
        }
        let ink = if enabled {
            self.fg()
        } else {
            self.colors.muted
        };
        p.icon(
            "split",
            rect.x + 18,
            rect.cy(),
            if enabled { self.colors.accent } else { ink },
        );
        let hint = if keep_open && w >= 385 { 135 } else { 0 };
        p.control_label(
            bx(rect.x + 39, rect.y, rect.w - 49 - hint, rect.h),
            label,
            14,
            false,
            ink,
        );
        if hint != 0 {
            p.text(
                bx(rect.x + rect.w - hint, rect.y, hint, rect.h),
                "Keep tab open",
                12,
                false,
                self.colors.muted,
                true,
            );
        }
    }
    pub(super) fn tab_actions_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let Some(i) = self.subject_index() else {
            p.text(
                bx(18, 14, w - 73, 32),
                "This tab has closed.",
                15,
                true,
                self.fg(),
                false,
            );
            return;
        };
        let moving = self.panel == Panel::TabSpaces;
        if moving {
            self.icon_button(
                p,
                bx(9, 7, 34, 32),
                "back",
                Action::Show(Panel::TabGroups),
                false,
            );
            p.text(
                bx(53, 5, w - 101, 35),
                "Move to space",
                16,
                true,
                self.fg(),
                false,
            );
        }
        let tab = &self.tabs[i];
        let title = tab.display_title();
        let grouped = tab.group != crate::session::DEFAULT;
        let pinned = tab.pinned;
        let top = if moving { 43 } else { 9 };
        self.tab_symbol(p, tab, (29, top + 21), self.field(), self.space_ink());
        let title_area = bx(52, top, w - 100, 42);
        if !p.tab_title(
            title_area,
            bx(52, top, w - 100, 22),
            title,
            self.prefs.tab_font,
            true,
            self.fg(),
        ) {
            let detail = if tab.url.is_empty() {
                "Sable".into()
            } else {
                self.tab_detail(tab)
            };
            p.tab_label(
                bx(52, top + 22, w - 80, 20),
                &detail,
                self.prefs.tab_font,
                12,
                false,
                self.colors.muted,
            );
        }
        let location = if grouped {
            format!("{}   ›   {}", self.current_space().name, tab.group)
        } else {
            format!("{}   ·   Ungrouped", self.current_space().name)
        };
        p.tab_label(
            bx(52, top + 43, w - 70, 21),
            &location,
            self.prefs.tab_font,
            12,
            false,
            self.colors.accent,
        );
        let rows = self.organizer_rows();
        let y0 = self.list_top();
        let current = self.current().space;
        if moving {
            let n = self.spaces.len().saturating_sub(1);
            self.scroll = self.scroll.min(n.saturating_sub(rows));
            p.fill(bx(14, y0 - 5, w - 28, 1), self.colors.border);
            for (row, index) in (0..self.spaces.len())
                .filter(|&k| self.spaces[k].id != current)
                .skip(self.scroll)
                .take(rows)
                .collect::<Vec<_>>()
                .into_iter()
                .enumerate()
            {
                let space = self.spaces[index].clone();
                let y = y0 + row as i32 * ROW;
                let count = self.tabs.iter().filter(|t| t.space == space.id).count();
                p.circle(26., (y + 21) as f32, 5., accent(space.color));
                self.organizer_row(
                    p,
                    bx(37, y, w - 51, 42),
                    &space.name,
                    count,
                    Action::Organize(O::Move(space.id)),
                    None,
                );
            }
            self.organizer_footer(
                p,
                w,
                h,
                n,
                "Select a destination. You stay in this space.".into(),
            );
            return;
        }
        let pin = bx(14, 80, if grouped { 112 } else { (w - 36) * 2 / 5 }, 36);
        let hot = self.target(pin, Action::Organize(O::Pin));
        let ink = if pinned || hot {
            self.colors.accent
        } else {
            self.fg()
        };
        p.glass(pin, 9, if hot { self.colors.hover } else { self.field() });
        p.icon("pin", pin.mid() - 37, pin.cy(), ink);
        p.text(
            bx(pin.mid() - 22, pin.y, pin.w / 2 + 17, pin.h),
            if pinned { "Unpin" } else { "Pin tab" },
            14,
            true,
            ink,
            false,
        );
        let several = self.spaces.len() > 1;
        let left = pin.x + pin.w + 7;
        let right = if grouped { w - 139 } else { w - 14 };
        self.btn(
            p,
            bx(left, 80, right - left, 36),
            if several { "Move to space" } else { "Spaces" },
            Action::Show(if several {
                Panel::TabSpaces
            } else {
                Panel::Spaces
            }),
            0,
        );
        // Saving the implicit group would snapshot every unrelated loose tab.
        if grouped {
            self.btn(
                p,
                bx(w - 132, 80, 118, 36),
                "Save group",
                Action::SaveGroup,
                0,
            );
        }
        self.tab_split_button(p, w, i);
        p.fill(
            bx(14, 124 + TAB_SPLIT_ROW, w - 28, 1),
            self.colors.rule(self.field()),
        );
        p.text(
            bx(17, 128 + TAB_SPLIT_ROW, w - 36, 26),
            if grouped {
                "Change group"
            } else {
                "Add to group"
            },
            14,
            true,
            self.fg(),
            false,
        );
        if let Some(field) = self.name_field(w) {
            p.field(field, 9, self.field(), false);
            self.btn(
                p,
                bx(w - 132, field.y, 118, field.h),
                "Create group",
                Action::NewGroup,
                2,
            );
        }
        let groups = self.group_choices();
        let n = groups.len();
        self.scroll = self.scroll.min(n.saturating_sub(rows));
        for (row, group) in groups.iter().skip(self.scroll).take(rows).enumerate() {
            let y = y0 + row as i32 * ROW;
            let r = bx(14, y, w - 28, 42);
            let action = Action::MoveGroup(group.clone());
            let hot = self.target(r, action);
            if hot {
                p.rounded(r, 9, self.colors.hover);
            }
            if group == crate::session::DEFAULT {
                p.icon("back", 33, r.cy(), self.colors.muted);
                p.text(
                    bx(54, y, w - 70, 42),
                    "Remove from group",
                    14,
                    true,
                    self.fg(),
                    false,
                );
            } else {
                let count = self
                    .tabs
                    .iter()
                    .filter(|t| t.space == current && t.group == *group)
                    .count();
                let ink = accent(self.group_style(group).color);
                p.circle(33., r.cy() as f32, 5., ink);
                p.tab_label(
                    bx(54, y, w - 163, 42),
                    group,
                    self.prefs.tab_font,
                    14,
                    true,
                    self.fg(),
                );
                let text = if count == 1 {
                    "1 tab".to_owned()
                } else {
                    format!("{count} tabs")
                };
                p.text(
                    bx(w - 105, y, 86, 42),
                    &text,
                    12,
                    false,
                    self.colors.muted,
                    true,
                );
            }
        }
        self.organizer_footer(
            p,
            w,
            h,
            n,
            if n == 0 {
                "Type a group name and press Enter.".into()
            } else if grouped && n == 1 {
                "Remove from group keeps the tab open.".into()
            } else {
                "Select a group to move this tab.".into()
            },
        );
    }
}
