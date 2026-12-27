use super::*;
use crate::split::{Axis, Command as C, Pane, Plan, CAPTION, MAX};
const ROW: i32 = 43;
impl App {
    fn split_list_top(&self) -> i32 {
        if self.split_tree().is_some() {
            206
        } else {
            161
        }
    }
    pub(crate) fn split_menu_height(&self) -> i32 {
        let rows = if self.split_tree().is_some_and(|t| t.count() == MAX) {
            0
        } else {
            self.split_candidates().len().clamp(1, 5) as i32
        };
        (self.split_list_top() + ROW * rows + 51).min(self.h - TOP - 16)
    }
    pub(crate) fn split_rows(&self) -> usize {
        ((self.split_menu_height() - self.split_list_top() - 51) / ROW).max(1) as usize
    }
    pub(super) fn split_menu(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let count = self.split_tree().map_or(1, |t| t.count());
        let more = count < MAX;
        p.text(bx(17, 5, 142, 36), "Split view", 19, true, self.fg(), false);
        p.text(
            bx(150, 6, w - 210, 35),
            &format!("{count} of {MAX} panes"),
            13,
            false,
            MINT,
            true,
        );
        p.fill(bx(15, 48, w - 30, 1), STROKE);
        let mut y = 59;
        if count > 1 {
            for (i, (label, cmd)) in [
                ("Grid", C::Grid),
                ("Rotate", C::Rotate),
                ("Swap", C::Swap),
                ("Balance", C::Balance),
            ]
            .into_iter()
            .enumerate()
            {
                let width = (w - 24) / 4;
                self.btn(
                    p,
                    bx(15 + i as i32 * width, y, width - 6, 34),
                    label,
                    Action::Split(cmd),
                    0,
                );
            }
            y += 45;
        }
        if more {
            for (i, (label, icon, axis)) in [
                ("Add right", "split", Axis::Across),
                ("Add below", "split-down", Axis::Down),
            ]
            .into_iter()
            .enumerate()
            {
                let width = (w - 23) / 2;
                let r = bx(14 + i as i32 * width, y, width - 6, 37);
                let hot = self.target(r, Action::Split(C::Direction(axis)));
                let selected = axis == self.split_axis;
                let ink = if selected { MINT } else { self.fg() };
                p.glass(
                    r,
                    10,
                    if selected {
                        TINT
                    } else if hot {
                        HOT
                    } else {
                        CARD
                    },
                );
                p.icon(icon, r.x + 24, r.cy(), ink);
                p.text(bx(r.x + 32, r.y, r.w - 46, r.h), label, 14, true, ink, true);
            }
            let new = bx(14, y + 46, (w - 36) / 2, 38);
            self.btn(p, new, "+   New pane", Action::Split(C::Add(None)), 1);
            let label = if self.game.paired {
                "Pop out Play"
            } else if self.game.opening() {
                "Opening Play…"
            } else {
                "Play on the left"
            };
            self.btn(
                p,
                bx(new.x + new.w + 8, new.y, new.w, new.h),
                label,
                if self.game.paired {
                    Action::GameWindow
                } else {
                    Action::PlayLeft
                },
                2,
            );
            let top = self.split_list_top();
            p.fill(bx(14, top - 9, w - 28, 1), STROKE);
            let items = self.split_candidates();
            let rows = self.split_rows();
            self.scroll = self.scroll.min(items.len().saturating_sub(rows));
            if items.is_empty() {
                p.text(
                    bx(14, top, w - 28, 39),
                    "You can also add an open tab from this space.",
                    13,
                    false,
                    SOFT,
                    true,
                );
            }
            for (row, i) in items.iter().skip(self.scroll).take(rows).enumerate() {
                let rect = bx(11, top + row as i32 * ROW, w - 22, ROW - 3);
                let hot = self.target(rect, Action::Split(C::Add(Some(self.tabs[*i].id))));
                let t = &self.tabs[*i];
                if hot {
                    p.glass(rect, 9, HOT);
                }
                p.icon("new", rect.x + 17, rect.cy(), if hot { MINT } else { SOFT });
                p.text(
                    bx(46, rect.y, w - 171, rect.h),
                    &t.title,
                    14,
                    false,
                    self.fg(),
                    false,
                );
                p.text(
                    bx(w - 115, rect.y, 97, rect.h),
                    &t.group,
                    12,
                    false,
                    SOFT,
                    true,
                );
            }
            if items.len() > rows {
                self.icon_button(
                    p,
                    bx(10, h - 42, 33, 32),
                    "up",
                    Action::Scroll(-(rows as i32)),
                    false,
                );
                self.icon_button(
                    p,
                    bx(45, h - 42, 33, 32),
                    "down",
                    Action::Scroll(rows as i32),
                    false,
                );
                p.text(
                    bx(81, h - 42, 125, 32),
                    &format!(
                        "{}–{} of {}",
                        self.scroll + 1,
                        (self.scroll + rows).min(items.len()),
                        items.len()
                    ),
                    12,
                    false,
                    SOFT,
                    false,
                );
            } else {
                p.text(
                    bx(17, h - 42, w - 181, 32),
                    "Drag a divider to resize panes.",
                    13,
                    false,
                    SOFT,
                    false,
                );
            }
        } else {
            p.text(
                bx(17, y + 4, w - 34, 31),
                "All four panes are in use.",
                15,
                true,
                MINT,
                false,
            );
            p.text(
                bx(17, y + 37, w - 34, 28),
                "Remove a pane to make room. Its tab will stay open.",
                13,
                false,
                SOFT,
                false,
            );
        }
        if count > 1 {
            self.btn(
                p,
                bx(w - 151, h - 43, 136, 33),
                "Exit split",
                Action::Split(C::Exit),
                2,
            );
        }
    }
    pub(super) fn paint_split(&mut self, dc: HDC, layout: Plan) {
        for divider in layout.dividers {
            let r = divider.area;
            let p = Canvas::region(dc, r, self.scale);
            let selected = self.drag.is_some_and(|d| d.bar.key == divider.key);
            let ink = if selected { MINT } else { 0x6d8584 };
            p.fill(
                bx(0, 0, r.w + 1, r.h + 1),
                if selected { TINT } else { 0x121d20 },
            );
            let grip = if divider.axis == Axis::Across {
                bx(r.w / 2 - 1, r.h / 2 - 18, 2, 36)
            } else {
                bx(r.w / 2 - 18, r.h / 2 - 1, 36, 2)
            };
            p.rounded(grip, 1, ink);
        }
        for (pane, area) in layout.panes {
            let Pane::Tab(id) = pane else { continue };
            let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
                continue;
            };
            let active = self.sel == i;
            let cap = bx(area.x, area.y, area.w, CAPTION);
            let hot = self.target(cap, Action::Split(C::Focus(id)));
            let close = bx(area.x + area.w - 32, area.y + 2, 29, CAPTION - 4);
            let remove = self.target(close, Action::Split(C::Remove(pane)));
            let t = &self.tabs[i];
            let bg = if active {
                TINT
            } else if hot {
                HOT
            } else {
                0x132025
            };
            let ink = if active { self.space_ink() } else { SOFT };
            {
                let mut p =
                    Canvas::region(dc, cap, self.scale).with_text_size(self.prefs.large_text);
                p.fill(bx(0, 0, area.w + 1, CAPTION + 1), bg);
                p.circle(
                    14.,
                    15.,
                    3.,
                    if t.engine == Some(Engine::Servo) {
                        MINT
                    } else {
                        0x9bbdf3
                    },
                );
                let name = if t.url.is_empty() {
                    "New pane".into()
                } else {
                    let host = host(&t.url);
                    if host.is_empty() {
                        t.title.clone()
                    } else {
                        format!("{host}    ·    {}", t.title)
                    }
                };
                p.text(
                    bx(26, 0, area.w - 62, CAPTION),
                    &name,
                    13,
                    active,
                    if active { self.fg() } else { 0xb1bebd },
                    false,
                );
                if remove {
                    p.glass(bx(area.w - 32, 2, 29, CAPTION - 4), 7, HOT);
                }
                p.icon(
                    "close",
                    area.w - 18,
                    CAPTION / 2,
                    if remove { self.fg() } else { ink },
                );
                if active {
                    p.fill(bx(0, CAPTION - 2, area.w + 1, 2), ink);
                }
            }
            if !t.live() {
                let body = bx(area.x, area.y + CAPTION, area.w, (area.h - CAPTION).max(1));
                let mut p =
                    Canvas::region(dc, body, self.scale).with_text_size(self.prefs.large_text);
                p.fill(bx(0, 0, body.w + 1, body.h + 1), self.bg());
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
                    SOFT,
                    true,
                );
                self.target(body, Action::Split(C::Focus(id)));
            }
        }
    }
}
