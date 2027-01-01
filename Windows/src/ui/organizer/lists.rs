//! Switching space, choosing an open group and restoring a saved copy.
use super::*;
impl App {
    pub(super) fn organizer_list(&mut self, p: &mut Canvas, w: i32, h: i32) {
        for (i, (title, panel)) in [
            ("Groups", Panel::Groups(false)),
            ("Saved", Panel::Groups(true)),
            ("Spaces", Panel::Spaces),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.panel == panel;
            self.section_button(
                p,
                bx(12 + i as i32 * 108, 9, 102, 34),
                title,
                Action::Show(panel),
                active,
            );
        }
        p.fill(bx(14, 50, w - 28, 1), self.colors.border);
        let current = self.current_space().id;
        let rows = self.organizer_rows();
        let y0 = self.list_top();
        let subject = self.subject_index();
        let (n, note) = match self.panel {
            Panel::Groups(false) => {
                if let Some(i) = subject {
                    let t = &self.tabs[i];
                    let pinned = t.pinned;
                    p.tab_label(
                        bx(17, 54, w - 196, 38),
                        t.display_title(),
                        self.prefs.tab_font,
                        14,
                        true,
                        self.fg(),
                    );
                    self.icon_button(
                        p,
                        bx(w - 166, 56, 35, 33),
                        "pin",
                        Action::Organize(O::Pin),
                        pinned,
                    );
                    self.btn(
                        p,
                        bx(w - 124, 56, 110, 33),
                        "Save group",
                        Action::SaveGroup,
                        0,
                    );
                } else {
                    p.text(
                        bx(17, 54, w - 34, 38),
                        "This tab has closed.",
                        14,
                        false,
                        self.colors.muted,
                        false,
                    );
                }
                if let Some(field) = self.name_field(w) {
                    p.rounded(field, 9, self.field());
                }
                self.btn(
                    p,
                    bx(w - 132, 98, 118, 39),
                    "Create group",
                    Action::NewGroup,
                    1,
                );
                p.fill(bx(15, 145, w - 30, 1), self.colors.border);
                let groups = self.group_choices();
                let name = subject.map(|i| self.tabs[i].group.clone());
                self.scroll = self.scroll.min(groups.len().saturating_sub(rows));
                for (i, group) in groups.iter().skip(self.scroll).take(rows).enumerate() {
                    let y = y0 + i as i32 * ROW;
                    let count = self
                        .tabs
                        .iter()
                        .filter(|t| t.space == current && t.group == *group)
                        .count();
                    let same = name.as_ref() == Some(group);
                    let loose = group == crate::session::DEFAULT;
                    let label = if !loose { group.as_str() } else { "Ungrouped" };
                    let color = if loose {
                        self.colors.muted
                    } else {
                        accent(self.group_style(group).color)
                    };
                    p.circle(24., (y + 21) as f32, 5., color);
                    self.organizer_row(
                        p,
                        bx(37, y, w - 186, 42),
                        label,
                        count,
                        Action::Organize(O::SelectGroup(group.clone())),
                        same.then_some(color),
                    );
                    if !same && subject.is_some() {
                        self.btn(
                            p,
                            bx(w - 141, y + 5, 90, 32),
                            "Move here",
                            Action::MoveGroup(group.clone()),
                            0,
                        );
                    } else if same {
                        p.text(
                            bx(w - 141, y, 90, 42),
                            if loose { "Here" } else { "In group" },
                            13,
                            false,
                            self.colors.accent,
                            true,
                        );
                    }
                    if !loose {
                        self.icon_button(
                            p,
                            bx(w - 46, y + 5, 32, 32),
                            "more",
                            Action::Organize(O::EditGroup(group.clone())),
                            false,
                        );
                    }
                }
                (
                    groups.len(),
                    "Select a name to switch, or Move here to group a tab.".into(),
                )
            }
            Panel::Groups(true) => {
                let n = self.saved().len();
                self.scroll = self.scroll.min(n.saturating_sub(rows));
                if n == 0 {
                    p.text(
                        bx(13, y0, w - 26, 82),
                        "Save a group or split to open it in any space.",
                        14,
                        false,
                        self.colors.muted,
                        true,
                    );
                }
                for (row, i) in (self.scroll..n).take(rows).enumerate() {
                    let y = y0 + row as i32 * ROW;
                    let item = &self.saved()[i];
                    let name = item.name.clone();
                    let count = item.tabs.len();
                    let split = item.layout.as_ref();
                    let mixed =
                        split.is_some_and(|tree| tree.contains(sable_core::split::Pane::Play));
                    let is_split = split.is_some();
                    let (label, ink, follow) = if let Some(layout) = split {
                        (
                            if mixed {
                                format!("Split  ·  {count} + Play")
                            } else {
                                format!("Split  ·  {count}")
                            },
                            self.colors.accent,
                            layout.follows_focus(),
                        )
                    } else {
                        (
                            format!("Group  ·  {count}"),
                            item.color.map_or(self.colors.muted, accent),
                            false,
                        )
                    };
                    let r = bx(10, y, w - 62, 42);
                    if self.target(r, Action::OpenGroup(i)) {
                        p.glass(r, 9, self.colors.hover);
                    }
                    if is_split {
                        panes::split_glyph(p, 26, y + 21, follow, ink);
                    } else {
                        p.circle(26., (y + 21) as f32, 5., ink);
                    }
                    let right = (p.measure(&label, 12, true) + 24).max(94).min(r.w / 2);
                    p.tab_label(
                        bx(46, y, r.w - right - 42, 42),
                        &name,
                        self.prefs.tab_font,
                        14,
                        true,
                        self.fg(),
                    );
                    let badge = bx(r.x + r.w - right, y + 7, right - 3, 28);
                    p.rounded(
                        badge,
                        8,
                        if is_split {
                            self.colors.selected
                        } else {
                            self.colors.card
                        },
                    );
                    p.text(
                        badge,
                        &label,
                        12,
                        true,
                        if is_split {
                            self.colors.on_selection
                        } else {
                            self.colors.muted
                        },
                        true,
                    );
                    self.icon_button(
                        p,
                        bx(w - 46, y + 5, 32, 32),
                        "close",
                        Action::Show(Panel::DeleteSaved(i)),
                        false,
                    );
                }
                (n, format!("Open a copy in {}", self.current_space().name))
            }
            _ => {
                p.text(
                    bx(17, 55, w - 172, 42),
                    "Switch space",
                    15,
                    true,
                    self.fg(),
                    false,
                );
                self.btn(
                    p,
                    bx(w - 142, 58, 127, 35),
                    "+  New space",
                    Action::Show(Panel::EditSpace(None)),
                    2,
                );
                let n = self.spaces.len();
                self.scroll = self.scroll.min(n.saturating_sub(rows));
                for (row, i) in (self.scroll..n).take(rows).enumerate() {
                    let y = y0 + row as i32 * ROW;
                    let space = self.spaces[i].clone();
                    let id = space.id;
                    let count = self.tabs.iter().filter(|t| t.space == id).count();
                    let ink = accent(space.color);
                    p.circle(26., (y + 21) as f32, 5., ink);
                    self.organizer_row(
                        p,
                        bx(38, y, w - 187, 42),
                        &space.name,
                        count,
                        Action::Organize(O::Switch(id)),
                        (id == current).then_some(ink),
                    );
                    if id != current && subject.is_some() {
                        self.btn(
                            p,
                            bx(w - 141, y + 5, 90, 32),
                            "Move tab",
                            Action::Organize(O::Move(id)),
                            0,
                        );
                    } else if id == current {
                        p.text(bx(w - 141, y, 90, 42), "Current", 13, false, ink, true);
                    }
                    self.icon_button(
                        p,
                        bx(w - 46, y + 5, 32, 32),
                        "pencil",
                        Action::Show(Panel::EditSpace(Some(id))),
                        false,
                    );
                }
                (n, "Select a space to return to its last tab.".to_owned())
            }
        };
        self.organizer_footer(p, w, h, n, note);
    }
}
