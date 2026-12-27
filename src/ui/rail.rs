use super::organizer::accent;
use super::*;
use crate::state::{
    drag::{FIRST, STEP},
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
        let right = limit - 10;
        if right > 231 {
            let count = self
                .tabs
                .iter()
                .filter(|t| t.space == self.current().space)
                .count();
            let badge = bx(190, 11, 36, 26);
            p.glass(badge, 8, self.field());
            p.text(
                badge,
                &count.to_string(),
                13,
                true,
                if self.private { 0xcbbdff } else { MINT },
                true,
            );
        }
        if right > 292 {
            p.text(
                bx(241, 6, right - 244, 36),
                tip.unwrap_or(&self.current().title),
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
        let r = bx(9, top + 12, w - 18 - if split { 44 } else { 0 }, 37);
        if split {
            let toggle = bx(w - 46, top + 12, 37, 37);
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
                toggle.mid(),
                toggle.cy(),
                if on { MINT } else { SOFT },
            );
        }
        let new = self.target(r, Action::New);
        p.glass(
            r,
            10,
            if new {
                HOT
            } else if self.private {
                0x282338
            } else {
                TINT
            },
        );
        p.icon("new", r.x + 19, r.cy(), ink);
        if !narrow {
            p.text(
                bx(r.x + 37, r.y, r.w - if r.w >= 156 { 93 } else { 42 }, r.h),
                "New tab",
                14,
                true,
                ink,
                false,
            );
            if let Some(cmd) = crate::commands::COMMANDS.iter().find(|cmd| cmd.id == "new") {
                if let Some(key) = self.prefs.binding(cmd) {
                    let label = key.label().replace(" + ", " ");
                    if r.w >= 156 && label.len() <= 7 {
                        p.text(
                            bx(r.x + r.w - 56, r.y, 51, r.h),
                            &label,
                            12,
                            false,
                            SOFT,
                            true,
                        );
                    }
                }
            }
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
            let create = bx(9, top + 54, 108, 28);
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
                bx(create.x + 30, create.y, 78, 28),
                "New group",
                13,
                true,
                if hot { MINT } else { 0xb9ccc8 },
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
                self.group_header(p, bx(8, y, w - 16, 38), index, header, ink, dest);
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
            let a = bx(8 + inset, y, w - 16 - inset, 38);
            let id = self.tabs[index].id;
            let hot = self.target(a, Action::Select(id)) || self.hover == Some(Action::Close(id));
            let active = index == self.sel;
            let bg = if active {
                if self.private {
                    0x282337
                } else {
                    0x15252a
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
                p.rounded(bx(2, a.y + 8, 3, 22), 2, ink);
            } else if self.splitting()
                && self
                    .split_tree()
                    .is_some_and(|t| t.contains(crate::split::Pane::Tab(self.tabs[index].id)))
            {
                p.rounded(bx(2, a.y + 13, 3, 12), 2, SOFT);
            }
            let t = &self.tabs[index];
            let (cx, cy) = (a.x + 20, a.cy());
            if t.pinned {
                p.icon("pin", cx, cy, ink);
            } else if t.url.is_empty() {
                p.logo(cx, cy, 8, bg, ink);
            } else if t.parked.is_some() {
                p.icon("game", cx, cy, 0xcbbdff);
            } else if t.ticket == 0 || t.page.as_ref().is_some_and(|v| v.suspended) {
                p.icon("pause", cx, cy, SUB);
            } else {
                let color = if t.engine == Some(Engine::Servo) {
                    MINT
                } else {
                    0xb1c9f0
                };
                let letter = host(&t.url)
                    .trim_start_matches("www.")
                    .chars()
                    .next()
                    .unwrap_or('·')
                    .to_uppercase()
                    .to_string();
                let icon = bx(cx - 11, cy - 11, 22, 22);
                p.rounded(
                    icon,
                    6,
                    if t.engine == Some(Engine::Servo) {
                        TINT
                    } else {
                        0x1b2738
                    },
                );
                p.text(icon, &letter, 13, true, color, true);
            }
            if !narrow {
                let label = t.parked.map(|m| format!("{} · {}", m.name(), t.title));
                p.text(
                    bx(a.x + 39, a.y, a.w - 74, a.h),
                    label.as_deref().unwrap_or(&t.title),
                    13,
                    active,
                    if hot || active { self.fg() } else { 0xa7b9b7 },
                    false,
                );
                let close = bx(w - 40, a.y + 6, 26, 26);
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
        let y = bottom - 52;
        let y = if self.private {
            y
        } else {
            self.spaces_button(p, bx(9, y, w - 18, 38), narrow);
            y - 46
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
                    13,
                    false,
                    if hot { ink } else { 0xb5c5c3 },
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
            p.rounded(bx(2, a.y + 8, 3, 22), 2, ink);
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
            bx(a.x + 27, a.y, a.w - 121, 38),
            &group,
            14,
            true,
            ink,
            false,
        );
        p.text(
            bx(right - 93, a.y, 30, 38),
            &header.count.to_string(),
            12,
            true,
            ink,
            true,
        );
        self.icon_button(
            p,
            bx(right - 62, a.y + 4, 29, 30),
            "new",
            Action::Organize(O::NewTabIn(group.clone())),
            false,
        );
        self.icon_button(
            p,
            bx(right - 32, a.y + 4, 29, 30),
            "more",
            Action::Organize(O::EditGroup(group)),
            false,
        );
    }
}
