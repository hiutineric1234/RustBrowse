use super::*;
use crate::state::Organize as O;
const COLORS: [u32; crate::session::PALETTE_SIZE as usize] = [
    MINT, 0x9fc5ff, 0xc6b1fc, 0xf2a5b6, 0xffc285, 0xe7d788, 0xb3bcc5, 0xff8981, 0x83dced,
];
const ROW: i32 = 46;

pub(super) fn accent(index: u8) -> u32 {
    COLORS[index as usize % COLORS.len()]
}

impl App {
    pub(super) fn space_ink(&self) -> u32 {
        accent(self.current_space().color)
    }
    pub(super) fn spaces_button(&mut self, p: &mut Canvas, r: Area, narrow: bool) {
        let ink = self.space_ink();
        let count = self.spaces.len();
        let enabled = count > 1;
        let right = r.x + r.w;
        let (prev, label, next) = if narrow {
            (
                bx(r.x, r.y + 33, 25, 27),
                bx(r.x, r.y, r.w, 32),
                bx(r.x + 25, r.y + 33, 25, 27),
            )
        } else {
            (
                bx(r.x + 2, r.y + 3, 30, r.h - 6),
                bx(r.x + 32, r.y + 2, r.w - 98, r.h - 4),
                bx(right - 66, r.y + 3, 30, r.h - 6),
            )
        };
        p.glass(r, 11, self.field());
        let hot = self.target(label, Action::Show(Panel::Spaces));
        if hot || self.panel == Panel::Spaces {
            p.glass(label, 8, if hot { HOT } else { TINT });
        }
        if narrow {
            if enabled && count < 100 {
                p.icon("spaces", label.x + 14, label.cy(), ink);
                p.text(
                    bx(label.x + 24, label.y, label.w - 25, label.h),
                    &(self.space_index() + 1).to_string(),
                    13,
                    true,
                    ink,
                    true,
                );
            } else {
                p.icon("spaces", label.mid(), label.cy(), ink);
            }
        } else {
            p.icon("spaces", label.x + 14, label.cy(), ink);
            p.text(
                bx(label.x + 29, label.y + 2, label.w - 30, 17),
                &format!("Space {} / {count}", self.space_index() + 1),
                12,
                false,
                SOFT,
                false,
            );
            p.text(
                bx(label.x + 29, label.y + 18, label.w - 30, 25),
                &self.current_space().name,
                15,
                true,
                ink,
                false,
            );
            p.fill(bx(right - 35, r.y + 10, 1, r.h - 20), STROKE);
            self.icon_button(
                p,
                bx(right - 33, r.y + 5, 31, r.h - 10),
                "new",
                Action::Show(Panel::EditSpace(None)),
                false,
            );
        }
        for (area, icon, cmd) in [
            (prev, "prev", O::PreviousSpace),
            (next, "next-space", O::NextSpace),
        ] {
            if enabled {
                let hot = self.target(area, Action::Organize(cmd));
                let tile = bx(
                    area.x + 1,
                    area.cy() - area.h.min(32) / 2 + 1,
                    area.w - 2,
                    area.h.min(32) - 2,
                );
                p.rounded(
                    tile,
                    7,
                    crate::paint::mix(0x10191f, ink, if hot { 75 } else { 28 }),
                );
                p.icon(
                    icon,
                    area.mid(),
                    area.cy(),
                    if hot { self.fg() } else { ink },
                );
            } else {
                p.icon(icon, area.mid(), area.cy(), 0x526164);
            }
        }
    }
    fn list_top(&self) -> i32 {
        match self.panel {
            Panel::Groups(false) => 152,
            Panel::TabGroups => 175,
            Panel::Spaces => 105,
            _ => 63,
        }
    }
    pub(crate) fn organizer_height(&self) -> i32 {
        let n = match self.panel {
            Panel::EditSpace(_) => return 259,
            Panel::EditGroup(Some(_)) => return 342,
            Panel::EditGroup(None) => return 259,
            Panel::Groups(true) => self.saved().len(),
            Panel::Spaces => self.spaces.len(),
            Panel::Groups(false) | Panel::TabGroups => self.group_choices().len(),
            _ => return 188,
        };
        (self.list_top() + ROW * n.clamp(2, 7) as i32 + 48).min(self.h - TOP - 16)
    }
    pub(crate) fn organizer_rows(&self) -> usize {
        ((self.organizer_height() - self.list_top() - 48) / ROW).max(1) as usize
    }
    pub(crate) fn name_field(&self, w: i32) -> Option<Area> {
        match self.panel {
            Panel::FindTabs => Some(bx(40, 46, w - 82, 42)),
            Panel::Groups(false) | Panel::TabGroups => Some(bx(14, 98, w - 156, 39)),
            Panel::EditSpace(_) | Panel::EditGroup(_) => Some(bx(17, 56, w - 34, 42)),
            _ => None,
        }
    }
    pub(super) fn organizer_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        match self.panel.clone() {
            Panel::CloseGroup(g) => self.popup_confirm(
                p,
                w,
                [
                    "Close this group?",
                    &g,
                    "This closes its open tabs in the current space.",
                    "Close group",
                ],
                Panel::Groups(false),
            ),
            Panel::DeleteSaved(i) => {
                let name = self
                    .saved()
                    .get(i)
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                self.popup_confirm(
                    p,
                    w,
                    [
                        "Delete saved group?",
                        &name,
                        "Tabs that are already open will stay open.",
                        "Delete",
                    ],
                    Panel::Groups(true),
                );
            }
            Panel::RemoveSpace(id) => {
                let name = self
                    .spaces
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                if let Some(dest) = self.space_destination(id) {
                    let desc = format!("Keep all tabs and move them to {}.", dest.name);
                    self.popup_confirm(
                        p,
                        w,
                        ["Remove this space?", &name, &desc, "Move and remove"],
                        Panel::Spaces,
                    );
                }
            }
            Panel::EditSpace(id) => self.space_form(p, w, id),
            Panel::EditGroup(name) => self.group_form(p, w, name),
            Panel::Spaces | Panel::Groups(_) | Panel::TabGroups => self.organizer_list(p, w, h),
            _ => {}
        }
    }
    fn color_picker(&mut self, p: &mut Canvas) {
        for (i, ink) in COLORS.into_iter().enumerate() {
            let r = bx(13 + i as i32 * 46, 107, 42, 39);
            let hot = self.target(r, Action::Organize(O::Color(i as u8)));
            p.circle(r.mid() as f32, r.cy() as f32, 10., ink);
            if hot || self.pending_color as usize % COLORS.len() == i {
                p.arc(
                    (r.mid(), r.cy()),
                    14,
                    0.,
                    360.,
                    if hot { self.fg() } else { ink },
                    1.7,
                );
            }
        }
    }
    fn group_form(&mut self, p: &mut Canvas, w: i32, name: Option<String>) {
        let editing = name.is_some();
        p.text(
            bx(19, 5, w - 68, 39),
            if editing { "Edit group" } else { "New group" },
            18,
            true,
            self.fg(),
            false,
        );
        if let Some(field) = self.name_field(w) {
            p.rounded(field, 10, self.field());
        }
        self.color_picker(p);
        let note = if editing {
            "Drag the group heading to move every tab together."
        } else {
            "Creates a blank tab. Drag other tabs onto the group."
        };
        let (label, ink) = self
            .toast
            .as_ref()
            .map_or((note, SOFT), |(s, _)| (s.as_str(), PEACH));
        p.text(bx(19, 152, w - 38, 27), label, 13, false, ink, false);
        p.fill(bx(15, 185, w - 30, 1), STROKE);
        self.btn(
            p,
            bx(w - 167, 198, 150, 39),
            if editing {
                "Apply changes"
            } else {
                "Create group"
            },
            Action::Organize(O::CommitGroup),
            1,
        );
        if let Some(name) = name {
            self.btn(
                p,
                bx(17, 198, w - 195, 39),
                "New tab in group",
                Action::Organize(O::NewTabIn(name.clone())),
                0,
            );
            self.btn(
                p,
                bx(17, 249, w - 195, 36),
                "Save a copy",
                Action::SaveGroup,
                0,
            );
            self.btn(
                p,
                bx(w - 167, 249, 150, 36),
                "Ungroup",
                Action::Organize(O::Ungroup(name.clone())),
                0,
            );
            self.btn(
                p,
                bx(w - 167, 294, 150, 35),
                "Close group",
                Action::Show(Panel::CloseGroup(name)),
                3,
            );
            p.text(
                bx(19, 294, w - 195, 35),
                "Ungroup keeps every tab open.",
                13,
                false,
                SOFT,
                false,
            );
        }
    }
    fn space_form(&mut self, p: &mut Canvas, w: i32, id: Option<u32>) {
        self.icon_button(
            p,
            bx(8, 7, 34, 33),
            "back",
            Action::Show(Panel::Spaces),
            false,
        );
        p.text(
            bx(49, 5, w - 100, 39),
            if id.is_some() {
                "Edit space"
            } else {
                "New space"
            },
            18,
            true,
            self.fg(),
            false,
        );
        if let Some(field) = self.name_field(w) {
            p.rounded(field, 10, self.field());
        }
        self.color_picker(p);
        p.text(
            bx(19, 153, w - 38, 22),
            "Spaces share your regular Sable sign-in and bookmarks.",
            13,
            false,
            SOFT,
            false,
        );
        p.fill(bx(15, 185, w - 30, 1), STROKE);
        if let Some(id) = id.filter(|_| self.spaces.len() > 1) {
            self.btn(
                p,
                bx(17, 202, 138, 39),
                "Remove space",
                Action::Show(Panel::RemoveSpace(id)),
                3,
            );
        }
        self.btn(
            p,
            bx(w - 169, 202, 152, 39),
            if id.is_some() {
                "Save changes"
            } else {
                "Create space"
            },
            Action::Organize(O::SaveSpace),
            1,
        );
    }
    fn organizer_list(&mut self, p: &mut Canvas, w: i32, h: i32) {
        for (i, (title, panel)) in [
            ("Groups", Panel::Groups(false)),
            ("Saved", Panel::Groups(true)),
            ("Spaces", Panel::Spaces),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.panel == panel || (self.panel == Panel::TabGroups && i == 0);
            let (title, panel) = if self.panel == Panel::TabGroups && i == 0 {
                ("Group tab", Panel::TabGroups)
            } else {
                (title, panel)
            };
            self.section_button(
                p,
                bx(12 + i as i32 * 108, 9, 102, 34),
                title,
                Action::Show(panel),
                active,
            );
        }
        p.fill(bx(14, 50, w - 28, 1), STROKE);
        let current = self.current_space().id;
        let rows = self.organizer_rows();
        let y0 = self.list_top();
        let subject = self.subject_index();
        let (n, note) = match self.panel {
            Panel::Groups(false) | Panel::TabGroups => {
                let moving = self.panel == Panel::TabGroups;
                if let Some(i) = subject {
                    let t = &self.tabs[i];
                    let pinned = t.pinned;
                    p.text(
                        bx(17, 54, w - 196, 38),
                        &t.title,
                        14,
                        true,
                        self.fg(),
                        false,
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
                        SOFT,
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
                p.fill(bx(15, 145, w - 30, 1), STROKE);
                let groups = self.group_choices();
                if moving {
                    p.text(
                        bx(17, 149, w - 34, 24),
                        if groups.is_empty() {
                            "No other groups in this space"
                        } else {
                            "Move tab"
                        },
                        13,
                        true,
                        SOFT,
                        false,
                    );
                    if groups.is_empty() {
                        p.text(
                            bx(18, y0, w - 36, 78),
                            "Enter a name above to group this tab.",
                            14,
                            false,
                            SOFT,
                            true,
                        );
                    }
                }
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
                    let label = if !loose {
                        group.as_str()
                    } else if moving {
                        "Remove from group"
                    } else {
                        "Ungrouped"
                    };
                    let color = if loose {
                        SOFT
                    } else {
                        accent(self.group_style(group).color)
                    };
                    p.circle(24., (y + 21) as f32, 5., color);
                    if moving && loose {
                        let r = bx(37, y, w - 51, 42);
                        let hot = self.target(r, Action::MoveGroup(group.clone()));
                        if hot {
                            p.glass(r, 9, HOT);
                        }
                        p.text(bx(47, y, w - 70, 42), label, 14, true, self.fg(), false);
                        continue;
                    }
                    if moving {
                        self.organizer_row(
                            p,
                            bx(37, y, w - 51, 42),
                            label,
                            count,
                            Action::MoveGroup(group.clone()),
                            same.then_some(color),
                        );
                        continue;
                    }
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
                            MINT,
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
                    if moving && groups.is_empty() {
                        "Use New group in the sidebar to start with a blank tab.".into()
                    } else if moving {
                        "Select a destination or drag onto a group heading.".into()
                    } else {
                        "Select a name to switch, or Move here to group a tab.".into()
                    },
                )
            }
            Panel::Groups(true) => {
                let n = self.saved().len();
                self.scroll = self.scroll.min(n.saturating_sub(rows));
                if n == 0 {
                    p.text(
                        bx(13, y0, w - 26, 82),
                        "Save a group to reopen it in any space.",
                        14,
                        false,
                        SOFT,
                        true,
                    );
                }
                for (row, i) in (self.scroll..n).take(rows).enumerate() {
                    let y = y0 + row as i32 * ROW;
                    let name = self.saved()[i].name.clone();
                    let count = self.saved()[i].tabs.len();
                    let ink = self.saved()[i].color.map_or(SOFT, accent);
                    p.circle(24., (y + 21) as f32, 5., ink);
                    self.organizer_row(
                        p,
                        bx(37, y, w - 89, 42),
                        &name,
                        count,
                        Action::OpenGroup(i),
                        None,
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
                if let Some(i) = subject.filter(|&i| i != self.sel) {
                    let label = format!(
                        "Move  ·  {}",
                        crate::state::finder::title(&self.tabs[i].title)
                    );
                    p.text(bx(17, 55, w - 172, 42), &label, 13, false, SOFT, false);
                } else {
                    p.text(
                        bx(17, 55, w - 172, 42),
                        "Switch space",
                        15,
                        true,
                        self.fg(),
                        false,
                    );
                }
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
        let y = h - 41;
        p.fill(bx(15, y - 4, w - 30, 1), STROKE);
        if n > rows {
            self.icon_button(
                p,
                bx(13, y, 35, 32),
                "up",
                Action::Scroll(-(rows as i32)),
                false,
            );
            self.icon_button(
                p,
                bx(w - 48, y, 35, 32),
                "down",
                Action::Scroll(rows as i32),
                false,
            );
        }
        let note = if n > rows {
            format!(
                "{}–{} of {n}    ·    Scroll for more",
                self.scroll + 1,
                (self.scroll + rows).min(n)
            )
        } else {
            note
        };
        let (label, ink) = self
            .toast
            .as_ref()
            .map_or((note.as_str(), SOFT), |(msg, _)| (msg.as_str(), PEACH));
        p.text(bx(45, y, w - 90, 32), label, 12, false, ink, true);
    }
    fn organizer_row(
        &mut self,
        p: &mut Canvas,
        r: Area,
        label: &str,
        n: usize,
        a: Action,
        ink: Option<u32>,
    ) {
        let hot = self.target(r, a);
        if hot || ink.is_some() {
            p.glass(r, 9, if hot { HOT } else { TINT });
        }
        p.text(
            bx(r.x + 10, r.y, r.w - 91, r.h),
            label,
            14,
            true,
            ink.unwrap_or(self.fg()),
            false,
        );
        let suffix = if n == 1 {
            "1 tab".into()
        } else {
            format!("{n} tabs")
        };
        p.text(
            bx(r.x + r.w - 81, r.y, 78, r.h),
            &suffix,
            12,
            false,
            SOFT,
            true,
        );
    }
}
