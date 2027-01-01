//! Draw the same rail, commands and drop markers in both its fixed and
//! expanded hover forms. Resolve order and viewport once per paint.
use super::organizer::accent;
mod commands;
mod footer;
mod rows;
mod sets;
use super::*;
use crate::state::{
    drag::{FIRST, ROW_HEIGHT, STEP},
    rail::{Destination, Header, Rail, Row, SplitRow},
    Organize as O,
};

struct RailFrame {
    w: i32,
    top: i32,
    bottom: i32,
    base: u32,
    ink: u32,
    narrow: bool,
    slots: usize,
}
impl App {
    pub(super) fn rail_ui(&mut self, p: &mut Canvas) {
        let w = self.rail_width();
        if w == 0 {
            return;
        }
        self.draw_rail(p, w, self.header(), self.h);
    }
    pub(crate) fn draw_rail(&mut self, p: &mut Canvas, w: i32, top: i32, bottom: i32) {
        let narrow = w < 100;
        let base = self.colors.or(
            if self.prefs.oled { 0x060a0c } else { 0x101b23 },
            self.colors.rail,
        );
        let ink = if self.private {
            self.colors.secondary_or(0xd1c1ff)
        } else {
            self.space_ink()
        };
        if !p.artwork(&self.glass, Art::Rail, bx(0, top, w, bottom - top), base) {
            p.fill(bx(0, top, w, bottom - top + 2), base);
        }
        p.fill(bx(w - 1, top, 1, bottom - top + 2), self.colors.rule(base));
        let rail = self.rail();
        let n = rail.rows.len();
        let current = rail.current;
        let slots = self.rail_slots();
        self.first = self.first.min(n.saturating_sub(slots));
        if !self.manual_scroll {
            self.first = rail.reveal(self.first, slots);
        }
        let preview = self.tab_drag.as_ref().and_then(|d| d.preview.clone());
        let frame = RailFrame {
            w,
            top,
            bottom,
            base,
            ink,
            narrow,
            slots,
        };
        self.rail_commands(p, &frame, &rail, preview.as_ref());
        let visible = &rail.rows[self.first..(self.first + slots).min(n)];
        if !narrow {
            sets::backdrops(p, visible, top + FIRST, w, base);
        }
        for (row, entry) in visible.iter().enumerate() {
            let index = entry.index;
            let y = top + FIRST + STEP * row as i32;
            let ink = entry.color.map_or(ink, accent);
            if let Some(part) = entry.split {
                let r = bx(8, y, w - 16, ROW_HEIGHT);
                if self.split_section(p, r, index, part) {
                    continue;
                }
            }
            if let Some(header) = entry.header {
                let dest = preview.as_ref().is_some_and(|p| {
                    matches!(&p.destination,
                    Destination::Append(g) if g == &self.tabs[index].group)
                });
                self.group_header(p, bx(8, y, w - 16, ROW_HEIGHT), index, header, ink, dest);
                continue;
            }
            let inset = if entry.split.is_some() && !narrow {
                6
            } else if entry.color.is_some() && !narrow {
                12
            } else {
                0
            };
            if entry.color.is_some() && inset != 0 {
                p.rounded(bx(12, y - 2, 2, STEP), 1, ink);
            }
            let pad = if entry.split.is_some() && !narrow {
                4
            } else {
                0
            };
            let a = bx(8 + inset, y, w - 16 - inset - pad, ROW_HEIGHT);
            self.tab_row(p, a, *entry, ink, base, self.first + row == current);
        }
        if let Some(mark) = &preview {
            if let Some(gap) = mark.gap {
                let x = if mark.color.is_some() && !narrow {
                    20
                } else {
                    7
                };
                let y = top + FIRST + STEP * gap as i32 - 3;
                let color = mark.color.map_or(self.colors.accent, accent);
                p.rounded(bx(x, y - 1, w - x - 7, 3), 2, color);
                p.circle(x as f32, y as f32, 3., color);
            }
        }
        self.rail_footer_ui(p, &frame, &rail);
    }
}
