//! Standalone Play countdown, cue previews and return to Focus.
use super::*;

impl App {
    pub(in crate::state) fn update_playback(&mut self, now: Instant) -> bool {
        if !self.afk_available() {
            self.timer_display = None;
            return self.player.as_mut().is_some_and(Player::disable_afk);
        }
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
        if let Some(alarm) = cue {
            self.notice("AFK timer finished. Focus restored.");
            if alarm.enabled() {
                if let Err(error) = self.timer_voice.play(alarm, self.game.test) {
                    self.notice(error);
                }
            }
        }
        changed
    }

    pub(in crate::state) fn timer_command(&mut self, command: player::TimerCommand) {
        use player::TimerCommand as C;
        if !self.afk_available() {
            return;
        }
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
}
