//! Toolbar pins and shortcuts share the same command catalogue. Keep
//! only the hovered, selected or keyboard-focused row visually prominent.
use super::*;
use crate::{
    commands::COMMANDS,
    settings::{Filter, KeyNav},
};

impl App {
    fn shortcut_filters(&mut self, p: &mut Canvas, win: &Window, bounds: Area) {
        let mut left = bounds.x;
        let weights = [14, 27, 15, 23, 21];
        let mut taken = 0;
        for (filter, weight) in Filter::ALL.into_iter().zip(weights) {
            taken += weight;
            let right = bounds.x + bounds.w * taken / 100;
            let r = bx(left, 55, right - left - 2, 32);
            left = right;
            let active = win.filter == filter;
            let hot = self.target(r, Action::BrowseKeys(KeyNav::Filter(filter)));
            if active || hot {
                p.rounded(
                    r,
                    8,
                    if active {
                        self.colors.selected
                    } else {
                        self.colors.hover
                    },
                );
            }
            p.text(
                r,
                filter.title(),
                13,
                active,
                if active {
                    self.colors.on_selection
                } else if hot {
                    self.fg()
                } else {
                    self.colors.muted
                },
                true,
            );
        }
    }

    pub(super) fn preferences_list(&mut self, p: &mut Canvas, win: &mut Window, r: Area) {
        let keys = win.section == Section::Shortcuts;
        let (x, w) = (r.x, r.w);
        if keys {
            self.btn(
                p,
                bx(x + w - 151, 17, 151, 36),
                "Restore defaults",
                Action::Configure(Section::Reset),
                0,
            );
        }
        if keys && win.capture.is_none() {
            self.shortcut_filters(p, win, r);
        } else {
            let help = if keys {
                "Press new keys. Esc cancels. Backspace or Delete clears."
            } else {
                "Pin a tool to the top bar. Select it again to unpin."
            };
            p.control_label(
                bx(x, 54, w, 31),
                help,
                13,
                false,
                if keys {
                    self.colors.accent
                } else {
                    self.colors.muted
                },
            );
        }
        let commands = COMMANDS
            .iter()
            .enumerate()
            .filter(|(_, cmd)| {
                if keys {
                    win.filter.includes(cmd, &self.prefs)
                } else {
                    cmd.tool.pinnable(self)
                }
            })
            .collect::<Vec<_>>();
        let n = commands.len();
        let count = ((r.h - 151) / 49).max(1) as usize;
        if keys {
            if let Some(id) = win.capture.or(win.focused) {
                if let Some(row) = commands.iter().position(|(index, _)| *index == id) {
                    win.scroll = win.scroll.min(row).max((row + 1).saturating_sub(count));
                } else {
                    win.focused = None;
                    win.capture = None;
                }
            }
            if n == 0 {
                p.text(
                    bx(x, 130, w, 36),
                    if win.filter == Filter::Custom {
                        "No custom shortcuts yet"
                    } else {
                        "No shortcuts assigned"
                    },
                    16,
                    true,
                    self.fg(),
                    true,
                );
                p.text(
                    bx(x, 166, w, 36),
                    "Select All, then choose a command to set its keys.",
                    13,
                    false,
                    self.colors.muted,
                    true,
                );
                return;
            }
        }
        win.scroll = win.scroll.min(n.saturating_sub(count));
        for (row, &(i, cmd)) in commands.iter().skip(win.scroll).take(count).enumerate() {
            let rect = bx(x, 94 + row as i32 * 49, w, 44);
            let active = win.capture == Some(i);
            let action = if keys {
                Action::Bind(i)
            } else {
                Action::Pin(cmd.tool.clone())
            };
            let hot = self.target(rect, action);
            let focused = win.focused == Some(i);
            if active || hot || focused {
                p.rounded(
                    rect,
                    8,
                    if active || focused {
                        self.colors.selected
                    } else {
                        self.colors.hover
                    },
                );
            } else if row != 0 {
                p.fill(
                    bx(x + 10, rect.y - 3, w - 20, 1),
                    self.colors.rule(self.bg()),
                );
            }
            let reset = keys && self.prefs.keys.contains_key(cmd.id);
            let size = if keys { 176 } else { 92 };
            let field = bx(
                x + w - size - if reset { 85 } else { 10 },
                rect.y + 6,
                size,
                32,
            );
            p.control_label(
                bx(x + 13, rect.y, field.x - x - 20, rect.h),
                cmd.title,
                14,
                active,
                if focused || active {
                    self.colors.on_selection
                } else {
                    self.fg()
                },
            );
            let pinned = self.prefs.pinned.contains(&cmd.tool);
            let label = if !keys {
                if pinned {
                    "Pinned".to_owned()
                } else {
                    "Pin".to_owned()
                }
            } else if active {
                "Press keys…".into()
            } else {
                self.prefs
                    .binding(cmd)
                    .map(|k| k.label())
                    .unwrap_or_else(|| {
                        if focused || hot {
                            "Click to set"
                        } else {
                            "—"
                        }
                        .into()
                    })
            };
            let on = if keys {
                active || self.prefs.binding(cmd).is_some()
            } else {
                pinned
            };
            let focused = active || focused;
            if active || hot || (!keys && pinned) {
                p.rounded(
                    field,
                    7,
                    if active || pinned && !keys {
                        self.colors.selected
                    } else {
                        self.field()
                    },
                );
            }
            let ink = if focused && (!hot || active) || !keys && pinned {
                self.colors.on_selection
            } else if on {
                self.colors.accent
            } else {
                self.colors.muted
            };
            p.text(field, &label, 13, active, ink, true);
            if reset {
                self.btn(
                    p,
                    bx(x + w - 78, rect.y + 6, 69, 32),
                    "Reset",
                    Action::DefaultKey(i),
                    0,
                );
            }
        }
        if win.message.is_some() {
            return;
        }
        if keys && win.capture.is_none() {
            p.text(
                bx(x + 25, r.h - 49, w - 50, 35),
                "← →  Filter     ↑ ↓  Choose     Enter  Set",
                12,
                false,
                self.colors.muted,
                true,
            );
        }
        if n > count {
            self.icon_button(
                p,
                bx(x, r.h - 49, 37, 35),
                "up",
                Action::Scroll(-(count as i32)),
                false,
            );
            self.icon_button(
                p,
                bx(x + w - 37, r.h - 49, 37, 35),
                "down",
                Action::Scroll(count as i32),
                false,
            );
            if !keys || win.capture.is_some() {
                p.text(
                    bx(x + 44, r.h - 49, w - 88, 35),
                    &format!(
                        "{}–{} of {n}     ·     Scroll for more",
                        win.scroll + 1,
                        (win.scroll + count).min(n)
                    ),
                    13,
                    false,
                    self.colors.muted,
                    true,
                );
            }
        }
    }
}
