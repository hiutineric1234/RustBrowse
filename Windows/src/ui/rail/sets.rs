//! Split sets use a miniature pane layout and numbered members. The arrow
//! and colored vertical line are reserved for ordinary collapsible groups.
use super::*;
use sable_core::split::Command as C;

/// Only group the visible part of a split. The fixed and hover sidebars
/// both pass the same clipped row sequence, including partial sets.
pub(super) fn backdrops(p: &Canvas, rows: &[Row], top: i32, width: i32, base: u32) {
    let mut start = 0;
    while start < rows.len() && rows[start].split.is_some() {
        let n = 1 + rows[start + 1..]
            .iter()
            .take_while(|entry| {
                matches!(
                    entry.split,
                    Some(SplitRow::Member { .. } | SplitRow::Play { .. })
                )
            })
            .count();
        let area = bx(
            7,
            top + STEP * start as i32,
            width - 14,
            STEP * n as i32 - 3,
        );
        p.split_backing(area, base);
        start += n;
    }
}

impl App {
    pub(super) fn split_section(
        &mut self,
        p: &mut Canvas,
        r: Area,
        index: usize,
        part: SplitRow,
    ) -> bool {
        let id = self.tabs[index].id;
        let narrow = r.w < 84;
        let accent = self.colors.accent;
        match part {
            SplitRow::Heading {
                count,
                mixed,
                follows,
                active,
            } => {
                let save = active && !narrow;
                let open = bx(r.x, r.y, r.w - if save { 38 } else { 0 }, r.h);
                let hot = self.target(open, Action::Split(C::OpenSet(id)));
                if hot || (narrow && active) {
                    p.rounded(
                        r,
                        10,
                        if hot {
                            self.colors.hover
                        } else {
                            self.colors.selected
                        },
                    );
                }
                let fg = if active && !self.colors.high() {
                    accent
                } else {
                    self.fg()
                };
                if narrow {
                    panes::split_glyph(p, r.mid(), r.cy() - 7, follows, accent);
                    p.text(
                        bx(r.x, r.y + 20, r.w, 17),
                        &count.to_string(),
                        12,
                        true,
                        fg,
                        true,
                    );
                } else {
                    panes::split_glyph(p, r.x + 23, r.cy(), follows, accent);
                    let label = if mixed { "Play split" } else { "Split view" };
                    let title = self
                        .split_sets()
                        .find(|set| set.contains(sable_core::split::Pane::Tab(id)))
                        .and_then(|set| set.title());
                    let detail = if title.is_some() {
                        if mixed {
                            format!("Play · {count}")
                        } else {
                            format!("Split · {count}")
                        }
                    } else {
                        count.to_string()
                    };
                    let width = p.measure(&detail, 12, true) + 15;
                    let end = open.x + open.w - width - 2;
                    p.tab_label(
                        bx(r.x + 43, r.y, end - r.x - 47, r.h),
                        title.unwrap_or(label),
                        self.prefs.tab_font,
                        13,
                        true,
                        fg,
                    );
                    p.control_label(
                        bx(end + 5, r.y, width - 4, r.h),
                        &detail,
                        12,
                        false,
                        self.colors.muted,
                    );
                    if save {
                        self.icon_button(
                            p,
                            bx(r.x + r.w - 37, r.cy() - 16, 34, 32),
                            "save",
                            Action::Show(Panel::SaveSplit),
                            false,
                        );
                    }
                }
            }
            SplitRow::Play { main } => {
                let active = self
                    .split_tree()
                    .is_some_and(|t| t.contains(sable_core::split::Pane::Play));
                let close = self.game.peer.filter(|_| active && !narrow);
                let target = bx(r.x, r.y, r.w - if close.is_some() { 38 } else { 0 }, r.h);
                let hot = self.target(target, Action::Split(C::FocusPlay(id)));
                let ink = self.colors.secondary_or(0xcbbdff);
                let selected = main && active;
                let bg = if selected {
                    self.colors.tab_selected(false)
                } else if hot {
                    self.colors.hover
                } else {
                    self.colors.card
                };
                if selected {
                    self.paint_selection(p, sable_core::split::Pane::Play, r, bg, ink);
                } else if hot {
                    p.rounded(r, 10, bg);
                }
                p.icon("game", if narrow { r.mid() } else { r.x + 27 }, r.cy(), ink);
                if !narrow {
                    p.tab_label(
                        bx(r.x + 46, r.y, target.w - 50, r.h),
                        if main { "Play  ·  Main" } else { "Play" },
                        self.prefs.tab_font,
                        13,
                        selected,
                        if selected {
                            self.colors.on_selected(self.fg())
                        } else {
                            self.fg()
                        },
                    );
                }
                if let Some(peer) = close {
                    self.icon_button(
                        p,
                        bx(r.x + r.w - 37, r.cy() - 16, 34, 32),
                        "close",
                        Action::AskClosePlay(peer.pid),
                        false,
                    );
                }
            }
            SplitRow::Member { .. } => return false,
        }
        true
    }
}
