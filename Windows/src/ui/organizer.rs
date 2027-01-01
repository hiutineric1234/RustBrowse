//! Size and dispatch group, space and saved split panels.
mod forms;
mod lists;
use super::*;
use crate::state::Organize as O;
const COLORS: [u32; crate::session::PALETTE_SIZE as usize] = [
    0x9aefd1, 0x9fc5ff, 0xc6b1fc, 0xf2a5b6, 0xffc285, 0xe7d788, 0xb3bcc5, 0xff8981, 0x83dced,
];
pub(super) const ROW: i32 = 46;
pub(super) const TAB_SPLIT_ROW: i32 = 44;

pub(super) fn accent(index: u8) -> u32 {
    COLORS[index as usize % COLORS.len()]
}

impl App {
    pub(super) fn space_ink(&self) -> u32 {
        let index = self.current_space().color;
        if index == 0 || self.colors.high() {
            self.colors.accent
        } else {
            accent(index)
        }
    }
    pub(super) fn list_top(&self) -> i32 {
        match self.panel {
            Panel::Groups(false) => 152,
            Panel::TabGroups => 209 + TAB_SPLIT_ROW,
            Panel::TabSpaces => 116,
            Panel::Spaces => 105,
            _ => 63,
        }
    }
    pub(crate) fn organizer_height(&self) -> i32 {
        let n = match self.panel {
            Panel::EditSpace(_) => return 259,
            Panel::EditGroup(Some(_)) => return 342,
            Panel::EditGroup(None) => return 259,
            Panel::SaveSplit => return 238,
            Panel::Groups(true) => self.saved().len(),
            Panel::Spaces => self.spaces.len(),
            Panel::TabSpaces => self.spaces.len().saturating_sub(1),
            Panel::Groups(false) | Panel::TabGroups => self.group_choices().len(),
            _ => return 188,
        };
        let min_rows = if self.panel == Panel::TabGroups {
            // The name field and footer already describe how to create a group.
            // An empty list needs no extra blank rows.
            0
        } else if self.panel.tab_menu() && n > 0 {
            1
        } else {
            2
        };
        (self.list_top() + ROW * n.clamp(min_rows, 7) as i32 + 48).min(self.h - HEADER - 16)
    }
    pub(crate) fn organizer_rows(&self) -> usize {
        ((self.organizer_height() - self.list_top() - 48) / ROW).max(1) as usize
    }
    pub(crate) fn name_field(&self, w: i32) -> Option<Area> {
        match self.panel {
            Panel::FindTabs => Some(bx(40, 46, w - 82, 42)),
            Panel::Groups(false) => Some(bx(14, 98, w - 156, 39)),
            Panel::TabGroups => Some(bx(14, 159 + TAB_SPLIT_ROW, w - 156, 39)),
            Panel::EditSpace(_) | Panel::EditGroup(_) | Panel::SaveSplit => {
                Some(bx(17, 56, w - 34, 42))
            }
            _ => None,
        }
    }
    pub(super) fn organizer_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        match self.panel.clone() {
            Panel::CloseGroup(g) => {
                let (count, split) = self.group_close_counts(&g);
                let message = if split == 0 {
                    "This closes its open tabs in the current space.".into()
                } else {
                    format!("Closes all {count} tabs, including {split} in split view.")
                };
                self.popup_confirm(
                    p,
                    w,
                    ["Close this group?", &g, &message, "Close group"],
                    Panel::Groups(false),
                );
            }
            Panel::DeleteSaved(i) => {
                let kind = if self
                    .saved()
                    .get(i)
                    .is_some_and(|item| item.layout.is_some())
                {
                    "Delete saved split?"
                } else {
                    "Delete saved group?"
                };
                let name = self
                    .saved()
                    .get(i)
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                self.popup_confirm(
                    p,
                    w,
                    [
                        kind,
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
            Panel::SaveSplit => self.save_split_form(p, w),
            Panel::TabGroups | Panel::TabSpaces => self.tab_actions_ui(p, w, h),
            Panel::Spaces | Panel::Groups(_) => self.organizer_list(p, w, h),
            _ => {}
        }
    }
    pub(super) fn organizer_footer(
        &mut self,
        p: &mut Canvas,
        w: i32,
        h: i32,
        n: usize,
        note: String,
    ) {
        let rows = self.organizer_rows();
        let y = h - 41;
        p.fill(bx(15, y - 4, w - 30, 1), self.colors.border);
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
            .map_or((note.as_str(), self.colors.muted), |(msg, _)| {
                (msg.as_str(), PEACH)
            });
        p.text(bx(45, y, w - 90, 32), label, 12, false, ink, true);
    }
    pub(super) fn organizer_row(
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
            p.glass(
                r,
                9,
                if hot {
                    self.colors.hover
                } else {
                    self.colors.selected
                },
            );
        }
        p.tab_label(
            bx(r.x + 10, r.y, r.w - 91, r.h),
            label,
            self.prefs.tab_font,
            14,
            true,
            ink.unwrap_or(self.fg()),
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
            self.colors.muted,
            true,
        );
    }
}
