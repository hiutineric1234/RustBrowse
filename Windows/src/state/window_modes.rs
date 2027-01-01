//! Enter and leave full-screen or borderless mode while preserving window placement.
use super::*;

impl App {
    pub(super) fn update_full_exit(&mut self) {
        if self.fullscreen.is_none() {
            return;
        }
        let show = !self.minimized && self.panel == Panel::Page;
        let mode = self.player.as_ref().map(|p| screen::PlayControls {
            mode: p.mode,
            afk: self.afk_available(),
        });
        if let Some(screen) = self.fullscreen.as_mut() {
            screen.update(self.hwnd, show, self.w, self.scale, mode, &self.prefs);
        }
    }
    pub(super) fn enter_screen(&mut self, borderless: bool) {
        if self.game.docked()
            || self.minimized
            || (self.resting() && !borderless)
            || !self.current().live()
            || self.fullscreen.is_some()
        {
            return;
        }
        if let Some(p) = &mut self.player {
            p.pending_full = false;
        }
        match screen::Screen::enter(self.hwnd, &self.current().url, borderless) {
            Ok(screen) => self.fullscreen = Some(screen),
            Err(_) => self.notice("Could not change the window mode."),
        }
        self.layout();
    }
    pub(super) fn set_full(&mut self, full: bool) {
        if full == self.fullscreen.is_some() {
            return;
        }
        if let Some(p) = &mut self.player {
            p.pending_full = false;
        }
        if full {
            self.enter_screen(false);
            return;
        } else if let Some(screen) = self.fullscreen.take() {
            screen.leave(self.hwnd);
            self.video = false;
        }
        self.layout();
    }
    pub(super) fn check_full_origin(&mut self) {
        if let Some(display) = self.fullscreen.as_ref() {
            if !self.current().live() || display.origin != screen::origin(&self.current().url) {
                self.set_full(false);
            }
        }
    }
    pub(super) fn toggle_window_mode(&mut self, borderless: bool) {
        self.set_panel(Panel::Page);
        if self.current().live() {
            let enter = self
                .fullscreen
                .as_ref()
                .is_none_or(|f| f.borderless != borderless);
            self.set_full(false);
            if enter {
                self.enter_screen(borderless);
            }
            self.focus_web();
        } else {
            self.notice("Open a page first.");
        }
    }
}
