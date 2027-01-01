//! Ordinary group and tab rows. Split headings and Play live in sets.
use super::*;
impl App {
    pub(super) fn tab_row(
        &mut self,
        p: &mut Canvas,
        a: Area,
        row: Row,
        ink: u32,
        base: u32,
        active: bool,
    ) {
        let index = row.index;
        let id = self.tabs[index].id;
        let narrow = a.w < 84;
        let options = Action::Organize(O::Tab(id));
        let hot = self.target(a, Action::Select(id))
            || self.hover == Some(Action::Close(id))
            || self.hover.as_ref() == Some(&options);
        let bg = if active {
            self.colors.tab_selected(self.private)
        } else if hot {
            self.field()
        } else {
            base
        };
        let accent = if self.private {
            self.colors.secondary
        } else {
            self.colors.accent
        };
        if active {
            self.paint_selection(p, sable_core::split::Pane::Tab(id), a, bg, accent);
        } else if hot {
            p.rounded(a, 10, bg);
        }
        if narrow && row.split.is_some() {
            p.rounded(bx(a.x + 1, a.y + 14, 3, a.h - 28), 1, self.colors.accent);
        }
        let t = &self.tabs[index];
        let mut cx = if narrow { a.mid() } else { a.x + 19 };
        let fg = if active {
            self.colors.on_selected(self.fg())
        } else if hot {
            self.fg()
        } else {
            self.colors.tab_detail(base)
        };
        if !narrow {
            if let Some(SplitRow::Member { main, number }) = row.split {
                p.text(
                    bx(a.x + 4, a.y, 18, a.h),
                    &number.to_string(),
                    11,
                    main,
                    if active {
                        self.colors.tab_detail(bg)
                    } else {
                        self.colors.muted
                    },
                    true,
                );
                cx += 16;
            }
        }
        self.tab_symbol(p, t, (cx, a.cy()), bg, ink);
        if narrow {
            return;
        }
        let right = a.x + a.w - 2;
        let close = bx(right - 28, a.cy() - 15, 28, 30);
        let menu = bx(close.x - 28, close.y, 28, close.h);
        let open = self.panel.tab_menu() && self.organizing_tab == Some(id);
        // A stable single baseline keeps neighbouring titles still. Hover
        // reveals actions over the end of this row only. Native hints and
        // the tab menu retain the complete title, status and domain.
        let menu_visible = !self.private && (hot || open);
        let end = if menu_visible {
            menu.x
        } else if active || hot {
            close.x
        } else {
            right - 5
        };
        let start = cx + 18;
        p.tab_label(
            bx(start, a.y, end - start - 1, a.h),
            t.display_title(),
            self.prefs.tab_font,
            13,
            active,
            fg,
        );
        if menu_visible {
            let hover = self.target(menu, options);
            if hover || open {
                p.rounded(menu.inner(1), 6, self.colors.hover);
            }
            p.icon(
                "more",
                menu.mid(),
                menu.cy(),
                if hover || open {
                    self.fg()
                } else if active {
                    self.colors.tab_detail(bg)
                } else {
                    self.colors.muted
                },
            );
        }
        // A first tap on an unselected title must never hit an invisible X.
        if active || hot || open {
            let over = self.target(close, Action::Close(id));
            if over {
                p.rounded(close.inner(1), 6, self.colors.hover);
            }
            p.icon(
                "close",
                close.mid(),
                close.cy(),
                if over {
                    self.fg()
                } else if active {
                    self.colors.tab_detail(bg)
                } else {
                    self.colors.muted
                },
            );
        }
    }
    pub(super) fn group_header(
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
        let selected =
            header.collapsed && self.current().group == group && self.split_tree().is_none();
        let bg = if self.colors.high() {
            self.colors.surface
        } else {
            crate::paint::mix(
                self.field(),
                ink,
                if dest {
                    90
                } else if hot || selected {
                    55
                } else {
                    27
                },
            )
        };
        let ink = self.colors.group_ink(ink, bg);
        if dest {
            p.glass(a, 9, ink);
        }
        let cell = if dest { a.inner(2) } else { a };
        if selected {
            self.paint_selection(
                p,
                sable_core::split::Pane::Tab(self.current().id),
                cell,
                bg,
                ink,
            );
        } else if dest || hot {
            p.glass(cell, 9, bg);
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
        let line = a.cy();
        p.icon(arrow, a.x + 14, line, ink);
        let caption = if selected {
            format!("{}  ·  {}", group, self.current().display_title())
        } else {
            group.clone()
        };
        p.tab_label(
            bx(a.x + 27, a.y, a.w - 121, a.h),
            &caption,
            self.prefs.tab_font,
            12,
            true,
            if selected {
                self.colors.on_selected(self.fg())
            } else if hot || dest {
                self.fg()
            } else {
                self.colors.muted
            },
        );
        let count_box = bx(right - 93, line - 10, 28, 21);
        p.text(
            count_box,
            &header.count.to_string(),
            12,
            false,
            self.colors.muted,
            true,
        );
        self.icon_button(
            p,
            bx(right - 62, line - 12, 29, 24),
            "new",
            Action::Organize(O::NewTabIn(group.clone())),
            false,
        );
        self.icon_button(
            p,
            bx(right - 32, line - 12, 29, 24),
            "more",
            Action::Organize(O::EditGroup(group)),
            false,
        );
    }
}
