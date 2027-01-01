//! New tab, split, creation and scroll commands above the visible rows.
use super::*;
use crate::state::drag::Preview;

impl App {
    pub(super) fn rail_commands(
        &mut self,
        p: &mut Canvas,
        frame: &RailFrame,
        rail: &Rail,
        preview: Option<&Preview>,
    ) {
        let RailFrame {
            w,
            top,
            ink,
            narrow,
            slots,
            ..
        } = *frame;
        let current = rail.current;
        let n = rail.rows.len();
        let split = !narrow && !self.private;
        let show_name = self.prefs.tool_names;
        let extra = if !split {
            0
        } else if show_name {
            83
        } else {
            40
        };
        let r = bx(9, top + 9, w - 18 - extra, 38);
        if split {
            let toggle = bx(w - 9 - extra + 3, r.y, extra - 3, r.h);
            let hot = self.target(toggle, Action::Show(Panel::Split));
            let on = self.splitting() || self.panel == Panel::Split;
            if hot || self.panel == Panel::Split {
                p.rounded(
                    toggle,
                    8,
                    if hot {
                        self.colors.hover
                    } else {
                        self.colors.selected
                    },
                );
            }
            let color = if hot {
                self.fg()
            } else if on {
                self.colors.accent
            } else {
                self.colors.muted
            };
            p.icon("split", toggle.x + 18, toggle.cy(), color);
            if show_name {
                p.control_label(
                    bx(toggle.x + 35, toggle.y, toggle.w - 36, toggle.h),
                    "Split",
                    13,
                    false,
                    color,
                );
            }
        }
        let hot = self.target(r, Action::New);
        if hot {
            p.rounded(r, 8, self.colors.hover);
        }
        let color = if hot { ink } else { self.fg() };
        p.icon(
            "new",
            if narrow { r.mid() } else { r.x + 19 },
            r.cy(),
            color,
        );
        if !narrow {
            p.control_label(
                bx(r.x + 36, r.y, r.w - 37, r.h),
                "New tab",
                13,
                false,
                color,
            );
        }
        let dragging = self.tab_drag.as_ref().is_some_and(|d| d.active());
        let outside = !(self.first..self.first + slots).contains(&current);
        if dragging && !narrow {
            let hint = preview.as_ref().map_or_else(
                || {
                    if self.tab_drag.as_ref().is_some_and(|d| d.whole()) {
                        "Drag to reorder groups"
                    } else {
                        "Drop here to ungroup"
                    }
                },
                |p| p.label.as_str(),
            );
            let r = bx(9, top + 54, w - 18, 28);
            p.glass(r, 8, self.colors.selected);
            p.text(
                r.inner(3),
                hint,
                12,
                true,
                preview
                    .as_ref()
                    .and_then(|p| p.color)
                    .map_or(self.colors.accent, accent),
                true,
            );
        } else if !narrow && (!self.private || outside) {
            let right = w - if n > slots { 77 } else { 9 };
            let create = bx(right - 69, top + 53, 69, 29);
            if !self.private {
                let hot = self.target(create, Action::Show(Panel::EditGroup(None)));
                if hot {
                    p.rounded(create, 8, self.colors.hover);
                }
                let cmd = if hot {
                    self.colors.accent
                } else {
                    self.colors.muted
                };
                p.icon("new", create.x + 12, create.cy(), cmd);
                p.tab_label(
                    bx(create.x + 22, create.y, 47, create.h),
                    "Group",
                    self.prefs.tab_font,
                    12,
                    false,
                    cmd,
                );
            }
            if outside {
                let end = if self.private { right } else { create.x - 2 };
                let show = bx(9, top + 53, end - 9, 29);
                let hot = self.target(show, Action::RevealTab);
                let fg = if hot {
                    self.fg()
                } else {
                    self.colors.on_selection
                };
                p.rounded(
                    show,
                    8,
                    if hot {
                        self.colors.hover
                    } else {
                        self.colors.selected
                    },
                );
                p.icon(
                    if current < self.first { "up" } else { "down" },
                    show.x + 12,
                    show.cy(),
                    fg,
                );
                let caption = if show.w >= 106 {
                    "Current tab"
                } else if show.w < 84 {
                    "Here"
                } else {
                    "Current"
                };
                p.tab_label(
                    bx(show.x + 23, show.y, show.w - 25, show.h),
                    caption,
                    self.prefs.tab_font,
                    12,
                    true,
                    fg,
                );
            } else {
                let count = rail.order.len();
                p.tab_label(
                    bx(15, top + 53, create.x - 16, 29),
                    &format!("Tabs  {count}"),
                    self.prefs.tab_font,
                    12,
                    false,
                    self.colors.muted,
                );
            }
        } else {
            let label = if narrow {
                rail.compact_position(self.sel)
            } else {
                "Private tabs".into()
            };
            p.text(
                bx(
                    if narrow { 0 } else { 16 },
                    top + 54,
                    if narrow { w } else { w - 92 },
                    28,
                ),
                &label,
                12,
                true,
                self.colors.muted,
                narrow,
            );
        }
        if n > slots && !narrow && !dragging {
            for (x, icon, delta) in [(w - 72, "up", -1), (w - 41, "down", 1)] {
                self.icon_button(
                    p,
                    bx(x, top + 54, 29, 27),
                    icon,
                    Action::ScrollRail(delta * slots as i32),
                    false,
                );
            }
        }
    }
}
