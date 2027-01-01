//! One horizontal strip. The real RichEdit child sits inside the field drawn
//! here. Servo owns its own address bar when its native shell is attached.
use super::*;
use crate::state::bar::Bar;

impl App {
    pub(super) fn header_ui(&mut self, p: &mut Canvas) {
        p.highlight = self.toolbar_highlight();
        let base = self.colors.or(
            if self.prefs.oled { 0x070a0b } else { 0x131f29 },
            self.colors.surface,
        );
        let row = bx(0, 0, self.w, HEADER);
        if !p.artwork(&self.glass, Art::Header, row, base) {
            p.fill(bx(0, 0, self.w + 2, HEADER), base);
        }
        p.toolbar_light(HEADER);
        p.fill(bx(0, HEADER - 1, self.w + 2, 1), self.colors.rule(base));
        let bar = Bar::for_app(self);
        let groups = bar.brand;
        if self.private {
            let ink = self.colors.secondary_or(0xd1c1ff);
            p.icon("private", groups.x + 17, groups.cy(), ink);
            p.control_label(
                bx(groups.x + 34, groups.y, groups.w - 35, groups.h),
                "Incognito",
                13,
                true,
                ink,
            );
        } else {
            let hot = self.target(groups, Action::Show(Panel::Groups(false)));
            let on = self.panel == Panel::Groups(false);
            let surface = if hot {
                self.colors.hover
            } else if on {
                self.colors.selected
            } else {
                base
            };
            if hot || on {
                p.rounded(groups, 8, surface);
            }
            p.logo(groups.x + 16, groups.cy(), 9, surface, self.colors.accent);
            if groups.w > 70 {
                p.control_label(
                    bx(groups.x + 33, groups.y, groups.w - 54, groups.h),
                    "Groups",
                    13,
                    true,
                    if on && !hot {
                        self.colors.on_selection
                    } else {
                        self.fg()
                    },
                );
            }
            p.icon(
                "down",
                groups.x + groups.w - 10,
                groups.cy(),
                self.colors.muted,
            );
        }
        self.icon_button(
            p,
            bar.rail,
            "rail",
            Action::ToggleRail,
            self.prefs.compact_tabs,
        );
        self.icon_button(
            p,
            bar.search,
            "search",
            Action::Show(Panel::FindTabs),
            self.panel == Panel::FindTabs,
        );
        self.tools_header(p, &bar);
        if !self.panel.shows_page() {
            let back = bar.navigation[0];
            self.icon_button(p, back, "back", Action::ExitPanel, false);
            let right = bar.pins.last().map_or(bar.menu.x, |(_, r)| r.x);
            let close = bx(right - 40, back.y, 34, back.h);
            p.control_label(
                bx(back.x + 40, back.y, close.x - back.x - 45, back.h),
                match self.panel {
                    Panel::Sources => "Back to import",
                    Panel::Preview | Panel::Reading if !self.imports.sources.is_empty() => {
                        "Back to profiles"
                    }
                    Panel::Preview | Panel::Reading => "Back to import",
                    Panel::ClearArchive => "Back to imported data",
                    _ => "Back to browser",
                },
                13,
                false,
                self.colors.muted,
            );
            self.icon_button(p, close, "close", Action::ExitPanel, false);
            return;
        }
        if self.in_servo() && !self.splitting() {
            // The embedded Servo shell includes navigation and a location.
            // Keep our controls for the active workspace and pinned tools.
            return;
        }
        for (r, (name, action)) in bar.navigation.into_iter().zip([
            ("back", Action::Back),
            ("forward", Action::Forward),
            ("reload", Action::Reload),
            ("house", Action::Home),
        ]) {
            if self.home() && action != Action::Home {
                p.icon(
                    name,
                    r.mid(),
                    r.cy(),
                    self.colors.or(0x556466, self.colors.quiet),
                );
            } else {
                self.icon_button(p, r, name, action, self.home());
            }
        }
        let rect = bar.address;
        let center = self.home() && !self.top_edit && !self.splitting();
        let active = unsafe { GetFocus() } == self.edit && !center;
        let hover = self.target(rect, Action::PlaceEdit(true));
        if active || hover || self.colors.high() {
            p.field(rect, 10, self.field(), active);
        } else {
            p.rounded(rect, 10, self.field());
        }
        p.icon(
            if center { "search" } else { "globe" },
            rect.x + 18,
            rect.cy(),
            self.colors.muted,
        );
        if center {
            p.control_label(
                bx(rect.x + 36, rect.y, rect.w - 47, rect.h),
                if self.private {
                    "Search privately or enter a web address"
                } else {
                    "Search or enter a web address"
                },
                13,
                false,
                self.colors.muted,
            );
        } else if self.current().loading {
            p.fill(
                bx(rect.x + 10, rect.y + rect.h - 2, (rect.w - 20) / 3, 1),
                self.colors.accent,
            );
        }
        if let Some(r) = bar.bookmark {
            if self.home() {
                self.icon_button(p, r, "send", Action::Show(Panel::Library(true)), false);
            } else {
                let saved = self
                    .library
                    .lock()
                    .unwrap()
                    .data
                    .contains("bookmark", &self.current().url);
                self.icon_button(
                    p,
                    r,
                    if saved { "saved" } else { "save" },
                    Action::Bookmark,
                    saved,
                );
            }
        }
        if let Some(r) = bar.full.filter(|_| !self.home()) {
            self.icon_button(p, r, "full", Action::Full, false);
        }
        if let Some(r) = bar.library {
            self.icon_button(p, r, "library", Action::Show(Panel::Library(false)), false);
        }
    }
}
