//! The tabs on a pane and the page names in the bottom switcher share the
//! same stable tab identities. During a drag no WebView is moved or reloaded.
use super::*;
use crate::state::canvas::{DropTarget, StackCommand as S, VideoCommand as V};

fn grip(p: &Canvas, x: i32, color: u32) {
    for n in -1..=1 {
        p.rounded(bx(x + 4 * n, 11, 2, 10), 1, color);
    }
}

impl App {
    fn strip_button(&mut self, p: &mut Canvas, x: i32, action: Action) {
        let hot = self.target(bx(x, self.header(), 28, CAPTION), action.clone());
        if hot {
            p.rounded(bx(x + 2, 3, 24, 25), 6, self.colors.hover);
        }
        let ink = if hot { self.colors.accent } else { self.fg() };
        let mid = x + 14;
        match action {
            Action::VideoButton(_, V::PlayPause) => {
                p.line(
                    &[(mid - 7, 9), (mid, 15), (mid - 7, 21), (mid - 7, 9)],
                    ink,
                    1.6,
                );
                p.rounded(bx(mid + 3, 9, 2, 13), 1, ink);
                p.rounded(bx(mid + 7, 9, 2, 13), 1, ink);
            }
            Action::VideoButton(_, V::Mute) => p.icon("sound", mid, 15, ink),
            Action::VideoButton(_, v @ (V::Quieter | V::Louder)) => {
                p.rounded(bx(mid - 6, 14, 13, 2), 1, ink);
                if v == V::Louder {
                    p.rounded(bx(mid, 9, 2, 12), 1, ink);
                }
            }
            Action::Stack(S::Add(_)) => p.icon("new", mid, 15, ink),
            Action::Stack(S::Step(_, next)) => {
                let d = if next { 1 } else { -1 };
                p.line(
                    &[(mid - d * 2, 10), (mid + d * 3, 15), (mid - d * 2, 20)],
                    ink,
                    1.6,
                );
            }
            Action::Stack(S::Detach(_)) => {
                p.line(
                    &[
                        (mid - 1, 9),
                        (mid - 7, 9),
                        (mid - 7, 22),
                        (mid + 5, 22),
                        (mid + 5, 17),
                    ],
                    ink,
                    1.5,
                );
                p.line(&[(mid - 1, 16), (mid + 6, 9)], ink, 1.5);
                p.line(&[(mid + 1, 9), (mid + 6, 9), (mid + 6, 14)], ink, 1.5);
            }
            Action::Close(_) => p.icon("close", mid, 15, ink),
            _ => {}
        }
    }

    pub(super) fn pane_strip(&mut self, p: &mut Canvas, area: Area, index: usize, i: usize) {
        let left = area.x.max(0);
        let right = (area.x + area.w).min(self.w);
        let width = right - left;
        let face = self.tabs[i].id;
        let top = self.header();
        let selected = self.sel == i;
        let active = selected && width == area.w && !self.canvas.panning();
        let accent = self.space_ink();
        let base = self.colors.surface_or(0x101d29);
        let focus = Action::Split(C::Focus(face));
        let hot = self.target(bx(left, top, width, CAPTION), focus);
        let dragging = self.canvas.tab_drop();
        let over = dragging.is_some_and(|(_, target)| {
            matches!(target,
            Some(DropTarget::Pane{face:f,..}) if f==face)
        });
        let bg = if over {
            self.colors.selected
        } else if hot && !selected {
            self.colors.hover
        } else {
            base
        };
        p.fill(bx(left, 0, width, CAPTION + 1), bg);
        let ink = if over {
            self.colors.on_selection
        } else if selected {
            accent
        } else {
            self.colors.muted
        };
        let num = (index + 1).to_string();
        if width < 56 {
            if width >= 19 {
                let xx = (left + right) / 2;
                let step = if area.x < 0 { 4 } else { -4 };
                p.line(&[(xx + step, 10), (xx, 15), (xx + step, 20)], ink, 1.8);
            }
            return;
        }
        p.text(bx(left + 3, 0, 26, CAPTION), &num, 12, true, ink, true);
        let x = left + 32;
        // One focus target covers an inactive pane. No hidden close, add or
        // reorder hit boxes should be reachable until its activation.
        if !active || width < 176 {
            let n = self.stacks.count(face);
            let hint = if over {
                "Move here".into()
            } else if n > 1 {
                format!("{n} tabs")
            } else if hot && width > 345 {
                "Click to focus".into()
            } else {
                String::new()
            };
            let hint_w = if width >= 245 && !hint.is_empty() {
                108
            } else {
                0
            };
            if width >= 88 {
                p.tab_label(
                    bx(x, 0, (right - x - hint_w - 6).max(1), CAPTION),
                    self.tabs[i].display_title(),
                    self.prefs.tab_font,
                    13,
                    false,
                    if over {
                        self.colors.on_selection
                    } else {
                        self.fg()
                    },
                );
            }
            if hint_w > 0 {
                p.text(
                    bx(right - hint_w, 0, hint_w - 5, CAPTION),
                    &hint,
                    12,
                    true,
                    ink,
                    true,
                );
            }
            if selected || over {
                p.fill(bx(left, CAPTION - 2, width, 2), accent);
            }
            return;
        }

        let members = self.pane_tabs(face);
        let many = members.len() > 1;
        // Preserve a dedicated swipe area and the single-tab close position.
        let mut end = right;
        if !many {
            self.strip_button(p, right - 32, Action::Close(face));
            end -= 34;
        }
        if width > 236 {
            grip(p, end - 16, self.colors.muted);
            end -= 31;
        }
        self.strip_button(p, end - 28, Action::Stack(S::Add(face)));
        end -= 30;
        if many && width >= 290 {
            self.strip_button(p, end - 28, Action::Stack(S::Detach(face)));
            end -= 30;
        }
        if self.tabs[i].video_buttons() {
            // Leave enough space for the title, close target and overflow
            // arrows. Very narrow panes retain play and mute first.
            let room = end - x - if many { 144 } else { 84 };
            let buttons: &[V] = if room >= 126 {
                &[V::PlayPause, V::Quieter, V::Mute, V::Louder]
            } else if room >= 67 {
                &[V::PlayPause, V::Mute]
            } else {
                &[]
            };
            if !buttons.is_empty() {
                let ticket = self.tabs[i].ticket;
                let w = buttons.len() as i32 * 28;
                end -= w + 7;
                let tray = if self.colors.high() {
                    self.colors.card
                } else {
                    crate::paint::mix(bg, accent, 18)
                };
                p.rounded(bx(end - 2, 2, w + 4, CAPTION - 4), 7, tray);
                p.fill(bx(end + w + 5, 8, 1, 15), self.colors.muted);
                for (n, &cmd) in buttons.iter().enumerate() {
                    self.strip_button(p, end + n as i32 * 28, Action::VideoButton(ticket, cmd));
                }
                end -= 6;
            }
        }
        let mut start = x;
        let overflow = (end - x) / 115 < members.len() as i32 && many;
        if overflow {
            self.strip_button(p, x, Action::Stack(S::Step(face, false)));
            self.strip_button(p, end - 28, Action::Stack(S::Step(face, true)));
            start += 28;
            end -= 28;
        }
        let room = (end - start).max(1);
        let n = members.len().min((room / 115).max(1) as usize);
        let at = members.iter().position(|&id| id == face).unwrap_or(0);
        let first = at.saturating_sub(n / 2).min(members.len() - n);
        // The middle of a single title bar remains a horizontal pan handle.
        let step = (room / n as i32).min(if many {
            244
        } else {
            (width / 2 - 42).clamp(124, 320)
        });
        let insertion = match dragging {
            Some((_, Some(DropTarget::Pane { face: f, before }))) if f == face => Some(before),
            _ => None,
        };
        let mut edge = None;
        for (slot, &id) in members.iter().skip(first).take(n).enumerate() {
            let Some(tab) = self.canvas_tab_index(id) else {
                continue;
            };
            let tx = start + step * slot as i32;
            let pointed = self.target(bx(tx, top, step, CAPTION), Action::Stack(S::Tab(face, id)));
            let original = dragging.is_some_and(|(d, _)| d == id);
            let on = id == face;
            let fill = if original {
                self.bg()
            } else if on {
                self.colors.selected
            } else if pointed {
                self.colors.hover
            } else {
                bg
            };
            if fill != bg {
                p.rounded(bx(tx + 1, 2, (step - 3).max(1), CAPTION - 4), 7, fill);
            }
            let color = if original {
                self.colors.muted
            } else if on {
                self.colors.on_selection
            } else {
                self.fg()
            };
            let close = many && on && step >= 85;
            let mut label = tx + 9;
            if step >= 120 {
                self.tab_symbol(p, &self.tabs[tab], (tx + 17, 15), fill, color);
                label = tx + 33;
            }
            let text_width = tx + step - label - if close { 32 } else { 9 };
            if text_width >= 18 {
                p.tab_label(
                    bx(label, 0, text_width, CAPTION),
                    self.video_label(tab),
                    self.prefs.tab_font,
                    13,
                    on,
                    color,
                );
            }
            if close {
                self.strip_button(p, tx + step - 31, Action::Close(id));
            }
            if on {
                p.fill(bx(tx + 4, CAPTION - 2, (step - 9).max(1), 2), accent);
            }
            if insertion == Some(Some(id)) {
                edge = Some(tx);
            }
        }
        if insertion == Some(None) {
            edge = Some(start + n as i32 * step - 2);
        }
        if let Some(edge) = edge {
            p.rounded(bx(edge, 3, 3, CAPTION - 6), 1, accent);
        }
        if let Some((_, target)) = dragging {
            let label = match target {
                Some(DropTarget::New) => "Release for a new pane".to_owned(),
                Some(DropTarget::Pane { face: to, .. }) if to != face => {
                    format!("Move to pane {}", self.canvas.index(to).unwrap_or(0) + 1)
                }
                Some(DropTarget::Pane { .. }) => "Reorder tabs".to_owned(),
                _ => "Esc to cancel".to_owned(),
            };
            let cursor = start + step * n as i32 + 6;
            if end - cursor > 132 {
                p.text(
                    bx(cursor, 0, end - cursor, CAPTION),
                    &label,
                    12,
                    true,
                    accent,
                    true,
                );
            }
        }
    }
}
