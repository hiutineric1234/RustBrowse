//! The UI thread's single timer. Poll active jobs, then choose the next required wakeup.
use super::*;

impl App {
    pub(super) fn tick(&mut self) {
        let now = Instant::now();
        self.poll_suggestions(now);
        if self
            .canvas
            .feedback
            .as_ref()
            .is_some_and(|(_, _, until)| *until <= now)
        {
            self.canvas.feedback = None;
            self.refresh_chrome();
        }
        self.update_rail_drag(now);
        self.poll_game(now);
        if self.music.playing() {
            if let Err(e) = self.music.tick() {
                self.notice(e);
            }
            if self.panel == Panel::Music {
                if let Some(pop) = &self.popup {
                    pop.refresh();
                }
            } else if self.panel.tool_menu() {
                self.refresh();
            }
        }
        for t in &mut self.tabs {
            if t.retry_volume.is_some_and(|at| now >= at) {
                // The first AudioContext is briefly suspended even on eligible pages.
                // An odd id marks the one allowed retry, a second failure is final.
                t.retry_volume = None;
                if let Some(page) = t.page.as_ref() {
                    if page
                        .volume(self.hwnd, t.ticket, t.boost_id, t.volume.level)
                        .is_err()
                    {
                        t.volume.level = t.applied;
                    }
                }
            }
        }
        if (self.panel != Panel::DownloadBitwarden || self.extensions.host_ticket == 0)
            && self
                .extensions
                .bitwarden_job
                .as_ref()
                .is_some_and(|job| job.is_finished())
        {
            self.bitwarden_ready();
        }
        self.poll_import();
        self.update_full_exit();
        if self.pending_save.is_some_and(|until| now >= until) {
            self.store_tabs();
        }
        if self.toast.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.dismiss_notice();
            self.refresh();
        }
        if self.timer_voice.collect() {
            if let Some(w) = &self.settings {
                w.refresh();
            }
            self.refresh();
        }
        let mut relayout = self.update_playback(now);
        let mut retry = Vec::new();
        let opener = self.current().opener;
        let visible_split = self.split_plan();
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let Some(s) = &mut t.servo {
                match s.poll(self.hwnd) {
                    Ok(true) => {
                        t.loading = false;
                        relayout = true;
                    }
                    Err(e) => {
                        if !s.attached()
                            && self.prefs.mode != Mode::Lite
                            && (i == self.sel
                                || visible_split
                                    .as_ref()
                                    .is_some_and(|plan| plan.content(t.id).is_some()))
                        {
                            retry.push((i, t.url.clone()));
                        }
                        if t.engine_choice == Some(Engine::Servo) {
                            t.servo_fallback = true;
                        } else {
                            self.renderer.servo_failed.insert(host(&t.url));
                        }
                        t.fail(e);
                        relayout = true;
                    }
                    _ => {}
                }
            }
            if self.prefs.saver
                && opener != Some(t.ticket)
                && t.parked.is_none()
                && (i != self.sel || self.player.is_none())
                && t.hidden.is_some_and(|at| now.duration_since(at) >= DELAY)
            {
                if let Some(p) = t.page.as_mut() {
                    let _ = p.suspend(self.hwnd, t.ticket, false);
                }
            }
        }
        for (i, url) in retry {
            self.tabs[i].why = "Servo could not start. Using Chromium.";
            self.start_view(i, url, Engine::Chromium);
            self.notice("Servo could not start. Using Chromium.");
        }
        self.poll_pairing(now);
        if relayout {
            self.layout();
        }
    }
    pub fn schedule(&mut self) {
        let mut delay = 0;
        let mut want = |ms: u32| {
            if delay == 0 || ms < delay {
                delay = ms;
            }
        };
        if self.fullscreen.is_some() && self.active && !self.minimized && !self.resting() {
            want(225);
        }
        if let Some(ms) = self.game.poll_delay() {
            want(ms);
        }
        let now = Instant::now();
        if let Some((_, _, until)) = &self.canvas.feedback {
            want(until.saturating_duration_since(now).as_millis().max(1) as u32);
        }
        if let Some(ms) = self.usage_schedule(now) {
            want(ms);
        }
        if let Some(ms) = self.scroll_delay(now) {
            want(ms);
        }
        if let Some(timer) = self.player.as_ref().and_then(|p| p.countdown) {
            want(timer.wake_ms(now, !self.minimized && self.panel == Panel::Page));
        }
        if self.timer_voice.active() {
            want(250);
        }
        if self.player.as_ref().is_some_and(|p| p.needs_clock()) {
            want(1000);
        }
        if self.music.playing() {
            want(if self.panel == Panel::Music { 300 } else { 500 });
        }
        if self.tabs.iter().any(|t| t.retry_volume.is_some()) {
            want(250);
        }
        if self.extensions.bitwarden_job.is_some() {
            want(250);
        }
        if self.imports.review.is_some() {
            want(60);
        }
        if let Some(ms) = self.suggestions.wants_tick() {
            want(ms);
        }
        if self.pairing.is_some() {
            want(1000);
        }
        if self.toast.is_some() {
            want(800);
        }
        if self.pending_save.is_some() {
            want(1000);
        }
        for (i, t) in self.tabs.iter().enumerate() {
            if let Some(s) = &t.servo {
                want(if s.attached() { 2500 } else { 60 });
            }
            if self.prefs.saver
                && self.current().opener != Some(t.ticket)
                && t.parked.is_none()
                && (i != self.sel || self.player.is_none())
                && t.page.as_ref().is_some_and(|p| !p.suspended)
                && t.hidden.is_some()
            {
                want(5000);
            }
        }
        #[cfg(debug_assertions)]
        if self.probe.is_some() {
            want(130);
        }
        if delay != self.next_tick {
            unsafe {
                if self.next_tick != 0 {
                    let _ = KillTimer(Some(self.hwnd), 1);
                }
                if delay != 0 {
                    SetTimer(Some(self.hwnd), 1, delay, None);
                }
            }
            self.next_tick = delay;
        }
    }
}
