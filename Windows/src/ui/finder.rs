//! Cross-Space switcher. UI rows carry tab IDs, not fragile visual indices.
use super::*;
use crate::state::finder::{self, Command as F, FIRST, ROW};

impl App {
    pub(super) fn finder_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let count = self.finder.ids.len();
        let scope = if self.private {
            "Private tabs".into()
        } else {
            format!("All spaces  ·  {}", self.spaces.len())
        };
        p.text(
            bx(18, 3, 165, 40),
            "Search tabs",
            18,
            true,
            self.fg(),
            false,
        );
        p.text(
            bx(w - 213, 4, 164, 39),
            &scope,
            13,
            false,
            self.colors.muted,
            true,
        );
        let field = bx(14, 46, w - 28, 42);
        p.glass(field, 11, self.field());
        p.icon("search", field.x + 19, field.cy(), self.colors.accent);
        if self.finder.typed() {
            self.icon_button(
                p,
                bx(w - 50, 50, 32, 34),
                "close",
                Action::Find(F::Clear),
                false,
            );
        }
        let hint = if self.finder.typed() {
            format!("{} of {} open tabs", count, self.tabs.len())
        } else if self.private {
            "Search by title or address".into()
        } else {
            "Search by title, address, group or space".into()
        };
        p.text(
            bx(19, 89, w - 36, 25),
            &hint,
            12,
            false,
            self.colors.muted,
            false,
        );
        let rows = self.finder_rows();
        if count == 0 {
            let y = (h + FIRST - 44) / 2;
            p.text(
                bx(18, y - 26, w - 36, 26),
                "No matching tabs",
                17,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(18, y + 2, w - 36, 24),
                "Try a shorter name or a different address.",
                13,
                false,
                self.colors.muted,
                true,
            );
        }
        for n in 0..rows {
            let index = self.scroll + n;
            let Some(&id) = self.finder.ids.get(index) else {
                break;
            };
            let row = bx(10, FIRST + ROW * n as i32, w - 20, ROW - 3);
            let hot = self.target(row, Action::Find(F::Pick(id)));
            let focused = self.finder.cursor == index;
            if hot || focused {
                p.glass(
                    row,
                    10,
                    if hot {
                        self.colors.hover
                    } else {
                        self.colors.selected
                    },
                );
            }
            if focused {
                p.rounded(
                    bx(row.x + 1, row.y + 10, 3, row.h - 20),
                    2,
                    self.colors.accent,
                );
            }
            let Some(t) = self.tabs.iter().find(|t| t.id == id) else {
                continue;
            };
            let Some(space) = self.spaces.iter().find(|s| s.id == t.space) else {
                continue;
            };
            let active = t.id == self.current().id;
            let ink = if self.private {
                self.colors.secondary_or(0xcbbdff)
            } else {
                super::organizer::accent(space.color)
            };
            self.tab_symbol(
                p,
                t,
                (row.x + 22, row.cy()),
                if hot {
                    self.colors.hover
                } else if focused {
                    self.colors.selected
                } else {
                    self.bg()
                },
                ink,
            );
            let right = row.x + row.w - 157;
            let title = t.display_title();
            p.tab_label(
                bx(row.x + 43, row.y + 4, right - row.x - 56, 23),
                title,
                self.prefs.tab_font,
                14,
                true,
                self.fg(),
            );
            let url = if t.url.is_empty() {
                "Sable home"
            } else {
                finder::address(&t.url)
            };
            p.text(
                bx(row.x + 43, row.y + 26, right - row.x - 56, 21),
                url,
                12,
                false,
                self.colors.muted,
                false,
            );
            p.circle((right + 4) as f32, (row.y + 16) as f32, 3., ink);
            p.text(
                bx(right + 15, row.y + 5, 135, 21),
                if self.private { "Private" } else { &space.name },
                13,
                true,
                ink,
                false,
            );
            let group = if active && t.group == crate::session::DEFAULT {
                "Current tab"
            } else if t.group == crate::session::DEFAULT {
                "Ungrouped"
            } else {
                &t.group
            };
            p.tab_label(
                bx(right + 15, row.y + 26, 135, 21),
                group,
                self.prefs.tab_font,
                12,
                false,
                self.colors.muted,
            );
        }
        let y = h - 40;
        p.fill(bx(14, y - 4, w - 28, 1), self.colors.border);
        if count > rows {
            self.icon_button(
                p,
                bx(10, y, 29, 31),
                "up",
                Action::Scroll(-(rows as i32)),
                false,
            );
            self.icon_button(
                p,
                bx(40, y, 29, 31),
                "down",
                Action::Scroll(rows as i32),
                false,
            );
            p.text(
                bx(71, y, 85, 31),
                &format!(
                    "{}–{} / {}",
                    self.scroll + 1,
                    (self.scroll + rows).min(count),
                    count
                ),
                12,
                false,
                self.colors.muted,
                false,
            );
        }
        let x = if count > rows { 158 } else { 18 };
        p.text(
            bx(x, y, w - x - 165, 31),
            "↑ ↓  Select     Enter  Switch",
            12,
            false,
            self.colors.muted,
            false,
        );
        if self.can_reopen() {
            let r = bx(w - 166, y, 154, 32);
            let hot = self.target(r, Action::Reopen);
            if hot {
                p.glass(r, 9, self.colors.hover);
            }
            p.text(r, self.reopen_label(), 13, true, self.colors.accent, true);
        }
    }
}
