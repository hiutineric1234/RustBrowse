//! Dispatch paints for the main browser window. Feature views own their
//! layout and use the shared controls to register the same typed actions.
mod canvas;
mod confirmation;
mod controls;
mod dock;
mod engines;
mod extensions;
mod finder;
mod floating;
mod header;
mod home;
mod identity;
mod imports;
mod library;
mod menu;
mod organizer;
mod panes;
mod play;
mod preferences;
mod profiles;
mod rail;
mod suggest;
mod tab_actions;
mod timer;
mod toolbar;
mod usage;
use crate::player::Profile;
use crate::{
    model::{host, Engine, Mode},
    paint::{bx, Area, Art, Canvas},
    state::HEADER,
    Action, App, Panel,
};
use windows::Win32::{
    Foundation::RECT, Graphics::Gdi::HDC, UI::Input::KeyboardAndMouse::GetFocus,
    UI::WindowsAndMessaging::GetClientRect,
};

const PEACH: u32 = 0xe5ba92;

impl App {
    pub fn paint(&mut self, dc: HDC, damage: RECT) {
        if self.paint_indicator(dc, damage) || self.paint_clock_tick(dc, damage) {
            return;
        }
        if self.minimized {
            self.begin_selection_paint();
            self.end_selection_paint();
            self.hits.clear();
            return;
        }
        let live =
            self.splitting() || self.panel.shows_page() && self.current().live() && !self.resting();
        let mut bounds = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut bounds);
        }
        let top = (HEADER as f32 * self.scale).round() as i32;
        if damage.top >= 0
            && damage.bottom <= top
            && bounds.right > 0
            && top > 0
            && self.fullscreen.is_none()
            && self.player.is_none()
            && !self.hits.is_empty()
        {
            // A moving light never needs a home-page, tab rail or split redraw.
            // Layout changes invalidate the full client. Preserve all its hits.
            let saved = self.hits.len();
            let mut p = Canvas::new(dc, bounds.right, top, self.scale)
                .with_appearance(self.prefs.large_text, self.colors);
            self.header_ui(&mut p);
            self.hits.truncate(saved);
            return;
        }
        self.begin_selection_paint();
        self.hits.clear();
        let height = if live {
            (self.header() as f32 * self.scale).round() as i32
        } else {
            bounds.bottom
        };
        if height <= 0 || bounds.right <= 0 {
            self.end_selection_paint();
            return;
        }
        let mut p = Canvas::new(dc, bounds.right, height, self.scale)
            .with_appearance(self.prefs.large_text, self.colors);
        p.fill(bx(0, 0, self.w + 2, self.h + 2), self.bg());
        let home_art = !live
            && self.home()
            && !self.private
            && self.player.is_none()
            && (self.panel == Panel::Page || self.panel.floating());
        if !home_art {
            self.glass.forget(Art::Home);
        }
        if !live && !home_art && self.panel != Panel::Sync {
            let mid = (self.w + self.rail_width()) / 2;
            let y = self.home_y();
            p.backdrop(
                bx(
                    self.rail_width(),
                    self.header(),
                    self.w - self.rail_width(),
                    self.h - self.header(),
                ),
                mid,
                y,
            );
        }
        if self.fullscreen.is_none() {
            if self.game.docked() {
                self.dock_header(&mut p);
            } else if self.player.is_some() {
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
                Panel::AfkTimer(draft) => {
                    let area = bx(0, self.header(), self.w, self.h - self.header());
                    self.timer_ui(&mut p, area, draft, false);
                }
                Panel::Page if self.resting() => {
                    if let Some(timer) = self.player.as_ref().and_then(|p| p.countdown) {
                        self.countdown_ui(&mut p, timer);
                    } else if self.game.docked() {
                        self.dock_body(&mut p);
                    } else {
                        self.rest_ui(&mut p);
                    }
                }
                _ if self.game.docked() => self.dock_body(&mut p),
                Panel::Page if self.home() => self.home_ui(&mut p),
                Panel::Page => self.wait_ui(&mut p),
                Panel::Import => self.import_ui(&mut p),
                Panel::Sources => self.sources_ui(&mut p),
                Panel::Reading => self.reading_ui(&mut p),
                Panel::Archive => self.archive_ui(&mut p),
                Panel::Preview => self.preview_ui(&mut p),
                Panel::Library(tabs) => self.library_ui(&mut p, tabs),
                Panel::Sync => self.sync_ui(&mut p),

                Panel::Extensions => self.extensions_ui(&mut p),
                Panel::Search => self.search_ui(&mut p),
                Panel::Sites => self.sites_ui(&mut p),
                Panel::SiteAddress(_) | Panel::SiteName(..) => self.site_form_ui(&mut p),
                other => self.confirm_ui(&mut p, other),
            }
        }
        if self.rail_width() > 0 && !live {
            self.rail_ui(&mut p);
        }
        if !live && !self.panel.floating() && self.toast.is_some() {
            let width = self.notice_width(self.w);
            self.notice_ui(&mut p, bx((self.w - width) / 2, self.h - 56, width, 42));
        }
        // Paint only two narrow strips around a live renderer. No full-window
        // back buffer is needed for tab hover, title updates or scrolling.
        if live && self.rail_width() > 0 {
            drop(p);
            let wd = (self.rail_width() as f32 * self.scale).round() as i32;
            let mut tabs = Canvas::new(dc, wd, bounds.bottom, self.scale)
                .with_appearance(self.prefs.large_text, self.colors);
            tabs.below(self.header());
            self.rail_ui(&mut tabs);
        }
        if let Some(plan) = self.split_plan() {
            if self.on_canvas() {
                self.paint_canvas(dc, plan);
            } else {
                self.paint_split(dc, plan);
            }
        }
        self.end_selection_paint();
    }
    fn wait_ui(&mut self, p: &mut Canvas) {
        let left = self.rail_width();
        let x = (self.w + left) / 2;
        let y = (self.h + HEADER) / 2;
        let engine = self.current().engine.unwrap_or(Engine::Chromium).label();
        p.logo(x, y - 76, 26, self.bg(), self.colors.accent);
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
                self.colors.muted,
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
}
