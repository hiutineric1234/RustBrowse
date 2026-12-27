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
        let live = self.panel == Panel::Page && self.current().live() && !self.resting();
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
            let mid = self.w / 2;
            let y = self.home_y();
            let oled = self.prefs.oled;
            if !oled {
                p.glow(bx(mid - 750, y - 490, 1150, 820), 0x87216470);
                p.glow(bx(mid - 95, y - 210, 840, 770), 0x723d3676);
            }
            if self.panel == Panel::Page && self.home() {
                p.glow(
                    bx(mid - 363, y - 260, 532, 346),
                    if oled { 0x52226358 } else { 0x6230a887 },
                );
                p.glow(
                    bx(mid - 60, y - 196, 430, 348),
                    if oled { 0x5542346c } else { 0x6a775da1 },
                );
            } else if self.panel != Panel::Page || self.resting() {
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
            match self.panel.clone() {
                Panel::Page if self.resting() => self.rest_ui(&mut p),
                Panel::Page if self.home() => self.home_ui(&mut p),
                Panel::Profiles => self.profile_ui(&mut p),
                Panel::Page => self.wait_ui(&mut p),
                Panel::Groups(saved) => self.group_ui(&mut p, saved),
                Panel::Archive => self.archive_ui(&mut p),
                Panel::Preview => self.preview_ui(&mut p),
                Panel::Library(tabs) => self.library_ui(&mut p, tabs),
                Panel::Sync => self.sync_ui(&mut p),
                Panel::Engines => self.engines_ui(&mut p),
                Panel::Settings => self.settings_ui(&mut p),
                Panel::Extensions => self.extensions_ui(&mut p),
                other => self.confirm_ui(&mut p, other),
            }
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
        p.fill(bx(140, 15, 1, 18), STROKE);
        let play_width = if w >= 920 { 87 } else { 43 };
        let available = w - 146 - 371 - 44 - play_width;
        let indices = self.group_tabs();
        let total = indices.len();
        let current = indices.iter().position(|i| *i == self.sel).unwrap_or(0);
        let slots = (available / 110).max(1) as usize;
        self.first = self.first.min(total.saturating_sub(slots)).min(current);
        if current >= self.first + slots {
            self.first = current + 1 - slots;
        }
        let count = total.min(slots);
        let width = (available / count.max(1) as i32).min(208);
        let mut x = 148;
        for &i in indices.iter().skip(self.first).take(slots) {
            let a = bx(x, 7, width - 4, 34);
            let hot = self.target(a, Action::Select(i));
            let close = bx(x + width - 34, 12, 24, 24);
            let active = i == self.sel;
            if active || hot {
                p.glass(a, 10, if active { self.field() } else { 0x161e1b });
            }
            let t = &self.tabs[i];
            let ink = if active { fg } else { SOFT };
            if t.url.is_empty() {
                p.logo(
                    a.x + 17,
                    24,
                    7,
                    if active { self.field() } else { base },
                    MINT,
                );
            } else if t.ticket == 0 || t.page.as_ref().is_some_and(|e| e.suspended) {
                p.icon("pause", a.x + 17, 24, SUB);
            } else {
                p.circle(
                    (a.x + 16) as f32,
                    24.,
                    4.,
                    if t.engine == Some(Engine::Servo) {
                        MINT
                    } else {
                        0x94b1ed
                    },
                );
            }
            p.text(
                bx(x + 31, 7, width - 69, 34),
                &t.title,
                13,
                active,
                ink,
                false,
            );
            let hovered = self.target(close, Action::Close(i));
            if hovered {
                p.glass(close, 7, HOT);
            }
            p.icon(
                "close",
                close.mid(),
                close.cy(),
                if hovered { fg } else { SOFT },
            );
            x += width;
        }
        self.icon_button(p, bx(x + 1, 8, 30, 32), "new", Action::New, false);
        if total > slots {
            let r = bx(w - 409 - play_width, 8, 36, 32);
            if self.target(r, Action::Cycle(true)) {
                p.glass(r, 9, HOT);
            }
            p.text(
                r,
                &format!("{}/{}", current + 1, total),
                12,
                false,
                SOFT,
                true,
            );
        }
        let play = bx(w - 365 - play_width, 8, play_width - 7, 32);
        let hover = self.target(play, Action::Play);
        p.glass(play, 10, if hover { 0x403956 } else { 0x25203c });
        p.icon("game", play.x + 18, 24, 0xd0c6ff);
        if play_width > 60 {
            p.text(
                bx(play.x + 36, 8, 43, 32),
                "Play",
                13,
                true,
                0xe4deff,
                false,
            );
        }
        let engine = bx(w - 365, 8, 126, 32);
        let ehot = self.target(engine, Action::Show(Panel::Engines));
        let is_lite = self.prefs.mode == Mode::Lite;
        let name = if is_lite {
            "Servo · Off"
        } else {
            self.prefs.mode.label()
        };
        p.glass(
            engine,
            10,
            if ehot || self.panel == Panel::Engines {
                HOT
            } else {
                self.field()
            },
        );
        p.circle(
            (engine.x + 15) as f32,
            24.,
            3.5,
            if is_lite {
                MINT
            } else if self.prefs.mode == Mode::Auto {
                PEACH
            } else {
                0x94b1ed
            },
        );
        p.text(bx(engine.x + 26, 8, 79, 32), name, 13, true, fg, false);
        p.icon("down", engine.x + 110, 24, SOFT);
        let oled = bx(w - 230, 8, 82, 32);
        let hover = self.target(oled, Action::ToggleOled);
        let b = if hover {
            HOT
        } else if self.prefs.oled {
            TINT
        } else {
            self.field()
        };
        let ink = if self.prefs.oled { MINT } else { SOFT };
        p.glass(oled, 10, b);
        p.logo(oled.x + 17, 24, 7, b, ink);
        p.text(bx(oled.x + 31, 8, 48, 32), "OLED", 13, true, ink, false);
        let sync = bx(w - 140, 8, 82, 32);
        if self.target(sync, Action::Sync) || self.panel == Panel::Sync {
            p.glass(sync, 10, HOT);
        }
        p.icon("sync", sync.x + 17, 24, SOFT);
        p.text(bx(sync.x + 32, 8, 48, 32), "Sync", 14, true, fg, false);
        self.icon_button(
            p,
            bx(w - 48, 7, 36, 34),
            "more",
            Action::Show(Panel::Settings),
            false,
        );
        if self.in_servo() && self.panel == Panel::Page {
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
        if self.panel != Panel::Page {
            self.icon_button(p, bx(12, TOP + 6, 36, 36), "back", Action::ExitPanel, false);
            p.text(
                bx(58, TOP + 5, w - 162, 38),
                "Back to browser",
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
        let active = unsafe { GetFocus() } == self.edit && !self.home();
        let hover = self.target(rect, Action::Focus);
        p.field(rect, 13, self.field(), active || hover);
        if self.home() {
            p.logo(rect.x + 20, 72, 8, self.field(), MINT);
            p.text(
                bx(rect.x + 39, rect.y, rect.w - 70, rect.h),
                "Sable  /  New tab",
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
        } else {
            self.icon_button(
                p,
                bx(w - 87, TOP + 6, 36, 36),
                "send",
                Action::Show(Panel::Library(true)),
                false,
            );
        }
        self.icon_button(
            p,
            bx(w - 48, TOP + 6, 36, 36),
            "library",
            Action::Show(Panel::Library(false)),
            false,
        );
    }
    fn home_ui(&mut self, p: &mut Canvas) {
        let x = self.w / 2;
        let y = self.home_y();
        let fg = self.fg();
        if self.h > 574 {
            p.orbit(x, y - 101, self.bg());
        } else {
            p.logo(x, y - 68, 26, self.bg(), MINT);
        }
        p.text(
            bx(x - 200, y - 37, 400, 65),
            if self.player.is_some() {
                "Sable Play"
            } else {
                "Sable"
            },
            46,
            true,
            fg,
            true,
        );
        let a = self.address_rect();
        let focus = unsafe { GetFocus() } == self.edit;
        let hot = self.target(a, Action::Focus);
        p.field(a, 18, self.field(), focus || hot);
        p.icon("search", a.x + 25, a.cy(), MINT);
        let go = bx(a.x + a.w - 47, a.y + 9, 38, 38);
        let hot = self.target(go, Action::Submit);
        p.glass(go, 12, if hot { MINT } else { 0x223e32 });
        p.icon("enter", go.mid(), go.cy(), if hot { DEEP } else { MINT });
        if self.player.is_some() {
            p.text(
                bx(x - 330, y + 111, 660, 40),
                "A separate Chromium profile for one game. Your regular tabs stay in Sable.",
                15,
                false,
                SOFT,
                true,
            );
            self.btn(
                p,
                bx(x - 103, y + 169, 206, 43),
                "Performance profiles",
                Action::Play,
                2,
            );
            return;
        }
        let sites = [
            ("YouTube", "https://www.youtube.com/", 0xf29a91),
            ("Wikipedia", "https://en.wikipedia.org/", 0xd2d5dd),
            ("GitHub", "https://github.com/", 0xcbade3),
            ("ChatGPT", "https://chatgpt.com/", MINT),
        ];
        for (n, (title, url, accent)) in sites.iter().enumerate() {
            let r = bx(x - 246 + 125 * n as i32, y + 122, 116, 44);
            let hover = self.target(r, Action::Go(url.to_string()));
            let c = if hover {
                HOT
            } else if self.prefs.oled {
                0x0d141a
            } else {
                0x1f2b38
            };
            p.glass(r, 14, c);
            let px = r.x + 21;
            let py = r.cy();
            let tile = bx(px - 15, py - 15, 30, 30);
            let base = match n {
                0 => 0x2b191b,
                1 => 0x1c2125,
                2 => 0x241c2c,
                _ => 0x13251f,
            };
            p.glass(tile, 10, base);
            if n == 0 {
                p.rounded(bx(px - 9, py - 6, 18, 12), 4, *accent);
                for j in -3i32..=3 {
                    p.fill(bx(px - 2, py + j, 7 - j.abs() * 2, 1), base);
                }
            } else if n == 3 {
                for i in 0..6 {
                    let t = i as f32 * std::f32::consts::PI / 3.;
                    p.arc(
                        px + (5. * t.cos()).round() as i32,
                        py + (5. * t.sin()).round() as i32,
                        4,
                        0.,
                        360.,
                        MINT,
                        1.,
                    );
                }
            } else {
                p.text(
                    tile,
                    if n == 1 { "W" } else { "GH" },
                    if n == 1 { 17 } else { 12 },
                    true,
                    *accent,
                    true,
                );
            }
            p.text(
                bx(r.x + 45, r.y, 71, r.h),
                title,
                14,
                false,
                if hover { fg } else { 0xb1bdb8 },
                false,
            );
        }
        let buttons = [
            ("library", "Bookmarks", Action::Show(Panel::Library(false))),
            ("send", "Shared tabs", Action::Show(Panel::Library(true))),
        ];
        for (n, (icon, title, action)) in buttons.into_iter().enumerate() {
            let r = bx(x - 138 + n as i32 * 144, y + 194, 132, 36);
            let hover = self.target(r, action);
            if hover {
                p.glass(r, 10, self.field());
            }
            let ink = if hover { fg } else { SOFT };
            p.icon(icon, r.x + 17, r.cy(), ink);
            p.text(bx(r.x + 34, r.y, 95, r.h), title, 14, false, ink, false);
        }
        if y + 280 < self.h {
            let live = self.tabs.iter().filter(|t| t.live()).count();
            let line = if live == 0 && self.chromium_pids.is_empty() {
                "Engines idle".to_owned()
            } else {
                format!("{live} live tab{}", if live == 1 { "" } else { "s" })
            };
            p.circle(
                26.,
                (self.h - 25) as f32,
                3.,
                if live == 0 { 0x638872 } else { PEACH },
            );
            p.text(bx(39, self.h - 44, 180, 38), &line, 12, false, SUB, false);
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
        let x = self.w / 2;
        let y = (self.h + HEADER) / 2;
        let engine = self.current().engine.unwrap_or(Engine::Chromium).label();
        p.logo(x, y - 76, 26, self.bg(), MINT);
        if let Some(e) = self.current().error.clone() {
            p.text(
                bx(30, y - 35, self.w - 60, 36),
                &format!("{engine} couldn't open this page"),
                22,
                true,
                self.fg(),
                true,
            );
            p.text(bx(30, y + 6, self.w - 60, 34), &e, 14, false, SOFT, true);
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
                bx(24, y - 16, self.w - 48, 40),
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
            "Choose file…",
            Action::ChooseFile,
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
                "Choose bookmarks HTML, a Chromium Bookmarks file or a Sable Transfer JSON file.",
                14,
                false,
                SOFT,
                true,
            );
            p.text(bx(x,top+75,w,25),"For tabs and history, load the Sable Transfer folder in your old browser as an extension.",14,false,SOFT,true);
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
            "Nothing opens automatically. Unsupported links and duplicates are skipped.",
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
                    "Use the bookmark icon or Ctrl+D to save a page."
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
                Action::Remove(i),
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
                "Chromium by default. Consider Servo for public articles when memory allows.",
            ),
            (
                Mode::Chromium,
                "On  ·  Chromium only",
                "Use Microsoft Edge WebView2 for all web pages.",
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
                x + 24,
                a.cy(),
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
        if !self.home() {
            let key = host(&self.current().url);
            let decision = self.decision(&self.current().url, Mode::Auto);
            let active_auto = self.prefs.mode == Mode::Auto && self.current().engine.is_some();
            let why = if active_auto && !self.current().why.is_empty() {
                self.current().why
            } else {
                decision.reason
            };
            let engine = if active_auto {
                self.current().engine.unwrap()
            } else {
                decision.engine
            };
            p.text(
                bx(x, y + 271, w, 24),
                &format!("Auto  ·  {}   /   {}", key, engine.label()),
                14,
                true,
                self.fg(),
                false,
            );
            p.text(bx(x, y + 295, w, 21), why, 13, false, SOFT, false);
            let rule = self.prefs.rules.get(&host(&self.current().url)).copied();
            let reset = if self.prefs.prefer_chromium.contains(&key)
                || self.prefs.imported_sites.contains(&key)
                || rule.is_some()
            {
                "Reset site"
            } else {
                "Default"
            };
            for (i, (label, to)) in [
                (reset, None),
                ("Servo", Some(Engine::Servo)),
                ("Chromium", Some(Engine::Chromium)),
            ]
            .into_iter()
            .enumerate()
            {
                self.btn(
                    p,
                    bx(x + (w / 3 + 3) * i as i32, y + 324, w / 3 - 6, 38),
                    label,
                    Action::Site(to),
                    if rule == to { 2 } else { 0 },
                );
            }
        } else {
            p.text(
                bx(x, y + 274, w, 50),
                "Open a website to remember an engine for that site in Auto.",
                14,
                false,
                SOFT,
                true,
            );
        }
    }
    fn starting_label(&self) -> bool {
        self.tabs
            .iter()
            .any(|t| t.engine == Some(Engine::Chromium) && t.loading && t.page.is_none())
    }
    fn settings_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Browser");
        let live = self.tabs.iter().filter(|t| t.live()).count();
        p.text(
            bx(x + w - 218, y + 8, 218, 36),
            &format!("{} tabs    /    {live} loaded", self.tabs.len()),
            14,
            false,
            SOFT,
            true,
        );
        let items = [
            ("Tab groups", "Ctrl + G", Action::Show(Panel::Groups(false))),
            ("Bookmarks", "Ctrl + B", Action::Show(Panel::Library(false))),
            (
                "Shared tabs",
                "Send a link",
                Action::Show(Panel::Library(true)),
            ),
            ("Extensions", "Chromium", Action::Show(Panel::Extensions)),
            ("Full screen", "F11", Action::Full),
            (
                "Choose engine",
                "Ctrl + Shift + M",
                Action::Show(Panel::Engines),
            ),
            (
                "Memory saver",
                if self.prefs.saver {
                    "On  ·  45s"
                } else {
                    "Off"
                },
                Action::ToggleSaver,
            ),
            ("Unload other tabs", "Keep links", Action::Unload),
            ("Sync phone", "Ctrl + Shift + S", Action::Sync),
            (
                "OLED mode",
                if self.prefs.oled { "On" } else { "Off" },
                Action::ToggleOled,
            ),
            (
                "Import browser data",
                "Ctrl + Shift + B",
                Action::Archive(0),
            ),
            ("Imported history", "Ctrl + H", Action::Archive(4)),
        ];
        for (i, (s, txt, a)) in items.into_iter().enumerate() {
            let r = bx(
                x + (i % 2) as i32 * (w / 2 + 5),
                y + 62 + i as i32 / 2 * 49,
                w / 2 - 6,
                43,
            );
            let hit = self.target(r, a);
            p.glass(r, 10, if hit { HOT } else { CARD });
            p.text(
                bx(r.x + 15, r.y, r.w - 150, r.h),
                s,
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(r.x + r.w - 141, r.y, 110, r.h),
                txt,
                13,
                false,
                if hit { MINT } else { SOFT },
                true,
            );
            p.icon("next", r.x + r.w - 18, r.cy(), SUB);
        }
        if self.h - y > 404 {
            p.text(bx(x,y+364,w,33),"Tabs and groups reopen automatically on this PC. Sync shares only bookmarks and shared links.",13,false,SOFT,false);
        }
    }
    fn extensions_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Extensions");
        if !self.tabs.iter().any(|t| t.page.is_some()) {
            self.empty(
                p,
                y + 48,
                "Open a Chromium page first",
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
        p.text(bx(x,y+56,w,34),"Only load trusted local folders. WebView2 has no Chrome Web Store or extension toolbar popups.",14,false,SOFT,false);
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
            self.btn(
                p,
                bx(x + w - 249, a.y + 8, 108, 37),
                if active { "Disable" } else { "Enable" },
                Action::ChangeExt(i),
                if active { 2 } else { 0 },
            );
            self.btn(
                p,
                bx(x + w - 127, a.y + 8, 115, 37),
                "Remove",
                Action::Show(Panel::RemoveExt(i)),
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
            Panel::Confirm(m)=>(format!("Switch to {}?",m.label()),"Pages using a different engine will reload. Unsaved form changes may be lost.","Other tabs keep their last saved URL and reload when selected.".into(),"Switch"),
            Panel::ConfirmSite(which)=>("Change this site’s engine?".into(),"This switches to Auto. Affected pages reload and unsaved changes may be lost.",format!("{}  ·  {}",host(&self.current().url),which.map(|e|e.label()).unwrap_or("Default")),"Apply"),
            Panel::LaunchPlay=>("Move this page to Play?".into(),"Play uses a separate login and unloads this tab. Unsaved progress may be lost.",format!("Only the URL is transferred   ·   {}",host(&self.current().url)),"Open Play"),
            Panel::LeavePlay=>("Leave this game?".into(),"This closes the current page. Your game may lose unsaved progress.","Choose AFK in Profiles to keep the page loaded.".into(),"Close game"),
            Panel::ClearArchive=>("Clear imported data?".into(),"This clears local imported links, history and their Auto engine hints.","Bookmarks in Library and saved tab groups will remain.".into(),"Clear"),
            Panel::Discard=>("Unload other tabs?".into(),"The URLs stay in the tab strip. Unsaved form changes and Servo navigation may be lost.","Chromium tabs playing audio will stay loaded.".into(),"Unload"),
            Panel::Remove(_)=>("Remove this link?".into(),"This removal will also be applied to your phone on the next sync.",String::new(),"Remove"),
            Panel::DeleteSaved(i)=>("Delete saved group?".into(),"Your currently open tabs will stay open.",self.saved.get(i).map(|g|g.name.clone()).unwrap_or_default(),"Delete"),
            Panel::CloseGroup(g)=>("Close this group?".into(),"Its open tabs will be closed. Save the group first if you need it later.",g,"Close group"),
            Panel::Install(path)=>("Trust this extension?".into(),"An extension may read and change pages you visit. Only load code you trust.",path,"Load"),
            Panel::RemoveExt(i)=>("Remove extension?".into(),"This removes it from Sable's Chromium profile.",self.extensions.get(i).map(|e|e.name.clone()).unwrap_or_default(),"Remove"),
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
        p.icon("game", 27, 30, 0xcbbdff);
        p.text(bx(49, 10, 90, 40), "Sable Play", 16, true, fg, false);
        if self.panel != Panel::Page {
            self.icon_button(p, bx(w - 55, 10, 40, 40), "close", Action::ExitPanel, false);
            return;
        }
        if !resting {
            self.icon_button(p, bx(141, 10, 38, 40), "back", Action::Back, false);
            self.icon_button(p, bx(181, 10, 38, 40), "reload", Action::Reload, false);
            let a = bx(227, 10, w - 399, 40);
            let hot = self.target(a, Action::Focus);
            p.field(
                a,
                14,
                self.field(),
                hot || (!self.home() && unsafe { GetFocus() } == self.edit),
            );
            p.icon("globe", a.x + 20, 30, SOFT);
            if self.home() {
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
        let hover = self.target(choice, Action::Play);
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
        if self.current().live() && !self.resting() {
            self.btn(
                p,
                bx(x + w - 175, y + 2, 175, 39),
                "Full screen    F11",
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
                x + 26,
                a.cy(),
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
            bx(x, y + 331, w, 43),
            if full_start {
                "Start games in full screen    ·    On"
            } else {
                "Start games in full screen    ·    Off"
            },
            Action::AutoFull,
            if full_start { 2 } else { 0 },
        );
        p.text(
            bx(x, y + 382, w, 26),
            "Auto AFK returns to Focus when you come back. Manual choices stay in effect.",
            13,
            false,
            SOFT,
            true,
        );
        p.text(bx(x,y+408,w,26),"Ctrl + Shift + A    Toggle AFK       /       Esc    Exit full screen       /       Ctrl + T    New game",13,false,SOFT,true);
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
            "Profiles",
            Action::Play,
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
