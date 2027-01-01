//! Native address list sharing the live-page popup and the active palette.
use super::*;
use crate::state::suggest::{Command, Kind, ROW, TOP};

impl App {
    pub(crate) fn address_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let shell = bx(0, 0, w, h);
        let base = if self.prefs.oled {
            self.colors.surface_or(0x070c12)
        } else {
            self.colors.surface_or(0x121f2b)
        };
        p.fill(bx(0, 0, w + 1, h + 1), self.colors.border);
        p.rounded(shell.inner(1), 13, base);
        let preview = self.suggestions.previewing();
        let title = if preview && self.suggestions.recent() {
            "Recent · IME"
        } else if preview {
            "IME preview"
        } else if self.suggestions.recent() {
            "Recent"
        } else {
            "Suggestions"
        };
        let range = self.address_range();
        let title = if let Some(word) = self.suggestions.preview_word() {
            format!("IME preview   ·   {word}")
        } else if self.suggestions.rows().len() > range.len() {
            format!(
                "{}   ·   {}–{} / {}",
                title,
                range.start + 1,
                range.end,
                self.suggestions.rows().len()
            )
        } else {
            title.to_owned()
        };
        p.text(
            bx(18, 2, w - 146, TOP - 3),
            &title,
            14,
            true,
            self.colors.muted,
            false,
        );
        if preview {
            p.text(
                bx(w - 133, 2, 114, TOP - 3),
                "Local results",
                13,
                false,
                self.colors.accent,
                true,
            );
        } else {
            let manage = bx(w - 117, 5, 107, 30);
            let hot = self.target(manage, Action::Configure(crate::settings::Section::Data));
            if hot {
                p.rounded(manage, 8, self.colors.hover)
            }
            p.icon("settings", manage.x + 16, manage.cy(), self.colors.accent);
            p.text(
                bx(manage.x + 34, manage.y, manage.w - 37, manage.h),
                "Manage",
                13,
                true,
                self.colors.accent,
                false,
            );
        }
        p.fill(bx(14, TOP - 1, w - 28, 1), self.colors.rule(base));
        let generation = self.suggestions.revision;
        for (slot, i) in range.enumerate() {
            let r = bx(7, TOP + 2 + ROW * slot as i32, w - 14, ROW - 2);
            let selected = self.suggestions.cursor() == Some(i);
            let pick = Action::Suggest(Command::Pick(generation, i));
            let hide = Action::Suggest(Command::Hide(generation, i));
            let hot = self.target(r, pick) || self.hover.as_ref() == Some(&hide);
            let bg = if selected {
                self.colors.selected
            } else if hot {
                self.colors.hover
            } else {
                base
            };
            if hot || selected {
                p.rounded(r, 10, bg);
                if selected {
                    p.rounded(bx(r.x + 1, r.y + 11, 3, r.h - 22), 2, self.colors.accent);
                }
            }
            let fg = if selected {
                self.colors.on_selection
            } else {
                self.fg()
            };
            let muted = if selected && self.colors.high() {
                fg
            } else {
                self.colors.muted
            };
            let Some(row) = self.suggestions.rows().get(i) else {
                break;
            };
            let (icon, badge) = match row.kind {
                Kind::Recent => ("history", ""),
                Kind::Search => ("search", ""),
                Kind::Tab(_) => ("rail", "Switch tab"),
                Kind::Bookmark => ("saved", "Bookmark"),
                Kind::Shortcut => ("house", "Shortcut"),
                Kind::Popular => ("globe", "Popular"),
                Kind::Imported => ("history", "Imported"),
            };
            let ink = if selected || hot || matches!(row.kind, Kind::Tab(_)) {
                self.colors.accent
            } else {
                muted
            };
            p.icon(icon, r.x + 23, r.cy(), ink);
            let x = r.x + 45;
            let show_badge = !badge.is_empty() && w >= 385;
            let right = r.x + r.w
                - if (hot || selected) && !preview {
                    42
                } else {
                    12
                };
            let width = right - x - if show_badge { 104 } else { 6 };
            p.text(bx(x, r.y + 2, width, 25), &row.title, 15, true, fg, false);
            p.text(
                bx(x, r.y + 25, width, 22),
                &row.display,
                12,
                false,
                muted,
                false,
            );
            if show_badge {
                p.text(bx(right - 102, r.y, 100, r.h), badge, 12, false, ink, true);
            }
            if (hot || selected) && !preview {
                self.icon_button(
                    p,
                    bx(r.x + r.w - 38, r.cy() - 16, 32, 32),
                    "close",
                    hide,
                    false,
                );
            }
        }
    }
}
