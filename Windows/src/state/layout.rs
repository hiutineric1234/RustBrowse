//! Geometry and visibility of the browser chrome, native editor and live pages.
mod editor;
mod views;
use super::*;
use crate::paint::ToPixels;

impl App {
    pub(crate) fn compact_dock(&self) -> bool {
        self.game.docked() && (self.w < 280 || self.h < 148)
    }

    pub fn header(&self) -> i32 {
        if self.fullscreen.is_some() {
            0
        } else if self.compact_dock() {
            (self.h - 1).clamp(1, 36)
        } else if self.game.docked() {
            bar::DockBar::for_app(self).height
        } else if self.player.is_some() {
            60
        } else {
            HEADER
        }
    }
    pub fn address_rect(&self) -> Area {
        if self.game.docked() {
            return bar::DockBar::for_app(self).address;
        }
        if self.player.is_some() && (!self.home() || self.top_edit) {
            return self.play_address();
        }
        if self.home() && !self.top_edit && !self.splitting() {
            self.search_rect()
        } else {
            bar::Bar::for_app(self).address
        }
    }
    pub(crate) fn play_usage_width(&self) -> i32 {
        if self.prefs.tool_names && self.w >= 830 {
            132
        } else {
            40
        }
    }
    pub(crate) fn play_address(&self) -> Area {
        bx(227, 10, self.w - 484 - self.play_usage_width(), 40)
    }
    pub fn search_rect(&self) -> Area {
        if self.home() {
            let w = (self.w - self.rail_width() - 70).min(646);
            let c = self.home_y();
            bx((self.w + self.rail_width() - w) / 2, c + 39, w, 56)
        } else {
            bar::Bar::for_app(self).address
        }
    }
    pub fn home_y(&self) -> i32 {
        let bottom = self.home_bottom();
        let y = HEADER + ((bottom - HEADER) * 42 / 100).max(146);
        if self.canvas_start() {
            y.min((bottom - 236).max(HEADER + 112))
        } else {
            y
        }
    }
    pub fn bounds(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        r.left = (self.rail_width() as f32 * self.scale).round() as i32;
        r.top = (self.header() as f32 * self.scale).round() as i32;
        if self.fullscreen.as_ref().is_some_and(|s| s.borderless) {
            let edge = screen::grip(self.scale);
            r.left = edge;
            r.top = edge;
            r.right -= edge;
            r.bottom -= edge;
        }
        r
    }
    fn measure_client(&mut self) -> bool {
        unsafe {
            let mut r = RECT::default();
            if GetClientRect(self.hwnd, &mut r).is_err() {
                return false;
            }
            self.minimized =
                self.game.hidden() || IsIconic(self.hwnd).as_bool() || r.right < 1 || r.bottom < 1;
            if r.right > 0 && r.bottom > 0 && !IsIconic(self.hwnd).as_bool() {
                self.scale = (GetDpiForWindow(self.hwnd) as f32 / 96.).max(1.);
                self.w = (r.right as f32 / self.scale).round() as i32;
                self.h = (r.bottom as f32 / self.scale).round() as i32;
            }
            if self.minimized {
                self.close_addresses();
                self.cancel_rail_drag();
                self.reset_shine();
                self.glass.clear();
            }
        }
        true
    }

    pub fn layout(&mut self) {
        if !self.measure_client() {
            return;
        }
        self.update_playback(Instant::now());
        self.apply_game_budget();
        self.trim_splits();
        let was_visible = self.canvas.strip.slots;
        self.reconcile_canvas();
        if was_visible > 0
            && self.on_canvas()
            && !self.minimized
            && self.canvas.strip.slots > was_visible
        {
            self.restore_visible_panes();
        }
        let split = self.split_plan();
        let show = !self.minimized && self.panel.shows_page() && !self.resting();
        self.position_editor(show);
        let failed = self.position_views(split.as_ref(), show);
        self.finish_canvas_focus();
        self.update_display_request();
        self.place_game(split.as_ref(), show);
        self.position_popup();
        self.update_full_exit();
        if failed.pause {
            if let Some(p) = self.player.as_mut() {
                p.manual(Profile::Focus);
            }
            self.notice("Pause unavailable. Returned to Focus.");
            self.layout();
            return;
        } else if failed.mute {
            self.notice("This runtime could not change page audio.");
        }
        self.refresh();
    }
    pub fn apply_theme(&mut self) {
        self.reset_shine();
        self.glass.clear();
        self.colors =
            self.windual
                .refresh(self.hwnd, appearance::Trigger::Refresh, self.prefs.oled);
        self.update_native_colors();
        for t in &self.tabs {
            if let Some(p) = &t.page {
                p.appearance(self.prefs.oled);
            }
        }
    }
}
