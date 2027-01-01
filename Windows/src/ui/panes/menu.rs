//! Split chooser and layout actions share geometry with scroll and hit testing.
use super::*;
use sable_core::split::{Axis, MAX};
const ROW: i32 = 43;
const LAYOUT_BOTTOM: i32 = 129;
const ARRANGE: i32 = 42;
const DIRECTION: i32 = 45;
const ADD: i32 = 84;
const FOOT: i32 = 51;

impl App {
    fn split_tip(&self) -> String {
        let binding = crate::tools::Tool::NextPane
            .spec()
            .and_then(|cmd| self.prefs.binding(cmd));
        if self.split_tree().is_some() {
            if let Some(key) = binding {
                return format!("{}   Next pane", key.label());
            }
            return "Drag a divider to resize panes.".to_owned();
        }
        "Select a tab above to add it.".to_owned()
    }
    fn split_list_top(&self) -> i32 {
        LAYOUT_BOTTOM
            + if self.split_tree().is_some() {
                ARRANGE
            } else {
                0
            }
            + if self.main_split() { 0 } else { DIRECTION }
            + ADD
    }
    pub(crate) fn split_menu_height(&self) -> i32 {
        let h = if self.split_tree().is_some_and(|t| t.count() == MAX) {
            LAYOUT_BOTTOM + ARRANGE + 82 + FOOT
        } else {
            self.split_list_top() + ROW * self.split_candidates().len().clamp(1, 5) as i32 + FOOT
        };
        h.min(self.h - HEADER - 16)
    }
    pub(crate) fn split_rows(&self) -> usize {
        ((self.split_menu_height() - self.split_list_top() - FOOT) / ROW).max(1) as usize
    }

    fn layout_choices(&mut self, p: &mut Canvas, w: i32, main: bool) {
        let width = (w - 40) / 3;
        for (n, title, command) in [
            (0, "Free split", C::Main(false)),
            (1, "Main + sides", C::Main(true)),
            (2, "Canvas", C::Canvas(true)),
        ] {
            let r = bx(14 + n * (width + 6), 48, width, 47);
            let hot = self.target(r, Action::Split(command));
            let selected = if self.on_canvas() {
                n == 2
            } else {
                n == i32::from(main)
            };
            let ink = if selected {
                self.colors.on_selection
            } else {
                self.fg()
            };
            p.glass(
                r,
                11,
                if selected {
                    self.colors.selected
                } else if hot {
                    self.colors.hover
                } else {
                    self.colors.card
                },
            );
            let glyph = if selected || n == 2 {
                self.colors.accent
            } else {
                self.colors.muted
            };
            let compact = self.prefs.large_text || r.w < 118;
            if !compact {
                if n == 2 {
                    crate::ui::canvas::infinity(p, r.x + 21, r.cy(), glyph);
                } else {
                    split_glyph(p, r.x + 20, r.cy(), n == 1, glyph);
                }
            }
            let start = if compact { 4 } else { 38 };
            p.text(
                bx(r.x + start, r.y, r.w - start - 4, r.h),
                title,
                13,
                true,
                ink,
                compact,
            );
            if selected {
                p.rounded(
                    bx(r.x + 14, r.y + r.h - 3, r.w - 28, 2),
                    1,
                    self.colors.accent,
                );
            }
        }
        p.text(
            bx(14, 98, w - 28, 26),
            if self.on_canvas() {
                "Drag the page titles to slide through tabs."
            } else if main {
                "Select a pane to swap it into the largest area."
            } else {
                "Drag dividers to resize. Panes stay in place."
            },
            13,
            false,
            self.colors.muted,
            true,
        );
    }

    pub(in crate::ui) fn split_menu(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let count = self.split_tree().map_or(1, |t| t.count());
        let main = self.main_split();
        p.text(bx(17, 5, 112, 36), "Split view", 19, true, self.fg(), false);
        p.text(
            bx(130, 6, w - 300, 35),
            &format!("{count} of {MAX} panes"),
            13,
            false,
            self.colors.accent,
            true,
        );
        let save = count > 1;
        self.btn(
            p,
            bx(w - 159, 7, 112, 32),
            if save { "Save split" } else { "Saved" },
            Action::Show(if save {
                Panel::SaveSplit
            } else {
                Panel::Groups(true)
            }),
            if save { 2 } else { 0 },
        );
        self.layout_choices(p, w, main);
        let mut y = LAYOUT_BOTTOM;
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
            y += ARRANGE;
        }
        if count < MAX {
            if !main {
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
                    let ink = if selected {
                        self.colors.accent
                    } else {
                        self.fg()
                    };
                    p.glass(
                        r,
                        10,
                        if selected {
                            self.colors.selected
                        } else if hot {
                            self.colors.hover
                        } else {
                            self.colors.card
                        },
                    );
                    p.icon(icon, r.x + 24, r.cy(), ink);
                    p.text(bx(r.x + 32, r.y, r.w - 46, r.h), label, 14, true, ink, true);
                }
                y += DIRECTION;
            }
            let new = bx(14, y, (w - 36) / 2, 38);
            self.btn(p, new, "+   New pane", Action::Split(C::Add(None)), 1);
            let label = if self.game.paired {
                "Pop out Play"
            } else if self.game.opening() {
                "Opening Play…"
            } else if main {
                "Add Play"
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

            let items = self.split_candidates();
            let available = items.len().min(MAX - count);
            p.text(
                bx(17, top - 39, w - 164, 31),
                "Tabs in this space",
                13,
                true,
                self.colors.muted,
                false,
            );
            if available >= 2 {
                self.btn(
                    p,
                    bx(w - 137, top - 40, 122, 31),
                    &format!("Add {available} tabs"),
                    Action::Split(C::Fill),
                    2,
                );
            }
            p.fill(bx(14, top - 4, w - 28, 1), self.colors.border);
            let rows = self.split_rows();
            self.scroll = self.scroll.min(items.len().saturating_sub(rows));
            if items.is_empty() {
                p.text(
                    bx(14, top, w - 28, 39),
                    "Open more tabs here or add a new pane.",
                    13,
                    false,
                    self.colors.muted,
                    true,
                );
            }
            for (row, i) in items.iter().skip(self.scroll).take(rows).enumerate() {
                let rect = bx(11, top + row as i32 * ROW, w - 22, ROW - 3);
                let hot = self.target(rect, Action::Split(C::Add(Some(self.tabs[*i].id))));
                let t = &self.tabs[*i];
                if hot {
                    p.glass(rect, 9, self.colors.hover);
                }
                p.icon(
                    "new",
                    rect.x + 17,
                    rect.cy(),
                    if hot {
                        self.colors.accent
                    } else {
                        self.colors.muted
                    },
                );
                p.tab_label(
                    bx(46, rect.y, w - 171, rect.h),
                    t.display_title(),
                    self.prefs.tab_font,
                    14,
                    false,
                    self.fg(),
                );
                p.text(
                    bx(w - 115, rect.y, 97, rect.h),
                    if t.group == crate::session::DEFAULT {
                        ""
                    } else {
                        &t.group
                    },
                    12,
                    false,
                    self.colors.muted,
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
                    self.colors.muted,
                    false,
                );
            } else {
                p.control_label(
                    bx(17, h - 42, w - 181, 32),
                    &self.split_tip(),
                    13,
                    false,
                    self.colors.muted,
                );
            }
        } else {
            p.text(
                bx(17, y + 2, w - 34, 31),
                &format!("All {MAX} panes are in use."),
                15,
                true,
                self.colors.accent,
                false,
            );
            p.text(
                bx(17, y + 35, w - 34, 30),
                "Use − to keep the tab or × to close it.",
                13,
                false,
                self.colors.muted,
                false,
            );
            if self.game.paired {
                self.btn(
                    p,
                    bx(12, h - 43, 141, 33),
                    "Pop out Play",
                    Action::GameWindow,
                    0,
                );
            } else {
                p.control_label(
                    bx(17, h - 42, w - 181, 32),
                    &self.split_tip(),
                    13,
                    false,
                    self.colors.muted,
                );
            }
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
}
