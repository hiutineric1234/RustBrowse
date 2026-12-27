//! Inline Play retains the tab and its WebView. Isolated Play launches a
//! separate profile. Audio adjustments follow the requesting document.
use super::*;

impl Action {
    pub(crate) fn change_play_option(
        &self,
        p: &mut Player,
        base: &std::path::Path,
    ) -> Result<(), String> {
        p.change_options(base, |options| match self {
            Action::GameCpu => options.cpu = options.cpu.next(),
            Action::KeepScreenOn => options.keep_screen_on = !options.keep_screen_on,
            Action::AutoFull => options.fullscreen_on_start = !options.fullscreen_on_start,
            Action::AfkSound => options.mute = !options.mute,
            Action::AfkTrigger => options.trigger = options.trigger.next(),
            _ => unreachable!("unrelated Play preference"),
        })
    }
}
impl App {
    pub(super) fn update_display_request(&mut self) {
        let want = self.player.as_ref().is_some_and(|player| {
            player.options.keep_screen_on
                && player.mode == Profile::Focus
                && !self.minimized
                && unsafe { IsWindowVisible(self.hwnd).as_bool() }
                && self.panel.shows_page()
                && !self.home()
                && self
                    .current()
                    .page
                    .as_ref()
                    .is_some_and(|page| page.visible && !page.suspended)
        });
        if self.display.update(want).is_err() {
            self.notice("Windows could not keep the screen on for this game.");
        }
    }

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

    pub(super) fn update_playback(&mut self, now: Instant) -> bool {
        let mut changed = false;
        let mut cue = None;
        let loaded = self.current().page.is_some();
        if let Some(p) = &mut self.player {
            if p.countdown.is_some() && !loaded {
                p.manual(Profile::Focus);
                changed = true;
            }
            match p.update(self.active, self.minimized, now) {
                player::Transition::Stable => {}
                player::Transition::Automatic => changed = true,
                player::Transition::Elapsed(alarm) => {
                    cue = Some(alarm);
                    changed = true;
                }
            }
        }
        let display = self
            .player
            .as_ref()
            .and_then(|p| p.countdown)
            .filter(|_| !self.minimized && self.panel == Panel::Page)
            .map(|timer| timer.remaining(now));
        if self.timer_display != display {
            self.timer_display = display;
            if display.is_some() {
                self.invalidate_clock();
            }
        }
        // A parked in-tab game keeps its own deadline while the user browses.
        // Resume its normal memory/audio policy without selecting its tab.
        for tab in &mut self.tabs {
            if let Some(timer) = tab.parked_timer.take_if(|c| c.due(now)) {
                tab.parked = Some(Profile::Focus);
                if !cue.is_some_and(|c| c.enabled()) {
                    cue = Some(timer.settings.alarm);
                }
                changed = true;
            }
        }
        if let Some(alarm) = cue {
            if self.game.docked() {
                // A toast across a narrow live pane would intercept its controls.
                self.timer_badge_until = Some(now + Duration::from_secs(4));
            } else {
                self.notice("AFK timer finished. Focus restored.");
            }
            if alarm.enabled() {
                if let Err(error) = self.timer_voice.play(alarm, self.game.test) {
                    self.notice(error);
                }
            }
        }
        changed
    }

    pub(super) fn timer_command(&mut self, command: player::TimerCommand) {
        use player::TimerCommand as C;
        let Some(player) = &mut self.player else {
            return;
        };
        if command == C::Open {
            let draft = player
                .countdown
                .map_or(player.options.timer, |t| t.settings);
            self.set_panel(Panel::AfkTimer(draft));
            return;
        }
        let Panel::AfkTimer(ref mut draft) = self.panel else {
            return;
        };
        match command {
            C::Preview => {
                let alarm = draft.alarm;
                if let Err(error) = self.timer_voice.preview(alarm, self.game.test) {
                    self.notice(error);
                }
                self.refresh();
            }
            C::Save => {
                let settings = *draft;
                if settings.seconds == 0 {
                    return;
                }
                if self.tabs[self.sel].page.is_none() {
                    self.notice("Load a game before starting the AFK timer.");
                    self.refresh();
                    return;
                }
                let saved = player.change_options(&self.base, |o| o.timer = settings);
                player.pending_full = false;
                self.timer_voice.stop();
                self.timer_badge_until = None;
                player.start_timer(settings, Instant::now());
                if self.fullscreen.as_ref().is_some_and(|s| !s.borderless) {
                    self.set_full(false);
                }
                self.set_panel(Panel::Page);
                match saved {
                    Ok(()) if self.isolated => self.notify_options_changed(),
                    Err(_) => self.notice("Timer started. Could not save the new defaults."),
                    _ => {}
                }
            }
            _ => {
                if matches!(command, C::Tone(_) | C::Volume(_) | C::Repeats) {
                    self.timer_voice.stop_preview();
                }
                draft.edit(command);
                self.refresh();
            }
        }
    }

    pub(super) fn set_profile(&mut self, profile: Profile) {
        if self.current().page.is_none() && profile != Profile::Focus {
            self.notice("Load a game first.");
            return;
        }
        if let Some(player) = self.player.as_mut() {
            self.timer_badge_until = None;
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
    /// Leave an inline game without implicitly picking another tab. A direct
    /// switch (search, reopen) already has an explicit destination.
    pub(super) fn leave_inline_game(&mut self) -> bool {
        if self.isolated || self.player.is_none() {
            return false;
        }
        self.set_full(false);
        let player = self.player.take().unwrap();
        if player.mode != Profile::Focus && self.current().page.is_some() {
            self.tabs[self.sel].parked = Some(player.mode);
            self.tabs[self.sel].parked_timer = player.countdown;
            return true;
        }
        false
    }
    pub(super) fn back_to_browser(&mut self, new_tab: bool) {
        if self.isolated || self.player.is_none() {
            return;
        }
        if self.leave_inline_game() {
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
