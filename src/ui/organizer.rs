use super::*;
use crate::state::Organize as O;
const COLORS: [u32; 6] = [MINT, 0x9fc5ff, 0xc6b1fc, 0xf2a5b6, 0xffc285, 0xe7d788];
const ROW: i32 = 46;

fn accent(index: u8) -> u32 {
    COLORS[index as usize % COLORS.len()]
}

impl App {
    pub(super) fn space_ink(&self) -> u32 {
        accent(self.current_space().color)
    }
    pub(super) fn spaces_button(&mut self, p: &mut Canvas, r: Area, narrow: bool) {
        let hot = self.target(r, Action::Show(Panel::Spaces));
        let ink = self.space_ink();
        p.glass(r, 10, if hot { HOT } else { self.field() });
        p.icon("spaces", r.x + 19, r.cy(), ink);
        if !narrow {
            p.text(
                bx(r.x + 38, r.y, r.w - 74, r.h),
                &self.current_space().name,
                14,
                true,
                ink,
                false,
            );
            self.icon_button(
                p,
                bx(r.x + r.w - 34, r.y + 3, 31, 32),
                "new",
                Action::Show(Panel::EditSpace(None)),
                false,
            );
        }
    }
    fn list_top(&self) -> i32 {
        match self.panel {
            Panel::Groups(false) => 152,
            Panel::Spaces => 105,
            _ => 63,
        }
    }
    pub(crate) fn organizer_height(&self) -> i32 {
        let n = match self.panel {
            Panel::EditSpace(_) => return 259,
            Panel::Groups(true) => self.saved.len(),
            Panel::Spaces => self.spaces.len(),
            Panel::Groups(false) => self.groups().len(),
            _ => return 188,
        };
        (self.list_top() + ROW * n.clamp(2, 7) as i32 + 48).min(self.h - TOP - 16)
    }
    pub(crate) fn organizer_rows(&self) -> usize {
        ((self.organizer_height() - self.list_top() - 48) / ROW).max(1) as usize
    }
    pub(crate) fn name_field(&self, w: i32) -> Option<Area> {
        match self.panel {
            Panel::Groups(false) => Some(bx(14, 98, w - 156, 39)),
            Panel::EditSpace(_) => Some(bx(17, 56, w - 34, 42)),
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
                    .saved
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
            Panel::Spaces | Panel::Groups(_) => self.organizer_list(p, w, h),
            _ => {}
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
            let active = self.panel == panel;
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
            Panel::Groups(false) => {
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
                    "Group tab",
                    Action::NewGroup,
                    1,
                );
                p.fill(bx(15, 145, w - 30, 1), STROKE);
                let groups = self.groups();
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
                    self.organizer_row(
                        p,
                        bx(10, y, w - 159, 42),
                        group,
                        count,
                        Action::Organize(O::SelectGroup(group.clone())),
                        same.then_some(self.space_ink()),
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
                        p.text(bx(w - 141, y, 90, 42), "In group", 13, false, MINT, true);
                    }
                    self.icon_button(
                        p,
                        bx(w - 46, y + 5, 32, 32),
                        "close",
                        Action::Show(Panel::CloseGroup(group.clone())),
                        false,
                    );
                }
                (
                    groups.len(),
                    format!(
                        "{}   ·   Right-click a tab to organize it.",
                        self.current_space().name
                    ),
                )
            }
            Panel::Groups(true) => {
                let n = self.saved.len();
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
                    let name = self.saved[i].name.clone();
                    let count = self.saved[i].tabs.len();
                    self.organizer_row(
                        p,
                        bx(10, y, w - 62, 42),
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
                let label = subject
                    .map(|i| format!("Move  ·  {}", self.tabs[i].title))
                    .unwrap_or_default();
                p.text(bx(17, 55, w - 172, 42), &label, 13, false, SOFT, false);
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
