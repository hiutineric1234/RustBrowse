//! Fold-style canvas. Before the user pans, the visible edges of the two
//! adjacent pages already show where the next gesture will lead.
use super::*;
use crate::state::canvas::{DropTarget, DOCK};
use sable_core::split::{Command as C, Pane, Plan, CAPTION};
mod strip;

pub(super) fn infinity(p: &Canvas, x: i32, y: i32, ink: u32) {
    let points: Vec<_> = (0..=48)
        .map(|i| {
            let t = (i as f32) * std::f32::consts::TAU / 48.;
            (
                x + (12. * t.sin()).round() as i32,
                y + (6. * (2. * t).sin()).round() as i32,
            )
        })
        .collect();
    p.line(&points, ink, 2.);
}

impl App {
    pub(super) fn canvas_start_footer(&mut self, p: &mut Canvas) {
        let y = self.h - DOCK;
        let fg = self.fg();
        let accent = self.space_ink();
        p.fill(
            bx(0, y, self.w + 2, DOCK + 2),
            self.colors.surface_or(0x101d29),
        );
        p.fill(bx(0, y, self.w, 1), self.colors.card);
        infinity(p, 29, y + DOCK / 2, accent);
        p.text(bx(52, y, 82, DOCK), "Canvas", 15, true, fg, false);
        let new = bx(self.w - 202, y + 8, 145, 40);
        let hot = self.target(new, Action::New);
        p.rounded(
            new,
            11,
            if hot {
                self.colors.hover
            } else {
                self.colors.selected
            },
        );
        p.icon("new", new.x + 22, new.cy(), accent);
        p.text(
            bx(new.x + 41, new.y, 103, 40),
            "New tab",
            14,
            true,
            self.colors.on_selection,
            false,
        );
        self.icon_button(
            p,
            bx(self.w - 48, y + 8, 40, 40),
            "close",
            Action::Split(C::Canvas(false)),
            false,
        );
        let saver = bx(new.x - 184, y + 8, 171, 40);
        let hot = self.target(saver, Action::ToggleSaver);
        p.text(
            saver,
            if self.prefs.saver {
                "Memory saver   •   On"
            } else {
                "Memory saver   •   Off"
            },
            13,
            false,
            if hot { accent } else { self.colors.muted },
            true,
        );
        if saver.x >= 390 {
            p.text(
                bx(133, y, saver.x - 143, DOCK),
                if self.renderer.chromium_pids.is_empty() {
                    "Engines idle"
                } else {
                    "Ready for a new tab"
                },
                13,
                false,
                self.colors.muted,
                false,
            );
        }
    }

    pub(super) fn paint_canvas(&mut self, dc: HDC, layout: Plan) {
        let top = self.header();
        let low = self.h - DOCK;
        let mut band = Canvas::region(dc, bx(0, top, self.w, CAPTION), self.scale)
            .with_appearance(self.prefs.large_text, self.colors);
        let accent = self.space_ink();
        band.fill(bx(0, 0, self.w + 1, CAPTION + 1), self.bg());
        let mut end = 0;
        for &(pane, r) in &layout.panes {
            let Pane::Tab(id) = pane else { continue };
            let Some(index) = self.canvas.index(id) else {
                continue;
            };
            let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
                continue;
            };
            let left = r.x.max(0);
            let right = (r.x + r.w).min(self.w);
            let width = right - left;
            if left > end {
                self.canvas_gap(dc, end, left, top + CAPTION, low);
            }
            end = right;
            if width < 1 {
                continue;
            }
            let selected = i == self.sel;
            self.pane_strip(&mut band, r, index, i);
            let preview = r.x < 0 || r.x + r.w > self.w;
            if !self.tabs[i].live() && low > top + CAPTION {
                let body = bx(left, top + CAPTION, width, low - top - CAPTION);
                let mut p = Canvas::region(dc, body, self.scale)
                    .with_appearance(self.prefs.large_text, self.colors);
                p.fill(bx(0, 0, width + 1, body.h + 1), self.bg());
                if selected
                    && !preview
                    && self.home()
                    && self.tabs[i].error.is_none()
                    && width >= 290
                    && body.h >= 268
                    && !self.canvas.panning()
                {
                    self.canvas_new_tab(&mut p, body);
                    continue;
                }
                if width >= 110 {
                    p.logo(width / 2, body.h / 2 - 24, 16, self.bg(), accent);
                    let label = if self.tabs[i].error.is_some() {
                        "Open tab to retry"
                    } else if self.tabs[i].url.is_empty() && !selected {
                        "Select this tab"
                    } else if self.tabs[i].url.is_empty() {
                        "Type an address above"
                    } else {
                        "Select to open"
                    };
                    p.text(
                        bx(6, body.h / 2 + 4, width - 12, 35),
                        label,
                        14,
                        false,
                        self.colors.muted,
                        true,
                    );
                }
                self.target(
                    body,
                    if self.tabs[i].error.is_some() && selected {
                        Action::Reload
                    } else {
                        Action::Split(C::Focus(id))
                    },
                );
            }
        }
        if end < self.w {
            self.canvas_gap(dc, end, self.w, top + CAPTION, low);
        }
        self.canvas_dock(dc, low);
    }

    // Only the selected pane can navigate. A tap on a neighbouring blank
    // pane selects it first, so shortcuts never replace another tab.
    fn canvas_new_tab(&mut self, p: &mut Canvas, body: Area) {
        let w = (body.w - 34).min(546);
        let left = (body.w - w) / 2;
        let center = body.w / 2;
        let count = if self.private {
            0
        } else {
            self.prefs.sites.len().min(4)
        };
        let cols = if w >= 504 { 4 } else { 2 };
        let rows = count.div_ceil(cols);
        let y = (body.h - 122 - 52 * rows as i32) / 2;
        p.logo(center, y + 17, 19, self.bg(), self.space_ink());
        p.text(
            bx(left, y + 43, w, 35),
            if self.private { "Incognito" } else { "New tab" },
            22,
            true,
            self.fg(),
            true,
        );
        let focus = bx(left, y + 84, w, 39);
        let hot = self.target(
            bx(body.x + left, body.y + focus.y, w, focus.h),
            Action::Focus,
        );
        if hot {
            p.rounded(focus, 10, self.colors.hover);
        }
        p.text(
            focus,
            "Search in the address bar",
            14,
            false,
            if hot { self.fg() } else { self.colors.accent },
            true,
        );
        for i in 0..count {
            let n = (count - i / cols * cols).min(cols);
            let step = (w + 8) / cols as i32;
            let x = center - (step * n as i32 - 8) / 2 + (i % cols) as i32 * step;
            let tile = bx(x, y + 134 + (i / cols) as i32 * 52, step - 8, 44);
            self.site_tile(p, i, tile, (body.x, body.y));
        }
    }

    fn canvas_gap(&self, dc: HDC, left: i32, right: i32, y: i32, low: i32) {
        let gap = right - left;
        let h = (low - y).max(1);
        let p = Canvas::region(dc, bx(left, y, gap, h), self.scale);
        p.fill(bx(0, 0, gap + 1, h + 1), self.bg());
        if gap >= 7 && h > 90 {
            let hot = self.canvas.highlighted_grip(left + gap / 2);
            let dragging = hot && self.canvas.resizing();
            let ink = if hot {
                self.space_ink()
            } else {
                self.colors.muted
            };
            let half = if dragging {
                32
            } else if hot {
                26
            } else {
                19
            };
            let thick = if hot { 4 } else { 2 };
            if hot {
                p.rounded(
                    bx(1, 3, gap - 2, h - 6),
                    (gap - 2) / 2,
                    self.colors.selected,
                );
            }
            p.rounded(
                bx((gap - thick) / 2, h / 2 - half, thick, half * 2),
                thick / 2,
                ink,
            );
        }
    }

    fn canvas_dock(&mut self, dc: HDC, y: i32) {
        let w = self.w;
        let mut p = Canvas::region(dc, bx(0, y, w, DOCK + 1), self.scale)
            .with_appearance(self.prefs.large_text, self.colors);
        let ink = self.fg();
        let accent = self.space_ink();
        let bg = self.colors.surface_or(0x101d29);
        p.fill(bx(0, 0, w + 1, DOCK + 1), bg);
        p.fill(bx(0, 0, w, 1), self.colors.card);
        let count = self.canvas.ids.len();
        let selected = self.canvas.index(self.current().id).unwrap_or(0);
        let dragging = self.canvas.tab_drop();
        let dock_drag = self.canvas.dock_drop();
        let dual = self.canvas.strip.slots == 2;
        let loc = |x: i32, width: i32| bx(x, y + 8, width, 40);
        let btn = |x: i32, width: i32| bx(x, 8, width, 40);
        let mut left = 8;
        if w >= 500 {
            infinity(&p, 28, 28, accent);
            left = 47;
            if w >= 760 {
                p.text(btn(left, 62), "Canvas", 14, true, ink, false);
                left += 59;
            }
            p.text(
                btn(left, 69),
                &format!("{} / {}", selected + 1, count),
                13,
                true,
                self.colors.muted,
                true,
            );
            left += 72;
        }
        if let Some((_, drop)) = dragging {
            if w >= 500 {
                let caption = match drop {
                    Some(DropTarget::New) => "New pane".to_owned(),
                    Some(DropTarget::Pane { face, .. }) if face == self.current().id => {
                        "Reorder tabs".to_owned()
                    }
                    Some(DropTarget::Pane { face, .. }) => {
                        format!("Move to pane {}", self.canvas.index(face).unwrap_or(0) + 1)
                    }
                    None => "Drag to a pane".to_owned(),
                };
                p.fill(bx(46, 5, left - 46, 46), bg);
                p.text(btn(49, left - 52), &caption, 13, true, accent, false);
            }
        }
        if let Some((_, source, edge, _)) = dock_drag {
            if w >= 500 {
                let label = edge.map_or_else(
                    || "Cancel".to_owned(),
                    |b| format!("{}  →  {}", source + 1, b + usize::from(b <= source)),
                );
                p.fill(bx(46, 5, left - 46, 46), bg);
                p.text(btn(46, left - 46), &label, 14, true, accent, true);
            }
        }
        let mut right = w - 46;
        for (icon, cmd) in [
            ("close", Action::Split(C::Canvas(false))),
            ("new", Action::New),
        ] {
            let hot = self.target(loc(right, 39), cmd)
                || icon == "new" && matches!(dragging, Some((_, Some(DropTarget::New))));
            if hot {
                p.rounded(btn(right, 39), 10, self.colors.hover);
            }
            p.icon(icon, right + 20, 28, if hot { accent } else { ink });
            right -= 42;
        }
        right += 36;
        if count > 1 && w >= 740 {
            right -= 87;
            p.rounded(bx(right, 8, 84, 40), 11, self.bg());
            for (k, paired) in [(0, false), (1, true)] {
                let x = right + 3 + 39 * k;
                let hot = self.target(loc(x, 39), Action::Split(C::Spread(paired)));
                let on = paired == dual;
                let c = if on {
                    self.colors.on_selection
                } else {
                    self.colors.muted
                };
                if on || hot {
                    p.rounded(
                        bx(x, 11, 39, 34),
                        8,
                        if on {
                            self.colors.selected
                        } else {
                            self.colors.hover
                        },
                    );
                }
                if paired {
                    for pos in [x + 9, x + 20] {
                        p.rounded(bx(pos, 20, 9, 16), 2, c);
                    }
                } else {
                    p.rounded(bx(x + 11, 20, 17, 16), 3, c);
                }
            }
            right -= 8;
        }
        if count == 0 || right - left < 90 {
            return;
        }
        let available = right - left;
        if let Some(label) = self.canvas.resizing_label() {
            let width = available.min(236);
            let center = left + (available - width) / 2;
            let two = width >= 226;
            let size = if two { 105 } else { width };
            p.rounded(bx(center, 10, size, 36), 10, self.colors.selected);
            p.text(
                btn(center, size),
                &label,
                14,
                true,
                self.colors.on_selection,
                true,
            );
            if two {
                p.text(
                    btn(center + size + 6, width - size - 6),
                    "Esc to cancel",
                    13,
                    false,
                    self.colors.muted,
                    true,
                );
            }
            return;
        }
        // Give each visible pane a real title. Keep the selected title in
        // view at compact sizes and use the existing arrows to reach more.
        let arrows = count > 1 && available >= 178;
        let room = available - if arrows { 84 } else { 0 };
        let max_slots = (room / 108).clamp(1, 12) as usize;
        let shown = count.min(max_slots);
        let first = self
            .canvas
            .dock_first(selected.saturating_sub(shown / 2))
            .min(count - shown);
        let step = (room / shown as i32).clamp(44, 244);
        let total = step * shown as i32;
        let x = left + (available - total) / 2;
        for (cx, along) in [(x - 42, false), (x + total + 2, true)] {
            if !arrows {
                break;
            }
            let hot = self.target(loc(cx, 40), Action::Split(C::Pan(along)))
                || dock_drag.is_some_and(|(_, _, _, d)| d != 0 && (d > 0) == along);
            if hot {
                p.rounded(btn(cx, 40), 12, self.colors.hover);
            }
            let dx = if along { 1 } else { -1 };
            p.line(
                &[
                    (cx + 19 - 3 * dx, 22),
                    (cx + 19 + 3 * dx, 28),
                    (cx + 19 - 3 * dx, 34),
                ],
                if hot { accent } else { ink },
                2.,
            );
        }
        for k in 0..shown {
            let index = first + k;
            let id = self.canvas.ids[index];
            let xx = x + step * k as i32;
            let drop = matches!(dragging,Some((_,Some(DropTarget::Pane{face,..}))) if face==id);
            let hot = self.target(loc(xx, step), Action::Split(C::Focus(id))) || drop;
            let active = index == selected;
            let full = self.canvas.full(id);
            let fill = if active || drop {
                self.colors.primary
            } else if hot {
                self.colors.hover
            } else if full {
                self.colors.selected
            } else {
                self.colors.card
            };
            let num = if active || drop {
                self.colors.on_accent
            } else if full {
                self.colors.on_selection
            } else {
                ink
            };
            p.rounded(bx(xx + 3, 10, step - 6, 36), 10, fill);
            if dock_drag.is_some_and(|(dragged, ..)| dragged == id) {
                p.rounded(bx(xx + 12, 48, step - 24, 3), 1, accent);
            }
            p.text(
                btn(xx + 5, 27),
                &(index + 1).to_string(),
                12,
                true,
                num,
                true,
            );
            if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
                let size = self.stacks.count(id);
                let badge = if size > 1 && step >= 145 { 32 } else { 0 };
                let fg = if active || drop {
                    self.colors.on_accent
                } else if full && !hot {
                    self.colors.on_selection
                } else {
                    self.fg()
                };
                let mut tx = xx + 34;
                if step >= 192 {
                    if let Some(icon) = t.page.as_ref().and_then(|p| p.icon.image.as_ref()) {
                        icon.draw(&p, bx(tx, 20, 16, 16));
                        tx += 22;
                    }
                }
                let tw = xx + step - tx - 12 - badge;
                if tw > 12 {
                    p.tab_label(
                        btn(tx, tw),
                        t.display_title(),
                        self.prefs.tab_font,
                        13,
                        active,
                        fg,
                    );
                }
                if badge > 0 {
                    let tx = xx + step - 35;
                    p.rounded(bx(tx, 18, 24, 20), 6, crate::paint::mix(fill, fg, 16));
                    p.text(btn(tx, 24), &size.to_string(), 11, true, fg, true);
                }
            }
        }
        if let Some((_, _, Some(edge), _)) = dock_drag {
            if (first..=first + shown).contains(&edge) {
                let pos = x + step * (edge - first) as i32;
                p.rounded(bx(pos - 2, 6, 4, 44), 2, accent);
                p.rounded(bx(pos - 5, 4, 10, 5), 2, accent);
            }
        }
    }
}
