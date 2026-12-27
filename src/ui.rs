mod floating;
mod home;
mod menu;
mod rail;
use crate::player::Profile;
use crate::{
    model::{host, Engine, Mode},
    paint::{bx, Area, Canvas},
    state::{HEADER, TOP},
    Action, App, Panel, HDC,
};
use windows::Win32::{
    Foundation::RECT, UI::Input::KeyboardAndMouse::GetFocus, UI::WindowsAndMessaging::GetClientRect,
};

pub const FIELD: u32 = 0x121b20;
pub const FIELD_LIGHT: u32 = 0x202c37;
const MINT: u32 = 0x9be2c2;
const SOFT: u32 = 0x8d9c98;
const SUB: u32 = 0x657570;
const STROKE: u32 = 0x27302e;
const CARD: u32 = 0x121d23;
const TINT: u32 = 0x152f25;
const DEEP: u32 = 0x102219;
const HOT: u32 = 0x253941;
const PEACH: u32 = 0xe5ba92;

impl App {
    fn bg(&self) -> u32 {
        if self.prefs.oled {
            0
        } else {
            0x0c121e
        }
    }
    fn field(&self) -> u32 {
        if self.prefs.oled {
            FIELD
        } else {
            FIELD_LIGHT
        }
    }
    fn fg(&self) -> u32 {
        if self.prefs.oled {
            if self.active {
                0xd5dfda
            } else {
                0x9daea8
            }
        } else {
            0xf2f6f4
        }
    }
    fn target(&mut self, r: Area, a: Action) -> bool {
        let hot = self.hover.as_ref() == Some(&a);
        self.hits.push((r, a));
        hot
    }
    fn btn(&mut self, p: &mut Canvas, r: Area, label: &str, a: Action, kind: u8) {
        let hot = self.target(r, a);
        let (base, fg) = match kind {
            1 => (if hot { 0xafeaca } else { MINT }, DEEP),
            2 => (if hot { 0x274537 } else { TINT }, MINT),
            3 => (if hot { 0x4a2e26 } else { 0x341f1c }, 0xf3b2a0),
            _ => (if hot { HOT } else { self.field() }, self.fg()),
        };
        p.glass(r, 10, base);
        p.text(r, label, 14, true, fg, true);
    }
    fn icon_button(&mut self, p: &Canvas, r: Area, name: &str, a: Action, on: bool) {
        let hot = self.target(r, a);
        if hot {
            p.glass(r, 9, HOT);
        }
        p.icon(
            name,
            r.mid(),
            r.cy(),
            if on {
                MINT
            } else if hot {
                self.fg()
            } else {
                0xa4b0ab
            },
        );
    }
    pub fn paint(&mut self, dc: HDC) {
        self.hits.clear();
        if self.minimized {
            return;
        }
        let live = self.panel.shows_page() && self.current().live() && !self.resting();
        let mut bounds = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut bounds);
        }
        let height = if live {
            (self.header() as f32 * self.scale).round() as i32
        } else {
            bounds.bottom
        };
        if height <= 0 || bounds.right <= 0 {
            return;
        }
        let mut p = Canvas::new(dc, bounds.right, height, self.scale);
        p.fill(bx(0, 0, self.w + 2, self.h + 2), self.bg());
        if !live && self.panel != Panel::Sync {
            let mid = (self.w + self.rail_width()) / 2;
            let y = self.home_y();
            let oled = self.prefs.oled;
            if !oled {
                p.glow(bx(mid - 750, y - 490, 1150, 820), 0x87216470);
                p.glow(bx(mid - 95, y - 210, 840, 770), 0x723d3676);
            }
            if self.panel.shows_page() && self.home() {
                p.glow(
                    bx(mid - 363, y - 260, 532, 346),
                    if oled { 0x52226358 } else { 0x6230a887 },
                );
                p.glow(
                    bx(mid - 60, y - 196, 430, 348),
                    if oled { 0x5542346c } else { 0x6a775da1 },
                );
            } else if !self.panel.shows_page() || self.resting() {
                p.glow(
                    bx(mid - 515, 60, 674, 436),
                    if oled { 0x541a5452 } else { 0x4244a98d },
                );
                p.glow(
                    bx(mid - 65, 143, 575, 537),
                    if oled { 0x55312957 } else { 0x514d4d9e },
                );
            }
        }
        if self.fullscreen.is_none() {
            if self.player.is_some() {
                self.play_header(&mut p);
            } else {
                self.header_ui(&mut p);
            }
        }
        if !live {
            let shown = if self.panel.floating() {
                Panel::Page
            } else {
                self.panel.clone()
            };
            match shown {
                Panel::Page if self.resting() => self.rest_ui(&mut p),
                Panel::Page if self.home() => self.home_ui(&mut p),
                Panel::Profiles => self.profile_ui(&mut p),
                Panel::Page => self.wait_ui(&mut p),
                Panel::Groups(saved) => self.group_ui(&mut p, saved),
                Panel::Import => self.import_ui(&mut p),
                Panel::Sources => self.sources_ui(&mut p),
                Panel::Reading => {
                    let (x, y, w) = self.heading(&mut p, "Preparing preview");
                    p.text(bx(x,y+70,w,40),"Reading local links and checking for duplicates. Nothing has been imported.",15,false,SOFT,false);
                    self.btn(
                        &mut p,
                        bx(x, y + 136, 136, 42),
                        "Cancel",
                        Action::ExitPanel,
                        0,
                    );
                }
                Panel::Archive => self.archive_ui(&mut p),
                Panel::Preview => self.preview_ui(&mut p),
                Panel::Library(tabs) => self.library_ui(&mut p, tabs),
                Panel::Sync => self.sync_ui(&mut p),
                Panel::Engines => self.engines_ui(&mut p),
                Panel::EngineDefaults => self.engine_defaults_ui(&mut p),
                Panel::Extensions => self.extensions_ui(&mut p),
                Panel::Search => self.search_ui(&mut p),
                Panel::Keys => self.keys_ui(&mut p),
                Panel::Sites => self.sites_ui(&mut p),
                Panel::SiteAddress(_) | Panel::SiteName(..) => self.site_form_ui(&mut p),
                other => self.confirm_ui(&mut p, other),
            }
        }
        if self.rail_width() > 0 && !live {
            self.rail_ui(&mut p);
        }
        if let Some((msg, _)) = &self.toast {
            let width = (self.w - 80).min((msg.chars().count() as i32 * 8 + 54).clamp(235, 664));
            let y = if live { 6 } else { self.h - 54 };
            let a = bx((self.w - width) / 2, y, width, 36);
            self.hits.push((a, Action::Dismiss));
            p.glass(a, 11, 0x436855);
            p.glass(a.inner(1), 10, 0x13291e);
            p.text(a.inner(6), msg, 13, true, 0xc2e6d4, true);
        }
        // Paint only two narrow strips around a live renderer. No full-window
        // back buffer is needed for tab hover, title updates or scrolling.
        if live && self.rail_width() > 0 {
            drop(p);
            let wd = (self.rail_width() as f32 * self.scale).round() as i32;
            let mut tabs = Canvas::new(dc, wd, bounds.bottom, self.scale);
            tabs.below(self.header());
            self.rail_ui(&mut tabs);
        }
    }
    fn header_ui(&mut self, p: &mut Canvas) {
        let w = self.w;
        let fg = self.fg();
        let base = if self.prefs.oled { 0x060807 } else { 0x161d1f };
        p.band(
            bx(0, 0, w + 2, TOP),
            if self.prefs.oled { 0x0e161a } else { 0x222f40 },
            base,
        );
        let groups = bx(10, 8, 124, 32);
        if self.private {
            p.glass(groups, 10, 0x332946);
            p.icon("private", groups.x + 19, 24, 0xd1c1ff);
            p.text(
                bx(groups.x + 38, 7, 84, 34),
                "Incognito",
                14,
                true,
                0xe1d6ff,
                false,
            );
        } else {
            let hit = self.target(groups, Action::Show(Panel::Groups(false)));
            let surface = if hit {
                HOT
            } else if matches!(self.panel, Panel::Groups(_)) {
                TINT
            } else {
                base
            };
            if surface != base {
                p.glass(groups, 9, surface);
            }
            p.logo(27, 24, 10, surface, MINT);
            p.text(
                bx(46, 7, 63, 34),
                &self.current().group,
                14,
                true,
                fg,
                false,
            );
            p.icon("down", 119, 24, SOFT);
        }
        p.fill(bx(140, 15, 1, 18), STROKE);
        self.tools_header(p);
        if self.in_servo() && self.panel.shows_page() {
            return;
        }
        p.band(
            bx(0, TOP, w + 2, HEADER - TOP),
            if self.prefs.oled { 0x080b0f } else { 0x1b2832 },
            if self.prefs.oled { 0x020406 } else { 0x121d28 },
        );
        p.fill(
            bx(0, HEADER - 1, w + 2, 1),
            if self.prefs.oled { 0x1a211e } else { STROKE },
        );
        if !self.panel.shows_page() {
            self.icon_button(p, bx(12, TOP + 6, 36, 36), "back", Action::ExitPanel, false);
            p.text(
                bx(58, TOP + 5, w - 162, 38),
                match self.panel {
                    Panel::Sources => "Back to import",
                    Panel::Preview | Panel::Reading if !self.sources.is_empty() => {
                        "Back to profiles"
                    }
                    Panel::Preview | Panel::Reading => "Back to import",
                    Panel::ClearArchive => "Back to imported data",
                    _ => "Back to browser",
                },
                14,
                false,
                SOFT,
                false,
            );
            self.icon_button(
                p,
                bx(w - 48, TOP + 6, 36, 36),
                "close",
                Action::ExitPanel,
                false,
            );
            return;
        }
        for (i, (icon, a)) in [
            ("back", Action::Back),
            ("forward", Action::Forward),
            ("reload", Action::Reload),
            ("house", Action::Home),
        ]
        .into_iter()
        .enumerate()
        {
            if i < 3 && self.home() {
                p.icon(icon, 29 + i as i32 * 38, 72, 0x46514c);
            } else {
                self.icon_button(
                    p,
                    bx(11 + i as i32 * 38, TOP + 6, 36, 36),
                    icon,
                    a,
                    i == 3 && self.home(),
                );
            }
        }
        let rect = if self.home() {
            bx(167, TOP + 4, w - 260, 39)
        } else {
            self.address_rect()
        };
        let active = unsafe { GetFocus() } == self.edit && (!self.home() || self.top_edit);
        let hover = self.target(rect, Action::PlaceEdit(true));
        p.field(rect, 13, self.field(), active || hover);
        if self.home() && !self.top_edit {
            p.logo(rect.x + 20, 72, 8, self.field(), MINT);
            p.text(
                bx(rect.x + 39, rect.y, rect.w - 70, rect.h),
                if self.private {
                    "Incognito  /  New tab"
                } else {
                    "Sable  /  New tab"
                },
                14,
                false,
                SOFT,
                false,
            );
        } else {
            p.icon("globe", rect.x + 19, 72, SOFT);
            if self.current().loading {
                p.fill(
                    bx(rect.x + 10, rect.y + rect.h - 2, (rect.w - 20) / 3, 1),
                    MINT,
                );
            }
        }
        if !self.home() {
            self.icon_button(p, bx(w - 127, TOP + 6, 36, 36), "full", Action::Full, false);
            if !self.private {
                let saved = self
                    .library
                    .lock()
                    .unwrap()
                    .data
                    .contains("bookmark", &self.current().url);
                self.icon_button(
                    p,
                    bx(w - 87, TOP + 6, 36, 36),
                    if saved { "saved" } else { "save" },
                    Action::Bookmark,
                    saved,
                );
            }
        } else if !self.private {
            self.icon_button(
                p,
                bx(w - 87, TOP + 6, 36, 36),
                "send",
                Action::Show(Panel::Library(true)),
                false,
            );
        }
        if !self.private {
            self.icon_button(
                p,
                bx(w - 48, TOP + 6, 36, 36),
                "library",
                Action::Show(Panel::Library(false)),
                false,
            );
        }
    }
    fn home_ui(&mut self, p: &mut Canvas) {
        let x = (self.w + self.rail_width()) / 2;
        let y = self.home_y();
        let fg = self.fg();
        if self.h > 574 {
            p.orbit(x, y - 101, self.bg());
        } else {
            p.logo(x, y - 68, 26, self.bg(), MINT);
        }
        p.text(
            bx(x - 200, y - 37, 400, 65),
            if self.private {
                "Incognito"
            } else if self.player.is_some() {
                "Sable Play"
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
        p.icon("search", a.x + 25, a.cy(), MINT);
        if self.top_edit || self.panel.floating() {
            p.text(
                bx(a.x + 51, a.y, a.w - 105, a.h),
                "Search the web or type an address",
                17,
                false,
                SOFT,
                false,
            );
        }
        let go = bx(a.x + a.w - 47, a.y + 9, 38, 38);
        let hot = self.target(go, Action::Submit);
        p.glass(go, 12, if hot { MINT } else { 0x223e32 });
        p.icon("enter", go.mid(), go.cy(), if hot { DEEP } else { MINT });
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
                SOFT,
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
                0xe2d7ff,
                true,
            );
            p.text(
                bx(x - 320, y + 147, 640, 27),
                "End this window to discard its tabs and site data. Downloads stay on your device.",
                14,
                false,
                0xb5c2c2,
                true,
            );
            p.text(
                bx(x - 320, y + 176, 640, 27),
                "Websites and your network can still see your activity.",
                14,
                false,
                0xb5c2c2,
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
                MINT
            } else {
                SOFT
            };
            p.icon(icon, r.x + 17, r.cy(), ink);
            p.text(bx(r.x + 34, r.y, 95, r.h), title, 14, false, ink, false);
        }
        if footer_y + 84 < self.h {
            let live = self.tabs.iter().filter(|t| t.live()).count();
            let line = if live == 0 && self.chromium_pids.is_empty() {
                "Engines idle".to_owned()
            } else {
                format!("{live} live tab{}", if live == 1 { "" } else { "s" })
            };
            p.circle(
                (self.rail_width() + 26) as f32,
                (self.h - 25) as f32,
                3.,
                if live == 0 { 0x638872 } else { PEACH },
            );
            p.text(
                bx(self.rail_width() + 39, self.h - 44, 180, 38),
                &line,
                12,
                false,
                SUB,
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
                if hover { MINT } else { SOFT },
                true,
            );
        }
    }
    fn wait_ui(&mut self, p: &mut Canvas) {
        let left = self.rail_width();
        let x = (self.w + left) / 2;
        let y = (self.h + HEADER) / 2;
        let engine = self.current().engine.unwrap_or(Engine::Chromium).label();
        p.logo(x, y - 76, 26, self.bg(), MINT);
        if let Some(e) = self.current().error.clone() {
            p.text(
                bx(left + 30, y - 35, self.w - left - 60, 36),
                &format!("{engine} couldn't open this page"),
                22,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(left + 30, y + 6, self.w - left - 60, 34),
                &e,
                14,
                false,
                SOFT,
                true,
            );
            self.btn(p, bx(x - 135, y + 67, 120, 40), "Retry", Action::Reload, 1);
            self.btn(
                p,
                bx(x + 2, y + 67, 138, 40),
                "Switch engine",
                Action::Show(Panel::Engines),
                0,
            );
        } else {
            p.text(
                bx(left + 24, y - 16, self.w - left - 48, 40),
                &format!("Opening {engine}…"),
                18,
                true,
                self.fg(),
                true,
            );
        }
    }

    fn heading(&mut self, p: &mut Canvas, name: &str) -> (i32, i32, i32) {
        let width = (self.w - 80).min(728);
        let x = (self.w - width) / 2;
        let y = HEADER + 22;
        p.text(bx(x, y, width - 200, 48), name, 30, true, self.fg(), false);
        (x, y, width)
    }
    fn section_button(&mut self, p: &mut Canvas, r: Area, s: &str, to: Action, active: bool) {
        let hot = self.target(r, to);
        if active || hot {
            p.glass(r, 10, if active { TINT } else { HOT });
        }
        p.text(r, s, 14, true, if active { MINT } else { SOFT }, true);
    }
    fn empty(&self, p: &mut Canvas, y: i32, a: &str, b: &str) {
        let center = (self.h + y) / 2;
        p.logo(self.w / 2, center - 52, 22, self.bg(), MINT);
        p.text(
            bx(20, center - 17, self.w - 40, 32),
            a,
            19,
            true,
            self.fg(),
            true,
        );
        p.text(
            bx(20, center + 22, self.w - 40, 28),
            b,
            14,
            false,
            SOFT,
            true,
        );
    }
    fn pager(&mut self, p: &mut Canvas, n: usize) {
        if n <= self.rows() {
            return;
        }
        let x = self.w / 2;
        let y = self.h - 47;
        self.icon_button(
            p,
            bx(x - 102, y, 36, 35),
            "back",
            Action::Scroll(-(self.rows() as i32)),
            false,
        );
        p.text(
            bx(x - 60, y, 120, 35),
            &format!(
                "{}–{}  /  {n}",
                self.scroll + 1,
                (self.scroll + self.rows()).min(n)
            ),
            13,
            false,
            SOFT,
            true,
        );
        self.icon_button(
            p,
            bx(x + 66, y, 36, 35),
            "forward",
            Action::Scroll(self.rows() as i32),
            false,
        );
    }
    fn group_ui(&mut self, p: &mut Canvas, saved: bool) {
        let (x, y, w) = self.heading(p, "Tab groups");
        self.section_button(
            p,
            bx(x + w - 206, y + 6, 99, 36),
            "Open",
            Action::Show(Panel::Groups(false)),
            !saved,
        );
        self.section_button(
            p,
            bx(x + w - 104, y + 6, 104, 36),
            "Saved",
            Action::Show(Panel::Groups(true)),
            saved,
        );
        let edit = self.group_field();
        p.field(edit, 11, self.field(), unsafe { GetFocus() } == self.edit);
        self.btn(
            p,
            bx(x + w - 245, edit.y, 113, 42),
            "+ New group",
            Action::NewGroup,
            0,
        );
        self.btn(
            p,
            bx(x + w - 122, edit.y, 122, 42),
            "Save group",
            Action::SaveGroup,
            1,
        );
        let groups = self.groups();
        let n = if saved {
            self.saved.len()
        } else {
            groups.len()
        };
        if n == 0 {
            self.empty(p,edit.y+55,"Save a group for later","Save group keeps the current group’s links together. Open tabs also restore automatically.");
        }
        self.scroll = self.scroll.min(n.saturating_sub(self.rows()));
        for i in self.scroll..(self.scroll + self.rows()).min(n) {
            let top = edit.y + 56 + (i - self.scroll) as i32 * 60;
            let row = bx(x, top, w, 54);
            let (name, count, action, remove) = if saved {
                let b = &self.saved[i];
                (
                    b.name.clone(),
                    b.tabs.len(),
                    Action::OpenGroup(i),
                    Panel::DeleteSaved(i),
                )
            } else {
                let name = groups[i].clone();
                let tabs = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.group == name)
                    .map(|(j, _)| j)
                    .collect::<Vec<_>>();
                let index = if tabs.contains(&self.sel) {
                    self.sel
                } else {
                    tabs[0]
                };
                (
                    name.clone(),
                    tabs.len(),
                    Action::Select(index),
                    Panel::CloseGroup(name),
                )
            };
            let selected = !saved && self.current().group == name;
            let hover = self.target(row, action);
            if selected || hover {
                p.glass(row, 11, if selected { TINT } else { CARD });
            }
            let cy = row.cy();
            p.circle(
                (x + 21) as f32,
                cy as f32,
                4.5,
                [MINT, PEACH, 0xa4bbed, 0xc7addb][i % 4],
            );
            p.text(
                bx(x + 40, top, w - 345, 54),
                &name,
                16,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + w - 290, top, 84, 54),
                &format!("{count} tab{}", if count == 1 { "" } else { "s" }),
                13,
                false,
                SOFT,
                false,
            );
            if saved {
                p.text(
                    bx(x + w - 181, top, 127, 54),
                    "Reopen",
                    14,
                    true,
                    MINT,
                    true,
                );
            } else if !selected {
                self.btn(
                    p,
                    bx(x + w - 192, top + 9, 144, 36),
                    "Move tab here",
                    Action::MoveGroup(name),
                    0,
                );
            } else {
                p.text(
                    bx(x + w - 174, top, 108, 54),
                    "Current",
                    13,
                    true,
                    MINT,
                    true,
                );
            }
            self.icon_button(
                p,
                bx(x + w - 41, top + 10, 32, 34),
                "close",
                Action::Show(remove),
                false,
            );
        }
        self.pager(p, n);
    }
    fn import_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Import browser data");
        self.btn(
            p,
            bx(x + w - 165, y + 5, 165, 38),
            "View imported",
            Action::Archive(0),
            2,
        );
        let choices = [
            (
                "search",
                "From this PC",
                "Preview bookmarks, history and top sites from a local profile.",
                "Find browsers",
                Action::FindSources,
            ),
            (
                "import",
                "From a file",
                "Choose bookmark HTML, a Bookmarks file or transfer JSON.",
                "Choose file…",
                Action::ChooseFile,
            ),
            (
                "send",
                "Include open tabs and reading list",
                "Load Sable Transfer in your old browser. Save a file, then import it here.",
                "Open folder",
                Action::TransferFolder,
            ),
        ];
        let step = ((self.h - y - 140) / 3).clamp(70, 94);
        for (i, (icon, title, desc, button, action)) in choices.into_iter().enumerate() {
            let a = bx(x, y + 60 + i as i32 * step, w, step - 7);
            let hot = self.target(a, action);
            p.glass(a, 14, if hot { HOT } else { CARD });
            p.icon(icon, x + 25, a.cy(), MINT);
            p.text(
                bx(x + 48, a.cy() - 26, w - 220, 26),
                title,
                16,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 48, a.cy() + 1, w - 220, 23),
                desc,
                13,
                false,
                0xa8b8b5,
                false,
            );
            let b = bx(x + w - 155, a.cy() - 19, 142, 38);
            p.glass(b, 10, if i == 0 { MINT } else { TINT });
            p.text(b, button, 14, true, if i == 0 { DEEP } else { MINT }, true);
        }
        let end = y + 68 + step * 3;
        self.btn(p, bx(x, end, 165, 38), "Setup guide", Action::Guide, 0);
        p.text(
            bx(x + 182, end, w - 182, 38),
            "Review and choose categories before any data is saved.",
            14,
            false,
            SOFT,
            false,
        );
        if self.h > end + 87 {
            p.text(
                bx(x, end + 54, w, 24),
                "Passwords, cookies, payment details and private tabs stay out of the transfer.",
                13,
                false,
                SOFT,
                false,
            );
        }
    }
    fn sources_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Choose a profile");
        self.btn(
            p,
            bx(x + w - 132, y + 4, 132, 38),
            "Other ways",
            Action::ExitPanel,
            2,
        );
        let n = self.sources.len();
        if n == 0 {
            self.empty(
                p,
                y + 55,
                "No supported profiles found",
                "Choose Other ways to import an exported file instead.",
            );
            return;
        }
        p.text(bx(x,y+48,w,35),"Choose one to read the listed data for a preview. Only the selected categories will be imported.",14,false,SOFT,false);
        let rows = self.rows();
        self.scroll = self.scroll.min(n.saturating_sub(rows));
        for i in self.scroll..(self.scroll + rows).min(n) {
            let r = bx(x, y + 92 + (i - self.scroll) as i32 * 60, w, 54);
            let hot = self.target(r, Action::UseSource(i));
            let s = &self.sources[i];
            p.glass(r, 12, if hot { HOT } else { CARD });
            p.icon("globe", r.x + 24, r.cy(), MINT);
            p.text(
                bx(x + 47, r.y, w / 2 - 64, r.h),
                &format!("{}   ·   {}", s.browser, s.profile),
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + w / 2 - 14, r.y, w / 2 - 26, r.h),
                &s.details,
                13,
                false,
                0xa7b5b5,
                false,
            );
            p.icon("next", x + w - 22, r.cy(), SOFT);
        }
        self.pager(p, n);
    }
    fn archive_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Imported data");
        if !self.archive.items.is_empty() {
            self.btn(
                p,
                bx(x + w - 260, y + 5, 85, 38),
                "Clear",
                Action::Show(Panel::ClearArchive),
                0,
            );
        }
        self.btn(
            p,
            bx(x + w - 162, y + 5, 162, 38),
            "Import data…",
            Action::Import,
            1,
        );
        let bar = self.archive_field();
        p.field(bar, 11, self.field(), unsafe { GetFocus() } == self.edit);
        let filter = self.archive.filter;
        self.btn(
            p,
            bx(x + w - 102, bar.y, 102, 39),
            "Search",
            Action::Archive(filter),
            2,
        );
        let tags = [
            "All",
            "Bookmarks",
            "Open tabs",
            "Recent",
            "History",
            "Reading list",
            "Top sites",
        ];
        let lengths = [60, 128, 111, 98, 99, 126, 106];
        let mut left = x;
        for (i, name) in tags.iter().enumerate() {
            let size = w * lengths[i] / 728;
            self.section_button(
                p,
                bx(left, bar.y + 49, size - 3, 33),
                name,
                Action::Archive(i),
                filter == i,
            );
            left += size;
        }
        let n = self.archive.visible.len();
        if self.archive.items.is_empty() {
            let top = (y + 183 + ((self.h - y - 315) / 3).max(3)).min(self.h - 150);
            p.text(
                bx(x, top, w, 38),
                "Bring your pages from another browser",
                22,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(x, top + 43, w, 25),
                "Select Import data to find local browsers or choose an export.",
                14,
                false,
                SOFT,
                true,
            );
            p.text(
                bx(x, top + 75, w, 25),
                "For live tabs and your reading list, use Sable Transfer in your old browser.",
                14,
                false,
                SOFT,
                true,
            );
            p.text(
                bx(x, top + 107, w, 25),
                "Your archive stays on this PC. Only bookmarks added to Library can sync.",
                14,
                false,
                MINT,
                true,
            );
        } else if n == 0 {
            self.empty(
                p,
                bar.y + 92,
                "No matches",
                "Try another category or clear the search field.",
            );
        }
        let count = self.rows();
        self.scroll = self.scroll.min(n.saturating_sub(count));
        for i in self.scroll..(self.scroll + count).min(n) {
            let top = bar.y + 91 + (i - self.scroll) as i32 * 60;
            let r = &self.archive.items[self.archive.visible[i]];
            let title = r.title.clone();
            let detail = r.detail();
            let url = r.url.clone();
            let a = bx(x, top, w, 55);
            if self.target(a, Action::Go(url)) {
                p.glass(a, 10, CARD);
            }
            p.icon("globe", x + 17, top + 27, MINT);
            p.text(
                bx(x + 38, top + 5, w - 74, 24),
                &title,
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 38, top + 30, w - 66, 20),
                &detail,
                13,
                false,
                SOFT,
                false,
            );
            p.icon("next", x + w - 17, top + 27, SUB);
        }
        self.pager(p, n);
    }
    fn preview_ui(&mut self, p: &mut Canvas) {
        let Some(plan) = self.archive.preview.as_ref() else {
            return;
        };
        let (counts, chosen, skipped, total, share, allow, added) = (
            plan.counts,
            plan.chosen,
            plan.skipped,
            plan.selected(),
            plan.library,
            plan.can_share,
            plan.to_share,
        );
        let (x, y, w) = self.heading(p, "Import browser data");
        p.text(
            bx(x + w - 206, y + 4, 206, 38),
            &format!("{total} selected  ·  {skipped} skipped"),
            14,
            true,
            MINT,
            true,
        );
        for (i, label) in crate::transfer::LABELS.iter().enumerate() {
            let r = bx(
                x + i as i32 % 3 * (w / 3 + 3),
                y + 60 + i as i32 / 3 * 60,
                w / 3 - 6,
                51,
            );
            let ink = if chosen[i] {
                MINT
            } else if counts[i] == 0 {
                SUB
            } else {
                self.fg()
            };
            let hot = counts[i] != 0 && self.target(r, Action::ImportKind(i));
            p.glass(
                r,
                11,
                if hot {
                    HOT
                } else if chosen[i] {
                    TINT
                } else {
                    CARD
                },
            );
            p.text(
                bx(r.x + 13, r.y, r.w - 89, r.h),
                label,
                14,
                true,
                ink,
                false,
            );
            p.text(
                bx(r.x + r.w - 79, r.y, 74, r.h),
                &counts[i].to_string(),
                14,
                true,
                ink,
                true,
            );
        }
        let text = if added == 0 {
            "No new bookmarks for Library.".into()
        } else if !allow {
            "Library limit reached. Bookmarks will remain in the local archive.".into()
        } else if !chosen[0] {
            "Bookmarks are excluded.".into()
        } else if share {
            format!("On   ·   Add {added} bookmarks to Library for the next phone sync")
        } else {
            "Off   ·   Keep bookmarks in this local archive only".into()
        };
        let r = bx(x, y + 185, w, 39);
        if allow && chosen[0] {
            self.btn(p, r, &text, Action::ImportSync, if share { 2 } else { 0 });
        } else {
            p.text(r, &text, 14, false, SOFT, true);
        }
        p.text(
            bx(x, y + 232, w, 25),
            "Tabs become saved groups. Imported history stays on this PC.",
            14,
            false,
            self.fg(),
            true,
        );
        p.text(
            bx(x, y + 259, w, 22),
            if self.archive.unavailable {"Some files were unavailable. Close the source browser and retry or use Sable Transfer."} else {"Nothing opens automatically. Unsupported links and duplicates are skipped."},
            13,
            false,
            SOFT,
            true,
        );
        self.btn(
            p,
            bx(self.w / 2 - 151, y + 302, 141, 42),
            "Cancel",
            Action::ExitPanel,
            0,
        );
        self.btn(
            p,
            bx(self.w / 2 + 8, y + 302, 141, 42),
            "Import",
            Action::Apply,
            1,
        );
    }
    fn library_ui(&mut self, p: &mut Canvas, tabs: bool) {
        let (x, y, w) = self.heading(p, "Library");
        self.section_button(
            p,
            bx(x + w - 248, y + 6, 118, 36),
            "Bookmarks",
            Action::Show(Panel::Library(false)),
            !tabs,
        );
        self.section_button(
            p,
            bx(x + w - 128, y + 6, 128, 36),
            "Shared tabs",
            Action::Show(Panel::Library(true)),
            tabs,
        );
        let rows = self
            .library
            .lock()
            .unwrap()
            .data
            .active(if tabs { "tab" } else { "bookmark" });
        let detail = if tabs {
            "Scan a new code for each sync."
        } else {
            "Bookmarks sync when you scan a code."
        };
        p.text(bx(x, y + 51, w - 312, 33), detail, 14, false, SOFT, false);
        self.btn(
            p,
            bx(x + w - 307, y + 50, 146, 35),
            "Import & search",
            Action::Archive(0),
            0,
        );
        if !self.home() {
            let saved = rows.iter().any(|e| e.url == self.current().url);
            self.btn(
                p,
                bx(x + w - 150, y + 50, 150, 35),
                if tabs {
                    "Share current tab"
                } else if saved {
                    "Update bookmark"
                } else {
                    "Save current tab"
                },
                if tabs { Action::Send } else { Action::Bookmark },
                2,
            );
        }
        if rows.is_empty() {
            self.empty(
                p,
                y + 85,
                if tabs {
                    "No shared tabs yet"
                } else {
                    "No bookmarks yet"
                },
                if tabs {
                    "Use Share current tab, then select Sync."
                } else {
                    "Use the bookmark icon to save a page."
                },
            );
        }
        let n = rows.len();
        self.scroll = self.scroll.min(n.saturating_sub(self.rows()));
        for (i, e) in rows.iter().enumerate().skip(self.scroll).take(self.rows()) {
            let top = y + 99 + 60 * (i - self.scroll) as i32;
            let a = bx(x, top, w, 56);
            if self.target(a, Action::Go(e.url.clone())) {
                p.glass(a, 10, CARD);
            }
            p.icon(if tabs { "send" } else { "saved" }, x + 20, top + 28, MINT);
            p.text(
                bx(x + 46, top + 4, w - 180, 24),
                if e.title.is_empty() { &e.url } else { &e.title },
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 46, top + 29, w - 180, 21),
                &e.url,
                13,
                false,
                SOFT,
                false,
            );
            self.icon_button(
                p,
                bx(x + w - 46, top + 10, 36, 36),
                "close",
                Action::Show(Panel::Remove(Box::new(e.clone()))),
                false,
            );
        }
        self.pager(p, n);
    }
    fn sync_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Sync with Android");
        let side = (self.h - HEADER - 112).clamp(240, 332).min(w / 2 - 10);
        let top = y + 74;
        if let Some(pair) = &self.pairing {
            p.qr(&pair.qr, bx(x, top, side, side));
            let left = x + side + 24;
            let width = w - side - 24;
            let lines = [
                ("01   Connect to the same Wi-Fi", self.fg(), true),
                ("02   In Sable, choose Scan to sync", self.fg(), true),
                ("03   Check the PC address and confirm", self.fg(), true),
            ];
            for (i, (s, c, b)) in lines.iter().enumerate() {
                p.text(
                    bx(left, top + i as i32 * 37, width, 35),
                    s,
                    15,
                    *b,
                    *c,
                    false,
                );
            }
            let seconds = pair
                .until
                .saturating_duration_since(std::time::Instant::now())
                .as_secs();
            p.text(
                bx(left, top + 126, width, 28),
                &format!("{}    •    {seconds}s left", pair.ip),
                15,
                true,
                MINT,
                false,
            );
            p.text(
                bx(left, top + 166, width, 22),
                "Bookmarks and shared tabs merge both ways.",
                13,
                false,
                SOFT,
                false,
            );
            p.text(
                bx(left, top + 189, width, 22),
                "Removals sync too. Keep this code private.",
                13,
                false,
                SOFT,
                false,
            );
            self.btn(
                p,
                bx(left, top + 233, 135, 39),
                "Cancel sync",
                Action::ExitPanel,
                0,
            );
        } else {
            let msg = self.pair_status.as_deref().unwrap_or("Session finished.");
            p.logo(self.w / 2, top + 45, 32, self.bg(), MINT);
            p.text(bx(x, top + 112, w, 36), msg, 17, true, self.fg(), true);
            self.btn(
                p,
                bx(self.w / 2 - 155, top + 180, 148, 42),
                "Back",
                Action::ExitPanel,
                0,
            );
            self.btn(
                p,
                bx(self.w / 2 + 6, top + 180, 148, 42),
                "New code",
                Action::Sync,
                1,
            );
        }
    }
    fn engines_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Browser engine");
        let actual = self.current().engine.unwrap_or_else(|| {
            self.decision_for(self.current(), &self.current().url, self.prefs.mode)
                .engine
        });
        let pinned = self.current().engine_choice;
        let key = host(&self.current().url);
        let rule = self.prefs.rules.get(&key).copied();
        p.text(
            bx(x + w - 200, y + 5, 200, 38),
            &format!(
                "{}  ·  {}",
                if self.home() { "Next page" } else { "In use" },
                actual.label()
            ),
            14,
            true,
            MINT,
            true,
        );
        let choices = [
            ("Use default", None),
            ("Chromium", Some(Engine::Chromium)),
            ("Servo", Some(Engine::Servo)),
        ];
        let step = (w - 12) / 3;
        let r = bx(x, y + 60, w, 125);
        p.glass(r, 16, if self.prefs.oled { 0x0c1917 } else { 0x142822 });
        p.icon("window", x + 27, y + 85, MINT);
        p.text(
            bx(x + 48, y + 72, w - 72, 26),
            "This tab only",
            17,
            true,
            MINT,
            false,
        );
        let note = if self.prefs.mode == Mode::Lite {
            "Chromium is off for the browser. Choose Auto in Browser defaults to enable it."
        } else if self.current().engine == Some(Engine::Chromium) && pinned == Some(Engine::Servo) {
            "Servo could not start. Choose Servo to retry this tab."
        } else {
            "Keep this choice when switching pages and after a restart. Other tabs stay unchanged."
        };
        p.text(
            bx(x + 18, y + 99, w - 36, 22),
            note,
            13,
            false,
            0xc2d8d2,
            false,
        );
        for (i, (label, choice)) in choices.into_iter().enumerate() {
            self.btn(
                p,
                bx(x + 12 + step * i as i32, y + 132, step - 11, 40),
                label,
                Action::TabEngine(choice),
                if pinned == choice { 1 } else { 0 },
            );
        }
        let subtitle = if key.is_empty() {
            "Website rule".to_string()
        } else {
            format!("Website rule    ·    {key}")
        };
        p.text(
            bx(x + 1, y + 202, w, 26),
            &subtitle,
            16,
            true,
            self.fg(),
            false,
        );
        if !key.is_empty() {
            let note = if pinned.is_some() {
                "This tab has its own choice. Site rules apply to other new pages in Auto."
            } else {
                "Remember this host in Auto. A tab's own choice takes priority."
            };
            p.text(bx(x + 1, y + 227, w - 2, 23), note, 13, false, SOFT, false);
            for (i, (label, choice)) in choices.into_iter().enumerate() {
                self.btn(
                    p,
                    bx(x + (step + 6) * i as i32, y + 260, step, 37),
                    if choice.is_none() {
                        "Reset site"
                    } else {
                        label
                    },
                    Action::Site(choice),
                    if rule == choice { 2 } else { 0 },
                );
            }
        } else {
            p.text(
                bx(x, y + 231, w, 28),
                "Open a website to set a rule for its host.",
                14,
                false,
                SOFT,
                false,
            );
        }
        p.fill(bx(x, y + 316, w, 1), STROKE);
        let defaults = bx(x, y + 330, w, 60);
        let hot = self.target(defaults, Action::Show(Panel::EngineDefaults));
        p.glass(defaults, 13, if hot { HOT } else { CARD });
        p.text(
            bx(x + 18, defaults.y + 5, w - 220, 25),
            "Browser defaults",
            15,
            true,
            self.fg(),
            false,
        );
        p.text(
            bx(x + 18, defaults.y + 30, w - 160, 19),
            "Change the default engine or turn Chromium off for all tabs.",
            13,
            false,
            SOFT,
            false,
        );
        p.text(
            bx(x + w - 135, defaults.y, 90, 60),
            self.prefs.mode.label(),
            14,
            true,
            MINT,
            true,
        );
        p.icon("forward", x + w - 24, defaults.cy(), MINT);
    }
    fn engine_defaults_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Browser defaults");
        let status = if self.starting_label() {
            "Chromium starting"
        } else if self.chromium_pids.is_empty() {
            "Chromium stopped"
        } else if self.tabs.iter().any(|t| t.page.is_some()) {
            "Chromium running"
        } else {
            "Closing Chromium…"
        };
        p.text(
            bx(x + w - 200, y + 5, 200, 38),
            status,
            14,
            true,
            MINT,
            true,
        );
        let options = [
            (
                Mode::Lite,
                "Off  ·  Servo only",
                "Chromium stays off. Servo is experimental. Avoid sign-ins and sensitive sites.",
            ),
            (
                Mode::Auto,
                "Auto",
                "Chromium by default. Use Servo only for sites you choose.",
            ),
            (
                Mode::Chromium,
                "On  ·  Chromium by default",
                "Use Chromium except on tabs with their own engine choice.",
            ),
        ];
        for (i, (m, title, desc)) in options.into_iter().enumerate() {
            let top = y + 62 + i as i32 * 68;
            let a = bx(x, top, w, 61);
            let active = m == self.prefs.mode;
            let hover = self.target(a, Action::Mode(m));
            p.glass(
                a,
                13,
                if active {
                    TINT
                } else if hover {
                    HOT
                } else {
                    CARD
                },
            );
            p.arc(
                (x + 24, a.cy()),
                8,
                0.,
                360.,
                if active { MINT } else { SUB },
                1.5,
            );
            if active {
                p.circle((x + 24) as f32, a.cy() as f32, 4., MINT);
            }
            p.text(
                bx(x + 48, top + 6, w - 65, 23),
                title,
                16,
                true,
                if active { MINT } else { self.fg() },
                false,
            );
            p.text(
                bx(x + 48, top + 31, w - 65, 22),
                desc,
                13,
                false,
                0xa4b3ad,
                false,
            );
        }
        self.btn(
            p,
            bx(x, y + 288, w, 44),
            "Back to tab and website settings",
            Action::Show(Panel::Engines),
            2,
        );
    }
    fn starting_label(&self) -> bool {
        self.tabs
            .iter()
            .any(|t| t.engine == Some(Engine::Chromium) && t.loading && t.page.is_none())
    }
    fn keys_ui(&mut self, p: &mut Canvas) {
        use crate::commands::COMMANDS;
        let (x, y, w) = self.heading(p, "Keyboard shortcuts");
        self.btn(
            p,
            bx(x + w - 158, y + 4, 158, 39),
            "Restore defaults",
            Action::Show(Panel::ResetKeys),
            0,
        );
        let help = if self.capture_key.is_some() {
            "Press a shortcut now. Esc cancels. Backspace or Delete clears this binding."
        } else {
            "Click a shortcut and press the new keys. Use Ctrl, Alt or a function key."
        };
        p.text(
            bx(x, y + 51, w, 30),
            help,
            14,
            false,
            if self.capture_key.is_some() {
                MINT
            } else {
                SOFT
            },
            false,
        );
        self.scroll = self.scroll.min(COMMANDS.len().saturating_sub(self.rows()));
        for (i, cmd) in COMMANDS
            .iter()
            .enumerate()
            .skip(self.scroll)
            .take(self.rows())
        {
            let r = bx(x, y + 89 + (i - self.scroll) as i32 * 60, w, 53);
            let active = self.capture_key == Some(i);
            let hot = self.target(r, Action::Bind(i));
            p.glass(
                r,
                11,
                if active {
                    TINT
                } else if hot {
                    HOT
                } else {
                    CARD
                },
            );
            p.text(
                bx(x + 18, r.y, w - 362, r.h),
                cmd.title,
                15,
                true,
                self.fg(),
                false,
            );
            let name = if active {
                "Press keys…".into()
            } else {
                self.prefs
                    .binding(cmd)
                    .map(|k| k.label())
                    .unwrap_or_else(|| "Click to set".into())
            };
            let field = bx(x + w - 335, r.y + 8, 223, 37);
            p.glass(field, 8, if active { 0x214b40 } else { self.bg() });
            p.text(
                field,
                &name,
                14,
                true,
                if active || self.prefs.binding(cmd).is_some() {
                    MINT
                } else {
                    SOFT
                },
                true,
            );
            if self.prefs.keys.contains_key(cmd.id) {
                self.btn(
                    p,
                    bx(x + w - 99, r.y + 8, 88, 37),
                    "Reset",
                    Action::DefaultKey(i),
                    0,
                );
            }
        }
        self.pager(p, COMMANDS.len());
    }
    fn extensions_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Extensions");
        if self.extension_page().is_none() {
            self.empty(
                p,
                y + 48,
                if self.prefs.mode == Mode::Lite {
                    "Chromium is off"
                } else {
                    "Starting Chromium…"
                },
                "Installed extensions run only while Chromium is active.",
            );
            self.btn(
                p,
                bx(self.w / 2 - 96, self.h - 93, 192, 40),
                "Choose engine",
                Action::Show(Panel::Engines),
                2,
            );
            return;
        }
        self.btn(
            p,
            bx(x + w - 170, y + 5, 170, 40),
            "Load unpacked…",
            Action::ChooseExtension,
            1,
        );
        self.btn(
            p,
            bx(x + w - 321, y + 5, 140, 40),
            "Bitwarden",
            Action::Bitwarden,
            2,
        );
        p.text(
            bx(x, y + 56, w, 34),
            "Pin extensions from the puzzle menu. Only load unpacked extensions you trust.",
            14,
            false,
            SOFT,
            false,
        );
        let n = self.extensions.len();
        self.scroll = self.scroll.min(n.saturating_sub(self.rows()));
        for i in self.scroll..(self.scroll + self.rows()).min(n) {
            let a = bx(x, y + 95 + 60 * (i - self.scroll) as i32, w, 53);
            let ext = &self.extensions[i];
            p.glass(a, 10, CARD);
            p.text(
                bx(x + 16, a.y, w - 285, 53),
                &ext.name,
                15,
                true,
                self.fg(),
                false,
            );
            let active = ext.enabled;
            let id = ext.id.clone();
            self.btn(
                p,
                bx(x + w - 249, a.y + 8, 108, 37),
                if active { "Disable" } else { "Enable" },
                Action::ChangeExt(id.clone()),
                if active { 2 } else { 0 },
            );
            self.btn(
                p,
                bx(x + w - 127, a.y + 8, 115, 37),
                "Remove",
                Action::Show(Panel::RemoveExt(id)),
                3,
            );
        }
        if n == 0 {
            self.empty(
                p,
                y + 90,
                "No extensions installed",
                "Choose a folder with a manifest.json file to get started.",
            );
        }
        self.pager(p, n);
    }
    fn confirm_ui(&mut self, p: &mut Canvas, panel: Panel) {
        let (title,desc,detail,button)=match panel{
            Panel::ConfirmTab(_,url,_)=>("Reload only this tab?".into(),"Unsaved work on this page may be lost. Other tabs will keep running.", format!("{}   ·   No changes to the site's default engine",host(&url)), "Reload tab"),
            Panel::Confirm(m)=>(format!("Switch to {}?",m.label()),"Pages using a different engine will reload. Unsaved form changes may be lost.","Other tabs keep their last saved URL and reload when selected.".into(),"Switch"),
            Panel::ConfirmSite(site,which)=>("Change this site’s engine?".into(),"This enables Auto. The current tab may reload and lose unsaved changes.",format!("{}  ·  {}",site,which.map(|e|e.label()).unwrap_or("Default")),"Apply"),
            Panel::LaunchPlay if self.home()=>("Open Isolated Play?".into(),"This opens a separate window with its own login and no extensions.","It can reopen your last isolated game.".into(),"Open"),
            Panel::LaunchPlay=>("Move to Isolated Play?".into(),"A separate login is used. Unloading this tab may lose unsaved progress.",format!("Only the URL is transferred   ·   {}",host(&self.current().url)),"Open"),
            Panel::ReloadForPlay=>("Reload in Chromium?".into(),"This tab uses Servo. Reloading may lose unsaved progress or form data.","Other tabs and your engine preference stay the same.".into(),"Reload"),
            Panel::LeavePlay=>("Leave this game?".into(),"This closes the current page. Your game may lose unsaved progress.","Choose AFK in Profiles to keep the page loaded.".into(),"Close game"),
            Panel::ClearArchive=>("Clear imported data?".into(),"This clears imported links and history from the local archive.","Bookmarks in Library and saved tab groups will remain.".into(),"Clear"),
            Panel::Discard=>("Unload other tabs?".into(),"The URLs stay in the tab strip. Unsaved form changes and Servo navigation may be lost.","AFK games, paused games and Chromium tabs playing audio stay loaded.".into(),"Unload"),
            Panel::Remove(item)=>("Remove this link?".into(),"This removal will also be applied to your phone on the next sync.",item.url,"Remove"),
            Panel::DeleteSaved(i)=>("Delete saved group?".into(),"Your currently open tabs will stay open.",self.saved.get(i).map(|g|g.name.clone()).unwrap_or_default(),"Delete"),
            Panel::CloseGroup(g)=>("Close this group?".into(),"Its open tabs will be closed. Save the group first if you need it later.",g,"Close group"),
            Panel::Install(path)=>("Trust this extension?".into(),"An extension may read and change pages you visit. Only load code you trust.",path,"Load"),
            Panel::ResetKeys=>("Restore default shortcuts?".to_owned(),"This removes all custom keyboard shortcuts.","Your pinned tools and other settings will stay the same.".into(),"Restore"),
            Panel::RemoveSite(i)=>("Remove this shortcut?".into(),"This only removes the site from your home page.",self.prefs.sites.get(i).map(|s|s.title.clone()).unwrap_or_default(),"Remove"),
            Panel::RemoveExt(id)=>("Remove extension?".into(),"This removes it from Sable's Chromium profile.",self.extensions.iter().find(|e|e.id==id).map(|e|e.name.clone()).unwrap_or_default(),"Remove"),
            _=>return
        };
        let x = self.w / 2;
        let y = (self.h + HEADER) / 2 - 110;
        p.glass(bx(x - 310, y - 18, 620, 235), 20, CARD);
        p.text(bx(x - 288, y, 576, 48), &title, 24, true, self.fg(), true);
        p.text(
            bx(x - 296, y + 60, 592, 29),
            desc,
            14,
            false,
            0xaebdb6,
            true,
        );
        p.text(bx(x - 284, y + 93, 568, 30), &detail, 13, false, SOFT, true);
        self.btn(
            p,
            bx(x - 145, y + 144, 135, 43),
            "Cancel",
            Action::ExitPanel,
            0,
        );
        self.btn(p, bx(x + 10, y + 144, 135, 43), button, Action::Apply, 1);
    }
}

impl App {
    fn play_header(&mut self, p: &mut Canvas) {
        let w = self.w;
        let fg = self.fg();
        let resting = self.resting();
        let mode = self.player.as_ref().unwrap().mode;
        p.band(bx(0, 0, w + 2, 60), 0x191e2c, 0x060b10);
        p.fill(bx(0, 59, w + 2, 1), 0x2c3443);
        if self.isolated && self.sel != 0 {
            self.btn(
                p,
                bx(12, 11, 119, 38),
                "Close link",
                Action::CloseCurrent,
                2,
            );
        } else if self.isolated {
            p.icon("game", 22, 30, 0xcbbdff);
            p.text(bx(40, 10, 99, 40), "Isolated Play", 15, true, fg, false);
        } else {
            let back = bx(12, 11, 119, 38);
            let hot = self.target(back, Action::Play);
            p.glass(back, 12, if hot { HOT } else { self.field() });
            p.icon("back", back.x + 21, 30, MINT);
            p.text(bx(back.x + 39, 11, 77, 38), "Browser", 15, true, fg, false);
        }
        if !self.panel.shows_page() {
            self.icon_button(p, bx(w - 55, 10, 40, 40), "close", Action::ExitPanel, false);
            return;
        }
        if !resting {
            self.icon_button(p, bx(141, 10, 38, 40), "back", Action::Back, false);
            self.icon_button(p, bx(181, 10, 38, 40), "reload", Action::Reload, false);
            let a = bx(227, 10, w - 399, 40);
            let hot = self.target(a, Action::PlaceEdit(true));
            p.field(
                a,
                14,
                self.field(),
                hot || ((!self.home() || self.top_edit) && unsafe { GetFocus() } == self.edit),
            );
            p.icon("globe", a.x + 20, 30, SOFT);
            if self.home() && !self.top_edit {
                p.text(
                    bx(a.x + 38, a.y, a.w - 48, a.h),
                    "New game",
                    14,
                    false,
                    SOFT,
                    false,
                );
            }
            self.icon_button(p, bx(w - 48, 10, 38, 40), "full", Action::Full, false);
        } else {
            p.text(
                bx(158, 10, w - 359, 40),
                &host(&self.current().url),
                14,
                false,
                SOFT,
                false,
            );
            self.icon_button(p, bx(w - 48, 10, 38, 40), "house", Action::Home, false);
        }
        let choice = bx(w - 159, 11, 103, 38);
        let hover = self.target(choice, Action::Show(Panel::Profiles));
        p.glass(
            choice,
            13,
            if hover {
                HOT
            } else if resting {
                0x362a38
            } else {
                TINT
            },
        );
        p.text(
            bx(choice.x + 16, 11, 65, 38),
            mode.name(),
            14,
            true,
            if resting { PEACH } else { MINT },
            false,
        );
        p.icon("down", choice.x + 82, 30, fg);
    }
    fn profile_ui(&mut self, p: &mut Canvas) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        let mode = player.mode;
        let mute = player.options.mute;
        let auto = player.options.trigger.name();
        let full_start = player.options.fullscreen_on_start;
        let cpu = if self.game_job.is_some() {
            player.options.cpu.label()
        } else {
            "Unavailable"
        };
        let w = (self.w - 72).min(700);
        let x = (self.w - w) / 2;
        let y = (self.h / 2 - 187).clamp(64, 114);
        p.text(
            bx(x, y, w, 43),
            "Performance profiles",
            28,
            true,
            self.fg(),
            false,
        );
        if self.fullscreen.is_some() {
            self.btn(
                p,
                bx(x + w - 175, y + 2, 175, 39),
                "Back to game",
                Action::ExitPanel,
                2,
            );
        } else if self.current().live() && !self.resting() {
            self.btn(
                p,
                bx(x + w - 175, y + 2, 175, 39),
                "Full screen",
                Action::Full,
                2,
            );
        }
        let choices = [
            (
                Profile::Focus,
                "Focus",
                "Visible game, normal memory target and audio. No automatic tab suspension.",
            ),
            (
                Profile::Afk,
                "AFK",
                "Hide the game and request less memory. Sites may slow down or disconnect.",
            ),
            (
                Profile::Pause,
                "Pause",
                "Ask Chromium to suspend scripts and animation. Online games can disconnect.",
            ),
        ];
        for (n, (profile, name, detail)) in choices.into_iter().enumerate() {
            let a = bx(x, y + 58 + n as i32 * 70, w, 62);
            let active = mode == profile;
            let hover = self.target(a, Action::SetProfile(profile));
            p.glass(
                a,
                14,
                if active {
                    TINT
                } else if hover {
                    HOT
                } else {
                    CARD
                },
            );
            p.arc(
                (x + 26, a.cy()),
                8,
                0.,
                360.,
                if active { MINT } else { SOFT },
                1.5,
            );
            if active {
                p.circle((x + 26) as f32, a.cy() as f32, 4.5, MINT);
            }
            p.text(
                bx(x + 49, a.y + 7, w - 70, 23),
                name,
                16,
                true,
                if active { MINT } else { self.fg() },
                false,
            );
            p.text(
                bx(x + 49, a.y + 31, w - 66, 23),
                detail,
                13,
                false,
                0xbccac8,
                false,
            );
        }
        self.btn(
            p,
            bx(x, y + 280, w / 2 - 5, 43),
            if mute {
                "Mute in AFK    ·    On"
            } else {
                "Mute in AFK    ·    Off"
            },
            Action::AfkSound,
            if mute { 2 } else { 0 },
        );
        self.btn(
            p,
            bx(x + w / 2 + 5, y + 280, w / 2 - 5, 43),
            &format!("Auto AFK    ·    {auto}"),
            Action::AfkTrigger,
            0,
        );
        self.btn(
            p,
            bx(x, y + 331, if self.isolated { w / 2 - 5 } else { w }, 43),
            if full_start {
                "Start in full screen    ·    On"
            } else {
                "Start in full screen    ·    Off"
            },
            Action::AutoFull,
            if full_start { 2 } else { 0 },
        );
        if self.isolated {
            self.btn(
                p,
                bx(x + w / 2 + 5, y + 331, w / 2 - 5, 43),
                &format!("Game CPU limit    ·    {cpu}"),
                Action::GameCpu,
                2,
            );
        }
        p.text(
            bx(x, y + 382, w, 26),
            "Auto AFK returns to Focus when you come back. Manual choices stay in effect.",
            13,
            false,
            SOFT,
            true,
        );
        let hint = if self.isolated {
            "Auto CPU limit uses 75% in front, 25% in the background and 10% in AFK or Pause."
        } else {
            "Choose Browser to return to your tabs. Adjust shortcuts in the Tools menu."
        };
        p.text(bx(x, y + 408, w, 26), hint, 13, false, SOFT, true);
    }
    fn rest_ui(&mut self, p: &mut Canvas) {
        let Some(play) = self.player.as_ref() else {
            return;
        };
        let paused = play.mode == Profile::Pause;
        let sent = self.current().page.as_ref().is_some_and(|p| p.suspended);
        let w = (self.w - 80).min(610);
        let x = (self.w - w) / 2;
        let y = (self.h / 2 - 119).max(78);
        let status = if paused {
            if sent {
                "Game paused"
            } else {
                "Pausing game…"
            }
        } else {
            "AFK mode"
        };
        let message = if paused {
            "Resuming may require reconnecting to the game."
        } else if play.muted() {
            "The view is hidden and muted. The site controls game progress."
        } else {
            "The view is hidden. The site controls game progress."
        };
        p.glass(bx(x, y, w, 283), 24, 0x111a23);
        p.icon("game", self.w / 2, y + 42, 0xcbbdff);
        p.text(
            bx(x + 24, y + 65, w - 48, 50),
            status,
            31,
            true,
            self.fg(),
            true,
        );
        p.text(
            bx(x + 24, y + 122, w - 48, 28),
            &self.current().title,
            15,
            true,
            MINT,
            true,
        );
        p.text(
            bx(x + 15, y + 150, w - 30, 30),
            message,
            14,
            false,
            0xc5cfcd,
            true,
        );
        self.btn(
            p,
            bx(self.w / 2 - 161, y + 206, 150, 45),
            if self.isolated {
                "Profiles"
            } else {
                "Browse other tabs"
            },
            if self.isolated {
                Action::Show(Panel::Profiles)
            } else {
                Action::Play
            },
            0,
        );
        self.btn(
            p,
            bx(self.w / 2 + 2, y + 206, 159, 45),
            "Resume game",
            Action::SetProfile(Profile::Focus),
            1,
        );
    }
}
