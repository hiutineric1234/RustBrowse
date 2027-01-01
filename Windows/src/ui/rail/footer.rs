//! Space selector, saved tabs and compact navigation.
use super::*;
impl App {
    fn spaces_button(&mut self, p: &mut Canvas, r: Area, narrow: bool) {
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
        let hot = self.target(label, Action::Show(Panel::Spaces));
        if hot || self.panel == Panel::Spaces {
            p.glass(
                label,
                8,
                if hot {
                    self.colors.hover
                } else {
                    self.colors.selected
                },
            );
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
            p.tab_label(
                bx(label.x + 32, label.y, label.w - 34, label.h),
                &self.current_space().name,
                self.prefs.tab_font,
                13,
                true,
                self.fg(),
            );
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
                if hot {
                    p.rounded(tile, 7, self.colors.hover);
                }
                p.icon(
                    icon,
                    area.mid(),
                    area.cy(),
                    if hot { self.fg() } else { self.colors.muted },
                );
            } else {
                p.icon(
                    icon,
                    area.mid(),
                    area.cy(),
                    self.colors.or(0x526164, self.colors.border),
                );
            }
        }
    }
    pub(super) fn rail_footer_ui(&mut self, p: &mut Canvas, frame: &RailFrame, rail: &Rail) {
        let RailFrame {
            w,
            bottom,
            base,
            ink,
            narrow,
            slots,
            ..
        } = *frame;
        let n = rail.rows.len();
        let y = if self.private {
            bottom - 52
        } else {
            let row = if narrow {
                bx(3, bottom - 68, w - 6, 60)
            } else {
                bx(9, bottom - 62, w - 18, 50)
            };
            self.spaces_button(p, row, narrow);
            bottom - 111
        };
        p.fill(bx(12, y - 9, w - 24, 1), self.colors.rule(base));
        if narrow && n > slots {
            self.icon_button(
                p,
                bx(4, y, 23, 34),
                "up",
                Action::ScrollRail(-(slots as i32)),
                false,
            );
            self.icon_button(
                p,
                bx(29, y, 23, 34),
                "down",
                Action::ScrollRail(slots as i32),
                false,
            );
        } else {
            let r = bx(9, y, w - 18, 38);
            let action = if narrow && rail.play_is_main() {
                let Some(peer) = self.game.peer else {
                    return;
                };
                Action::AskClosePlay(peer.pid)
            } else if self.private || narrow {
                Action::CloseCurrent
            } else {
                Action::Show(Panel::Groups(true))
            };
            let hot = self.target(r, action);
            if hot {
                p.glass(r, 10, self.colors.hover);
            }
            let close = self.private || narrow;
            p.icon(
                if close { "close" } else { "library" },
                r.x + 19,
                r.cy(),
                self.colors.muted,
            );
            if !narrow {
                p.control_label(
                    bx(r.x + 38, y, r.w - 70, r.h),
                    if close { "Close tab" } else { "Saved tabs" },
                    14,
                    false,
                    if hot {
                        ink
                    } else {
                        self.colors.text_or(0xd4e0e1)
                    },
                );
                if !close && !self.saved().is_empty() {
                    p.text(
                        bx(w - 45, y, 32, r.h),
                        &self.saved().len().to_string(),
                        12,
                        false,
                        self.colors.muted,
                        true,
                    );
                }
            }
        }
    }
}
