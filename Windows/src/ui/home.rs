//! Start page, search selection and editing of home shortcuts.
use super::*;
use crate::model::{HomeSite, Search};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;

impl App {
    pub(super) fn home_ui(&mut self, p: &mut Canvas) {
        let x = (self.w + self.rail_width()) / 2;
        let y = self.home_y();
        if self.player.is_none() && !self.private {
            let w = (self.w - self.rail_width()).clamp(580, 1080);
            let top = (y - 215).max(self.header());
            let area = bx(x - w / 2, top, w, y + 300 - top);
            if !p.artwork(&self.glass, Art::Home, area, self.bg()) {
                p.backdrop(area, x, y);
            }
        }
        let fg = self.fg();
        if self.h > 574 {
            p.orbit(x, y - 101, self.bg());
        } else {
            p.logo(x, y - 68, 26, self.bg(), self.colors.accent);
        }
        p.text(
            bx(x - 200, y - 37, 400, 65),
            if self.private {
                "Incognito"
            } else if self.player.is_some() {
                "Sable Play"
            } else if self.canvas_start() {
                "Sable Canvas"
            } else {
                "Sable"
            },
            46,
            true,
            fg,
            true,
        );
        let a = self.search_rect();
        let focus = unsafe { GetFocus() } == self.edit && !self.top_edit;
        let hot = self.target(a, Action::PlaceEdit(false));
        p.field(a, 18, self.field(), focus || hot);
        p.icon("search", a.x + 25, a.cy(), self.colors.accent);
        if self.top_edit || self.panel.floating() {
            p.text(
                bx(a.x + 51, a.y, a.w - 105, a.h),
                "Search the web or type an address",
                17,
                false,
                self.colors.muted,
                false,
            );
        }
        let go = bx(a.x + a.w - 47, a.y + 9, 38, 38);
        let hot = self.target(go, Action::Submit);
        p.glass(
            go,
            12,
            if hot {
                self.colors.primary
            } else {
                self.colors.or(0x223e32, self.colors.selected)
            },
        );
        p.icon(
            "enter",
            go.mid(),
            go.cy(),
            if hot {
                self.colors.on_accent
            } else {
                self.colors.on_selection
            },
        );
        if self.player.is_some() {
            p.text(
                bx(x - 330, y + 111, 660, 40),
                if self.isolated {
                    "A separate Chromium profile for one game. Your regular tabs stay in Sable."
                } else {
                    "Play uses this tab and your Sable sign-in. Choose Browser to return."
                },
                15,
                false,
                self.colors.muted,
                true,
            );
            self.btn(
                p,
                bx(x - 103, y + 169, 206, 43),
                "Performance profiles",
                Action::Show(Panel::Profiles),
                2,
            );
            return;
        }
        if self.private {
            p.text(
                bx(x - 320, y + 113, 640, 33),
                "Your private tabs share a temporary Chromium session.",
                16,
                true,
                self.colors.secondary_or(0xe2d7ff),
                true,
            );
            p.text(
                bx(x - 320, y + 147, 640, 27),
                "End this window to discard its tabs and site data. Downloads stay on your device.",
                14,
                false,
                self.colors.muted_or(0xb5c2c2),
                true,
            );
            p.text(
                bx(x - 320, y + 176, 640, 27),
                "Websites and your network can still see your activity.",
                14,
                false,
                self.colors.muted_or(0xb5c2c2),
                true,
            );
            return;
        }
        let footer_y = self.home_sites(p, a, y);
        let buttons = [
            ("library", "Bookmarks", Action::Show(Panel::Library(false))),
            ("send", "Shared tabs", Action::Show(Panel::Library(true))),
            ("import", "Import data", Action::Import),
        ];
        for (n, (icon, title, action)) in buttons.into_iter().enumerate() {
            let r = bx(x - 210 + n as i32 * 144, footer_y, 132, 36);
            let hover = self.target(r, action);
            if hover {
                p.glass(r, 10, self.field());
            }
            let ink = if hover {
                fg
            } else if icon == "import" {
                self.colors.accent
            } else {
                self.colors.muted
            };
            p.icon(icon, r.x + 17, r.cy(), ink);
            p.text(bx(r.x + 34, r.y, 95, r.h), title, 14, false, ink, false);
        }
        if self.canvas_start() {
            self.canvas_start_footer(p);
        } else if footer_y + 84 < self.h {
            let live = self.tabs.iter().filter(|t| t.live()).count();
            let line = if live == 0 && self.renderer.chromium_pids.is_empty() {
                "Engines idle".to_owned()
            } else {
                format!("{live} live tab{}", if live == 1 { "" } else { "s" })
            };
            p.circle(
                (self.rail_width() + 26) as f32,
                (self.h - 25) as f32,
                3.,
                if live == 0 {
                    self.colors.or(0x638872, self.colors.quiet)
                } else {
                    PEACH
                },
            );
            p.text(
                bx(self.rail_width() + 39, self.h - 44, 180, 38),
                &line,
                12,
                false,
                self.colors.quiet,
                false,
            );
            let key = bx(self.w - 176, self.h - 44, 161, 34);
            let hover = self.target(key, Action::ToggleSaver);
            p.text(
                key,
                if self.prefs.saver {
                    "Memory saver   •   On"
                } else {
                    "Memory saver   •   Off"
                },
                13,
                false,
                if hover {
                    self.colors.accent
                } else {
                    self.colors.muted
                },
                true,
            );
        }
    }

    pub(super) fn search_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Search engine");
        p.text(
            bx(x, y + 53, w, 30),
            if self.private {
                "This choice lasts until you close this Incognito window."
            } else {
                "Use this provider for searches from the address bar and home page."
            },
            14,
            false,
            self.colors.muted,
            false,
        );
        for (i, search) in Search::ALL.iter().copied().enumerate() {
            let r = bx(x, y + 101 + 61 * i as i32, w, 51);
            let on = self.prefs.search == search;
            let hot = self.target(r, Action::SetSearch(search));
            p.glass(
                r,
                12,
                if on {
                    self.colors.selected
                } else if hot {
                    self.colors.hover
                } else {
                    self.colors.card
                },
            );
            p.arc(
                (x + 25, r.cy()),
                8,
                0.,
                360.,
                if on {
                    self.colors.accent
                } else {
                    self.colors.muted
                },
                1.4,
            );
            if on {
                p.circle((x + 25) as f32, r.cy() as f32, 4., self.colors.accent);
            }
            p.text(
                bx(x + 47, r.y, 185, r.h),
                search.label(),
                16,
                true,
                if on { self.colors.accent } else { self.fg() },
                false,
            );
            p.text(
                bx(x + 230, r.y, w - 342, r.h),
                &host(search.base()),
                14,
                false,
                self.colors.muted,
                false,
            );
            if on {
                p.text(
                    bx(x + w - 110, r.y, 96, r.h),
                    "Default",
                    13,
                    true,
                    self.colors.accent,
                    true,
                );
            }
        }
    }

    fn site_icon(&self, p: &mut Canvas, site: &HomeSite, px: i32, py: i32) {
        let name = host(&site.url);
        let (bg, fg, label) = match name.as_str() {
            "www.youtube.com" | "youtube.com" => (0x311b1f, 0xf29a91, ""),
            "en.wikipedia.org" => (0x1c2125, 0xd2d5dd, "W"),
            "github.com" => (0x241c2c, 0xd6b3ed, "GH"),
            "chatgpt.com" => (0x13251f, self.colors.accent, ""),
            _ => (0x172739, 0xb1cdf8, ""),
        };
        let tile = bx(px - 15, py - 15, 30, 30);
        p.glass(tile, 10, bg);
        if name == "www.youtube.com" || name == "youtube.com" {
            p.rounded(bx(px - 9, py - 6, 18, 12), 4, fg);
            for j in -3i32..=3 {
                p.fill(bx(px - 2, py + j, 7 - j.abs() * 2, 1), bg);
            }
        } else if name == "chatgpt.com" {
            for i in 0..6 {
                let t = i as f32 * std::f32::consts::PI / 3.;
                p.arc(
                    (
                        px + (5. * t.cos()).round() as i32,
                        py + (5. * t.sin()).round() as i32,
                    ),
                    4,
                    0.,
                    360.,
                    fg,
                    1.,
                );
            }
        } else {
            let initial = name
                .trim_start_matches("www.")
                .chars()
                .next()
                .unwrap_or('•')
                .to_uppercase()
                .to_string();
            p.text(
                tile,
                if label.is_empty() { &initial } else { label },
                if label == "GH" { 12 } else { 16 },
                true,
                fg,
                true,
            );
        }
    }
    pub(super) fn home_sites(&mut self, p: &mut Canvas, a: Area, y: i32) -> i32 {
        let (cols, cap) = self.home_capacity();
        let pages = self.prefs.sites.len().div_ceil(cap).max(1);
        self.site_page = self.site_page.min(pages - 1);
        let start = self.site_page * cap;
        let count = cap.min(self.prefs.sites.len().saturating_sub(start));
        let cell = (a.w + 8) / cols as i32;
        let row_y = y + 104;
        let provider = bx(a.x, row_y, 188, 29);
        let hot = self.target(provider, Action::Show(Panel::Search));
        p.text(
            bx(provider.x + 3, row_y, 181, 29),
            &format!("Search with {}  ▾", self.prefs.search.label()),
            13,
            false,
            if hot {
                self.colors.accent
            } else {
                self.colors.muted
            },
            false,
        );
        let manage = bx(a.x + a.w - 96, row_y, 96, 29);
        let hot = self.target(manage, Action::Show(Panel::Sites));
        let ink = if hot {
            self.colors.accent
        } else {
            self.colors.muted
        };
        p.icon("pencil", manage.x + 13, manage.cy(), ink);
        p.text(
            bx(manage.x + 30, row_y, 65, 29),
            "Edit sites",
            13,
            false,
            ink,
            false,
        );
        if pages > 1 {
            let mid = a.mid();
            if self.site_page > 0 {
                self.icon_button(
                    p,
                    bx(mid - 64, row_y, 29, 29),
                    "back",
                    Action::SitePage(-1),
                    false,
                );
            }
            p.text(
                bx(mid - 33, row_y, 66, 29),
                &format!("{} / {pages}", self.site_page + 1),
                12,
                true,
                self.colors.muted,
                true,
            );
            if self.site_page + 1 < pages {
                self.icon_button(
                    p,
                    bx(mid + 35, row_y, 29, 29),
                    "forward",
                    Action::SitePage(1),
                    false,
                );
            }
        }
        for n in 0..=count {
            let r = bx(
                a.x + (n % cols) as i32 * cell,
                row_y + 37 + (n / cols) as i32 * 52,
                cell - 8,
                44,
            );
            if n == count {
                let hot = self.target(r, Action::EditSite(None));
                p.lens(
                    r,
                    13,
                    if hot {
                        self.colors.or(0x254638, self.colors.hover)
                    } else {
                        self.colors.or(0x122a22, self.colors.selected)
                    },
                );
                p.icon("new", r.x + 22, r.cy(), self.colors.accent);
                p.text(
                    bx(r.x + 39, r.y, r.w - 43, r.h),
                    "Add site",
                    14,
                    true,
                    self.colors.accent,
                    false,
                );
                continue;
            }
            self.site_tile(p, start + n, r, (0, 0));
        }
        row_y + 93 + (count / cols) as i32 * 52
    }

    pub(super) fn site_tile(&mut self, p: &mut Canvas, index: usize, r: Area, origin: (i32, i32)) {
        let url = self.prefs.sites[index].url.clone();
        let hot = self.target(
            bx(r.x + origin.0, r.y + origin.1, r.w, r.h),
            Action::Go(url),
        );
        let site = &self.prefs.sites[index];
        p.lens(
            r,
            13,
            if hot {
                self.colors.hover
            } else if self.prefs.oled {
                self.colors.surface_or(0x0d141a)
            } else {
                self.colors.surface_or(0x1f2b38)
            },
        );
        self.site_icon(p, site, r.x + 22, r.cy());
        p.text(
            bx(r.x + 44, r.y, r.w - 48, r.h),
            &site.title,
            14,
            false,
            if hot {
                self.fg()
            } else {
                self.colors.muted_or(0xbac8c5)
            },
            false,
        );
    }

    pub(super) fn sites_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Home shortcuts");
        self.btn(
            p,
            bx(x + w - 143, y + 5, 143, 39),
            "Add site",
            Action::EditSite(None),
            1,
        );
        p.text(
            bx(x, y + 50, w, 30),
            "Choose which websites appear on new tabs. Changes stay on this device.",
            14,
            false,
            self.colors.muted,
            false,
        );
        let n = self.prefs.sites.len();
        self.scroll = self.scroll.min(n.saturating_sub(self.rows()));
        for i in self.scroll..(self.scroll + self.rows()).min(n) {
            let r = bx(x, y + 90 + (i - self.scroll) as i32 * 60, w, 53);
            let site = &self.prefs.sites[i];
            p.glass(r, 11, self.colors.card);
            self.site_icon(p, site, x + 28, r.cy());
            p.text(
                bx(x + 55, r.y + 4, w - 320, 24),
                &site.title,
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 55, r.y + 27, w - 320, 20),
                &site.url,
                12,
                false,
                self.colors.muted,
                false,
            );
            if i > 0 {
                self.icon_button(
                    p,
                    bx(x + w - 257, r.y + 8, 34, 36),
                    "up",
                    Action::MoveSite(i, -1),
                    false,
                );
            }
            if i + 1 < n {
                self.icon_button(
                    p,
                    bx(x + w - 218, r.y + 8, 34, 36),
                    "down",
                    Action::MoveSite(i, 1),
                    false,
                );
            }
            self.btn(
                p,
                bx(x + w - 179, r.y + 8, 67, 36),
                "Edit",
                Action::EditSite(Some(i)),
                0,
            );
            self.btn(
                p,
                bx(x + w - 103, r.y + 8, 94, 36),
                "Remove",
                Action::Show(Panel::RemoveSite(i)),
                3,
            );
        }
        if n == 0 {
            self.empty(
                p,
                y + 72,
                "Make this space yours",
                "Select Add site to pin a website.",
            );
        }
        self.pager(p, n);
    }
    pub(super) fn site_form_ui(&mut self, p: &mut Canvas) {
        let field = self.site_field();
        let (title, detail, go) = match &self.panel {
            Panel::SiteAddress(i) => (
                if i.is_some() {
                    "Edit website"
                } else {
                    "Add a website"
                },
                "Enter a web address, such as example.com.",
                "Next",
            ),
            Panel::SiteName(_, site) => ("Name this shortcut", site.url.as_str(), "Save site"),
            _ => return,
        };
        let (x, y, w) = (field.x, field.y - 108, field.w);
        p.text(bx(x, y, w, 43), title, 26, true, self.fg(), false);
        p.text(
            bx(x, y + 52, w, 32),
            detail,
            15,
            false,
            self.colors.muted,
            false,
        );
        p.field(field, 12, self.field(), unsafe { GetFocus() } == self.edit);
        self.btn(
            p,
            bx(x + w - 259, y + 184, 118, 40),
            "Cancel",
            Action::ExitPanel,
            0,
        );
        self.btn(p, bx(x + w - 131, y + 184, 131, 40), go, Action::Submit, 1);
    }
}
