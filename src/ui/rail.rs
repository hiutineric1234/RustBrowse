use super::organizer::accent;
use super::*;
use crate::state::{
    drag::{FIRST, ROW_HEIGHT, STEP},
    rail::{Destination, Header},
    Organize as O,
};

impl App {
    pub(super) fn rail_header(&mut self, p: &mut Canvas, limit: i32, tip: Option<&str>) {
        self.icon_button(
            p,
            bx(149, 7, 36, 34),
            "rail",
            Action::ToggleRail,
            self.prefs.compact_tabs,
        );
        let right = limit - 8;
        let count = self.tabs.len().to_string();
        let digits = p.measure(&count, 13, true).max(21) + 8;
        let label = if right - 190 >= p.measure("Search tabs", 14, true) + digits + 44 {
            "Search tabs"
        } else {
            "Tabs"
        };
        let full = p.measure(label, 14, true) + digits + 41;
        let named = self.prefs.tool_names && right >= 190 + full;
        let badge = bx(
            190,
            6,
            if named {
                full
            } else {
                (digits + 32).min(right - 190)
            },
            36,
        );
        let hot = self.target(badge, Action::Show(Panel::FindTabs));
        let active = self.panel == Panel::FindTabs;
        p.glass(
            badge,
            10,
            if active {
                TINT
            } else if hot {
                HOT
            } else {
                self.field()
            },
        );
        p.icon(
            "search",
            badge.x + 18,
            badge.cy(),
            if active || hot { MINT } else { SOFT },
        );
        if named {
            p.text(
                bx(badge.x + 35, badge.y, badge.w - digits - 39, badge.h),
                label,
                14,
                true,
                self.fg(),
                false,
            );
        }
        let number = bx(badge.x + badge.w - digits - 4, badge.y + 5, digits, 26);
        if named {
            p.rounded(number, 8, 0x0f2026);
        }
        p.text(
            number,
            &count,
            13,
            true,
            if self.private { 0xdbc8ff } else { MINT },
            true,
        );
        let title_x = badge.x + badge.w + 15;
        if right - title_x > 103 {
            let label = if hot {
                "Search all tabs"
            } else {
                tip.unwrap_or(&self.current().title)
            };
            p.text(
                bx(title_x, 6, right - title_x, 36),
                label,
                14,
                false,
                SOFT,
                false,
            );
        }
    }

    pub(super) fn rail_ui(&mut self, p: &mut Canvas) {
        let w = self.rail_width();
        if w == 0 {
            return;
        }
        self.draw_rail(p, w, self.header(), self.h);
    }
    pub(crate) fn draw_rail(&mut self, p: &mut Canvas, w: i32, top: i32, bottom: i32) {
        let narrow = w < 100;
        let base = if self.prefs.oled { 0x060a0c } else { 0x101b23 };
        let ink = if self.private {
            0xd1c1ff
        } else {
            self.space_ink()
        };
        p.fill(bx(0, top, w, bottom - top + 2), base);
        p.fill(bx(w - 1, top, 1, bottom - top + 2), STROKE);
        let split = !narrow && !self.private;
        let right = if split { 93 } else { 0 };
        let r = bx(9, top + 10, w - 18 - right, 39);
        if split {
            let toggle = bx(w - 95, top + 10, 86, 39);
            let hot = self.target(toggle, Action::Show(Panel::Split));
            let on = self.splitting() || self.panel == Panel::Split;
            p.glass(
                toggle,
                10,
                if hot {
                    HOT
                } else if on {
                    TINT
                } else {
                    self.field()
                },
            );
            p.icon(
                "split",
                toggle.x + 19,
                toggle.cy(),
                if on { MINT } else { SOFT },
            );
            p.text(
                bx(toggle.x + 34, toggle.y, 48, toggle.h),
                "Split",
                14,
                true,
                if on { MINT } else { self.fg() },
                false,
            );
        }
        let new = self.target(r, Action::New);
        p.glass(
            r,
            10,
            if self.private {
                0x423452
            } else if new {
                0xb7f5da
            } else {
                MINT
            },
        );
        let action_ink = if self.private { 0xf2e6ff } else { DEEP };
        p.icon(
            "new",
            if narrow { r.mid() } else { r.x + 19 },
            r.cy(),
            action_ink,
        );
        if !narrow {
            p.text(
                bx(r.x + 36, r.y, r.w - 40, r.h),
                "New tab",
                15,
                true,
                action_ink,
                false,
            );
        }
        let rail = self.rail();
        let n = rail.rows.len();
        let current = rail.current;
        let slots = self.rail_slots();
        self.first = self.first.min(n.saturating_sub(slots));
        if !self.manual_scroll {
            self.first = self
                .first
                .min(current)
                .max((current + 1).saturating_sub(slots));
        }
        let dragging = self.tab_drag.as_ref().is_some_and(|d| d.active());
        let preview = self.tab_drag.as_ref().and_then(|d| d.preview.clone());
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
            p.glass(r, 8, TINT);
            p.text(
                r.inner(3),
                hint,
                12,
                true,
                preview.as_ref().and_then(|p| p.color).map_or(MINT, accent),
                true,
            );
        } else if !narrow && !self.private {
            let create = bx(9, top + 54, 122, 28);
            let hot = self.target(create, Action::Show(Panel::EditGroup(None)));
            if hot {
                p.glass(create, 8, HOT);
            }
            p.icon(
                "new",
                create.x + 16,
                create.cy(),
                if hot { MINT } else { SOFT },
            );
            p.text(
                bx(create.x + 30, create.y, 91, 28),
                "New group",
                14,
                true,
                if hot { MINT } else { self.fg() },
                false,
            );
            if n <= slots && w >= 208 {
                p.text(
                    bx(w - 87, top + 54, 75, 28),
                    "Drag tabs",
                    12,
                    false,
                    SOFT,
                    true,
                );
            }
        } else {
            let label = if narrow {
                format!("{}/{}", current + 1, n)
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
                SOFT,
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
        for (row, entry) in rail.rows.iter().skip(self.first).take(slots).enumerate() {
            let index = entry.index;
            let y = top + FIRST + STEP * row as i32;
            let ink = entry.color.map_or(ink, accent);
            if let Some(header) = entry.header {
                let dest = preview.as_ref().is_some_and(|p| {
                    matches!(&p.destination,
                    Destination::Append(g) if g == &self.tabs[index].group)
                });
                self.group_header(p, bx(8, y, w - 16, ROW_HEIGHT), index, header, ink, dest);
                continue;
            }
            let inset = if entry.color.is_some() && !narrow {
                12
            } else {
                0
            };
            if inset != 0 {
                p.rounded(bx(11, y - 4, 3, STEP), 2, ink);
            }
            let a = bx(8 + inset, y, w - 16 - inset, ROW_HEIGHT);
            let id = self.tabs[index].id;
            let hot = self.target(a, Action::Select(id)) || self.hover == Some(Action::Close(id));
            let active = index == self.sel;
            let bg = if active {
                if self.private {
                    0x443354
                } else {
                    0x183e3a
                }
            } else if hot {
                self.field()
            } else {
                base
            };
            if hot || active {
                p.glass(a, 10, bg);
            }
            if active {
                p.rounded(bx(a.x + 1, a.y + 7, 4, a.h - 14), 2, MINT);
            } else if self.splitting()
                && self
                    .split_tree()
                    .is_some_and(|t| t.contains(crate::split::Pane::Tab(self.tabs[index].id)))
            {
                p.rounded(bx(2, a.y + 13, 3, 12), 2, SOFT);
            }
            let t = &self.tabs[index];
            let (cx, cy) = (a.x + if narrow { a.w / 2 } else { 21 }, a.cy());
            self.tab_symbol(p, t, (cx, cy), bg, ink);
            if !narrow {
                let title = crate::state::finder::title(&t.title);
                let width = a.w - if active || hot { 73 } else { 46 };
                let sub = self.tab_detail(t);
                let label = if title.is_empty() { "New tab" } else { title };
                let area = if sub.is_empty() {
                    bx(a.x + 40, a.y, width, a.h)
                } else {
                    bx(a.x + 40, a.y + 2, width, 23)
                };
                p.text(
                    area,
                    label,
                    15,
                    active,
                    if hot || active { self.fg() } else { 0xd8e4e6 },
                    false,
                );
                if !sub.is_empty() {
                    p.text(
                        bx(a.x + 40, a.y + 24, width, 19),
                        &sub,
                        12,
                        false,
                        if active { 0xb9e6de } else { SOFT },
                        false,
                    );
                }
                let close = bx(w - 40, a.cy() - 14, 28, 28);
                let hovered = self.target(close, Action::Close(id));
                if hovered {
                    p.glass(close, 7, HOT);
                }
                if hovered || active || hot {
                    p.icon(
                        "close",
                        close.mid(),
                        close.cy(),
                        if hovered { self.fg() } else { SOFT },
                    );
                }
            }
        }
        if let Some(mark) = &preview {
            if let Some(gap) = mark.gap {
                let x = if mark.color.is_some() && !narrow {
                    20
                } else {
                    7
                };
                let y = top + FIRST + STEP * gap as i32 - 3;
                let color = mark.color.map_or(MINT, accent);
                p.rounded(bx(x, y - 1, w - x - 7, 3), 2, color);
                p.circle(x as f32, y as f32, 3., color);
            }
        }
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
        p.fill(bx(12, y - 9, w - 24, 1), STROKE);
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
            let action = if self.private || narrow {
                Action::CloseCurrent
            } else {
                Action::Show(Panel::Groups(true))
            };
            let hot = self.target(r, action);
            if hot {
                p.glass(r, 10, HOT);
            }
            let close = self.private || narrow;
            p.icon(
                if close { "close" } else { "library" },
                r.x + 19,
                r.cy(),
                SOFT,
            );
            if !narrow {
                p.text(
                    bx(r.x + 38, y, r.w - 70, r.h),
                    if close { "Close tab" } else { "Saved groups" },
                    14,
                    true,
                    if hot { ink } else { 0xd4e0e1 },
                    false,
                );
                if !close {
                    p.text(
                        bx(w - 45, y, 32, r.h),
                        &self.saved().len().to_string(),
                        12,
                        true,
                        ink,
                        true,
                    );
                }
            }
        }
    }
    fn group_header(
        &mut self,
        p: &mut Canvas,
        a: Area,
        index: usize,
        header: Header,
        ink: u32,
        dest: bool,
    ) {
        let group = self.tabs[index].group.clone();
        let hot = self.target(a, Action::Organize(O::ToggleGroup(group.clone())));
        let selected = header.collapsed && self.current().group == group;
        let bg = crate::paint::mix(
            self.field(),
            ink,
            if dest {
                90
            } else if hot || selected {
                55
            } else {
                27
            },
        );
        if dest {
            p.glass(a, 9, ink);
        }
        p.glass(if dest { a.inner(2) } else { a }, 9, bg);
        if selected {
            p.rounded(bx(2, a.y + 6, 4, a.h - 12), 2, ink);
        }
        let arrow = if header.collapsed { "next" } else { "down" };
        if a.w < 84 {
            p.icon(arrow, a.mid(), a.cy() - 7, ink);
            p.text(
                bx(a.x, a.y + 16, a.w, 20),
                &header.count.to_string(),
                12,
                true,
                ink,
                true,
            );
            return;
        }
        let right = a.x + a.w;
        p.icon(arrow, a.x + 14, a.cy(), ink);
        p.text(
            bx(a.x + 27, a.y, a.w - 121, a.h),
            &group,
            15,
            true,
            ink,
            false,
        );
        let count_box = bx(right - 93, a.cy() - 12, 28, 24);
        p.rounded(count_box, 7, self.field());
        p.text(count_box, &header.count.to_string(), 13, true, ink, true);
        self.icon_button(
            p,
            bx(right - 62, a.cy() - 16, 29, 32),
            "new",
            Action::Organize(O::NewTabIn(group.clone())),
            false,
        );
        self.icon_button(
            p,
            bx(right - 32, a.cy() - 16, 29, 32),
            "more",
            Action::Organize(O::EditGroup(group)),
            false,
        );
    }
}
