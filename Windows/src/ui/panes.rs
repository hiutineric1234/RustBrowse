//! Split headers, drag handles and non-live pane placeholders. Live content
//! is owned by its original controller and is never copied into the chrome.
use super::*;
use sable_core::split::{content_area, Axis, Command as C, Pane, Plan};
mod menu;

/// Shared miniature used by the chooser and in the vertical tab list.
pub(super) fn split_glyph(p: &Canvas, x: i32, y: i32, main: bool, ink: u32) {
    let left = if main { 14 } else { 10 };
    let right = 22 - left;
    if main {
        p.rounded(bx(x - 12, y - 9, left, 18), 3, ink);
    } else {
        for dy in [-9, 1] {
            p.rounded(bx(x - 12, y + dy, left, 8), 2, ink);
        }
    }
    for dy in [-9, 1] {
        p.rounded(bx(x + left - 10, y + dy, right, 8), 2, ink);
    }
}
impl App {
    pub(super) fn paint_split(&mut self, dc: HDC, layout: Plan) {
        for divider in &layout.dividers {
            let r = divider.area;
            if r.w <= 0 || r.h <= 0 {
                continue;
            }
            let p = Canvas::region(dc, r, self.scale);
            let selected = self.drag.is_some_and(|d| d.bar.key == divider.key);
            let ink = if selected {
                self.colors.accent
            } else {
                self.colors.muted_or(0x6d8584)
            };
            p.fill(
                bx(0, 0, r.w + 1, r.h + 1),
                if selected {
                    self.colors.selected
                } else {
                    self.colors.surface_or(0x121d20)
                },
            );
            let grip = if divider.axis == Axis::Across {
                let size = (r.h - 4).clamp(1, 36);
                bx((r.w - 2).max(0) / 2, (r.h - size) / 2, r.w.min(2), size)
            } else {
                let size = (r.w - 4).clamp(1, 36);
                bx((r.w - size) / 2, (r.h - 2).max(0) / 2, size, r.h.min(2))
            };
            p.rounded(grip, 1, ink);
        }
        // Numbers follow the rail's stable tab order. Exchanging controller
        // slots never changes the number beside a title. Play keeps its icon.
        let mut number = 0;
        let web_count = layout.panes.len() - usize::from(layout.cell(Pane::Play).is_some());
        for i in 0..self.tabs.len() {
            if number == web_count {
                break;
            }
            let id = self.tabs[i].id;
            let pane = Pane::Tab(id);
            let Some(area) = layout.cell(pane) else {
                continue;
            };
            number += 1;
            let Some(body) = content_area(area) else {
                continue;
            };
            let cap = bx(area.x, area.y, area.w, body.y - area.y);
            let main = layout.main == Some(pane);
            let active = self.sel == i && !matches!(layout.main, Some(Pane::Play));
            if cap.h > 0 {
                self.pane_header(dc, cap, i, active, main, number);
            }
            let t = &self.tabs[i];
            if !t.live() {
                let mut p = Canvas::region(dc, body, self.scale)
                    .with_appearance(self.prefs.large_text, self.colors);
                p.fill(bx(0, 0, body.w + 1, body.h + 1), self.bg());
                if body.w < 50 || body.h < 24 {
                    self.target(body, Action::Split(C::Focus(id)));
                    continue;
                }
                let text = if let Some(msg) = &t.error {
                    msg.as_str()
                } else if t.url.is_empty() {
                    if active {
                        "Type in the address bar"
                    } else {
                        "Click to browse"
                    }
                } else {
                    "Loading…"
                };
                let center = body.h / 2;
                if body.h > 134 {
                    let ink = if main || active {
                        self.space_ink()
                    } else {
                        self.colors.muted
                    };
                    p.logo(body.w / 2, center - 22, 16, self.bg(), ink);
                }
                p.text(
                    bx(
                        10,
                        center + if body.h > 134 { 3 } else { -15 },
                        body.w - 20,
                        30,
                    ),
                    text,
                    14,
                    false,
                    self.colors.muted,
                    true,
                );
                self.target(body, Action::Split(C::Focus(id)));
            }
        }
    }
    fn pane_header(
        &mut self,
        dc: HDC,
        cap: Area,
        i: usize,
        active: bool,
        main: bool,
        number: usize,
    ) {
        let id = self.tabs[i].id;
        // Keep all three targets inside the real caption at any divider
        // position. A tiny pane prioritizes bringing its content to main.
        let close = cap.w >= 68 && cap.h >= 24;
        let remove = cap.w >= 139 && close;
        let right = cap.w - 3 - 30 * i32::from(close) - 30 * i32::from(remove);
        let hot = self.target(
            bx(cap.x, cap.y, right.max(1), cap.h),
            Action::Split(C::Focus(id)),
        );
        let bg = if active || main {
            self.colors.selected
        } else if hot {
            self.colors.hover
        } else {
            self.colors.surface_or(0x132025)
        };
        let mut p =
            Canvas::region(dc, cap, self.scale).with_appearance(self.prefs.large_text, self.colors);
        p.fill(bx(0, 0, cap.w + 1, cap.h + 1), bg);
        let t = &self.tabs[i];
        let left = if main && right >= 130 {
            let badge = bx(6, 4, if self.prefs.large_text { 72 } else { 62 }, cap.h - 8);
            p.rounded(badge, 7, self.colors.primary);
            p.text(
                badge,
                &format!("Main {number}"),
                12,
                true,
                self.colors.on_accent,
                true,
            );
            badge.x + badge.w + 9
        } else {
            if cap.w >= 15 && cap.h >= 15 {
                let ink = if active || main {
                    self.colors.on_selection
                } else if t.engine == Some(Engine::Servo) {
                    self.colors.accent
                } else {
                    self.colors.secondary_or(0xa8c9f3)
                };
                let digit = bx(3, 0, (right - 5).clamp(1, 22), cap.h);
                p.text(digit, &number.to_string(), 12, true, ink, true);
            }
            27
        };
        if right - left > 17 {
            let title = t.display_title();
            // The active URL already has its own editor. Other pane origins
            // are still available from the caption hint and tab menu.
            let name = if t.url.is_empty() { "New pane" } else { title };
            p.tab_label(
                bx(left, 0, right - left - 3, cap.h),
                name,
                self.prefs.tab_font,
                13,
                active || main,
                if active || main {
                    self.colors.on_selection
                } else {
                    self.fg()
                },
            );
        }
        if active || main {
            self.paint_split_selection(&p, Pane::Tab(id), cap, main, bg, self.space_ink());
        }
        for (offset, command) in [
            (63, Action::Split(C::Remove(Pane::Tab(id)))),
            (33, Action::Close(id)),
        ] {
            if (offset == 63 && !remove) || !close {
                continue;
            }
            let r = bx(cap.w - offset, 2, 30, cap.h - 4);
            let over = self.target(bx(cap.x + r.x, cap.y, r.w, cap.h), command);
            if over {
                p.glass(r, 7, self.colors.hover);
            }
            let color = if over {
                self.fg()
            } else if main || active {
                self.colors.on_selection
            } else {
                self.colors.muted
            };
            if offset == 63 {
                p.rounded(bx(r.mid() - 5, r.cy() - 1, 10, 2), 1, color);
            } else {
                p.icon("close", r.mid(), r.cy(), color);
            }
        }
    }
}
