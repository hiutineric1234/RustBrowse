//! Inline Play retains the tab and its WebView. Isolated Play launches a
//! separate profile. Audio adjustments follow the requesting document.
use super::*;

impl App {
    pub(super) fn apply_game_budget(&mut self) {
        let (Some(job), Some(player)) = (&mut self.game_job, &self.player) else {
            return;
        };
        let limit = player
            .options
            .cpu
            .limit(player.mode, self.active && !self.minimized);
        if job.apply(limit).is_err() {
            self.game_job = None;
            self.notice("Windows could not apply the game CPU limit.");
        }
    }

    pub(super) fn set_profile(&mut self, profile: Profile) {
        if self.current().page.is_none() && profile != Profile::Focus {
            self.notice("Load a game first.");
            return;
        }
        if let Some(player) = self.player.as_mut() {
            player.manual(profile);
            if self.fullscreen.as_ref().is_some_and(|s| !s.borderless) && profile != Profile::Focus
            {
                self.set_full(false);
            }
            self.set_panel(Panel::Page);
            if profile == Profile::Focus {
                if let Some(s) = self.fullscreen.as_mut() {
                    s.hide_controls();
                }
                self.focus_web();
            }
        }
    }
    // In-window Play reuses the tab's existing WebView, profile, history and page state.
    // An explicit switch from Servo is the only case that needs to reload the URL.
    pub(super) fn enter_play(&mut self, reload_servo: bool) {
        if self.prefs.mode == Mode::Lite {
            self.set_panel(Panel::Engines);
            self.notice("Play needs Chromium. Choose On or Auto, then select Play.");
            return;
        }
        if self.current().engine == Some(Engine::Servo) && !reload_servo {
            self.set_panel(Panel::ReloadForPlay);
            return;
        }
        let mut player = Player::new(&self.base);
        let full = player.options.fullscreen_on_start;
        player.pending_full = full && self.current().loading;
        self.player = Some(player);
        if reload_servo {
            self.tabs[self.sel].off();
            self.load(self.current().url.clone());
            return;
        }
        self.set_panel(Panel::Page);
        self.update_address();
        if self.home() {
            self.focus_edit();
        } else {
            if full && !self.current().loading {
                self.set_full(true);
            }
            self.focus_web();
        }
    }
    pub(super) fn back_to_browser(&mut self, new_tab: bool) {
        if self.isolated {
            return;
        }
        self.set_full(false);
        let Some(player) = self.player.take() else {
            return;
        };
        if player.mode != Profile::Focus && self.current().page.is_some() {
            // Keep the exact game view hidden. Normal memory saver must not
            // turn an explicitly non-suspending AFK game into a paused game.
            self.tabs[self.sel].parked = Some(player.mode);
            if !new_tab {
                let next = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| {
                        t.parked.is_none()
                            && t.group == self.current().group
                            && t.space == self.current().space
                            && (t.live() || t.url.is_empty())
                    })
                    .min_by_key(|(i, _)| i.abs_diff(self.sel))
                    .map(|(i, _)| i);
                if let Some(i) = next {
                    self.select(i);
                    return;
                }
            }
            self.new_tab();
            return;
        }
        if new_tab {
            self.new_tab();
        } else {
            self.set_panel(Panel::Page);
            self.update_address();
            if self.home() {
                self.focus_edit();
            } else {
                self.focus_web();
            }
        }
    }
    pub(super) fn open_isolated_player(&mut self) {
        if !self.home() && (!web(&self.current().url) || sensitive(&self.current().url)) {
            self.set_panel(Panel::Page);
            self.notice("Open the game's regular address before moving it to Isolated Play.");
            return;
        }
        match player::launch(&self.current().url) {
            Ok(true) if !self.home() => {
                // Keep a lazy tab in the main session. Do not run the same game twice.
                self.tabs[self.sel].off();
                self.new_tab();
                self.notice("Opened in Sable Play. The original tab is unloaded.");
            }
            Ok(true) => self.set_panel(Panel::Page),
            Ok(false) => self.notice("Play is already open. Your game is still running."),
            Err(e) => self.notice(format!("Could not open Play. {e}")),
        }
    }
    pub(super) fn sound(&mut self, c: music::Control) {
        if self.panel == Panel::Music {
            if let Err(e) = self.music.command(self.hwnd, c) {
                self.notice(e);
            }
        } else if self.panel == Panel::Volume {
            let t = &mut self.tabs[self.sel];
            let Some(page) = t.page.as_ref() else {
                self.notice("Open a video in Chromium first.");
                return;
            };
            let current = t.volume.level;
            t.volume.change(c);
            if current != t.volume.level || matches!(c, music::Control::Level(_)) {
                t.boost_id = (t.boost_id & !1).wrapping_add(2);
                t.retry_volume = None;
                if page
                    .volume(self.hwnd, t.ticket, t.boost_id, t.volume.level)
                    .is_err()
                {
                    t.volume.level = t.applied;
                    self.notice("Could not adjust this page.");
                }
            }
        }
        self.refresh();
    }
}
