//! Exercise the real game controller, controls and kernel CPU budget. Audio
//! in a probe goes through the same PCM preparation to a silent test sink.
use super::*;
use crate::player::{Part, Profile, TimerCommand as C};

impl Probe {
    pub(super) fn timer_probe(&mut self, a: &App) {
        let tick = |cmd| Action::Timer(cmd);
        let event = |action| post(a.hwnd, Event::Action(action));
        let Some(game) = &a.player else {
            self.end(a, "FAIL timer probe needs --play");
            return;
        };
        let profile = |shown, low, muted| {
            a.current()
                .page
                .as_ref()
                .is_some_and(|p| p.check_profile(shown, low, muted, false))
        };
        let frames = a
            .current()
            .title
            .strip_prefix("Orbit frame ")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let shots = a.timer_voice.rendered;
        let draft = match a.panel {
            Panel::AfkTimer(draft) => Some(draft),
            _ => None,
        };
        let seconds = draft.map(|t| t.seconds);
        let active = game.countdown.is_some();
        let playing = a.panel == Panel::Page && game.mode == Profile::Focus && !active;
        let borderless = a.fullscreen.as_ref().is_some_and(|s| s.borderless);
        let afk = game.mode == Profile::Afk && !game.automatic && profile(false, true, true);
        if matches!(self.phase, 501 | 511 | 512 | 522 | 523 | 528)
            && playing
            && frames > 2
            && profile(true, false, false)
            && !a.minimized
            && !a.display.held()
        {
            self.end(a, "FAIL visible Focus game lost its screen request");
            return;
        }
        if (a.minimized || a.resting() || !a.panel.shows_page()) && a.display.held() {
            self.end(a, "FAIL hidden game still owns a screen request");
            return;
        }
        match self.phase {
            500 => {
                event(Action::Go(format!("{}motion", self.server)));
                self.advance(501, "Open a local animation");
            }
            501 if frames > 2 && profile(true, false, false) => {
                self.ticket = a.current().ticket;
                self.normal = Self::window(a);
                if self.click_main(a, Action::Show(Panel::GameUsage)) {
                    self.baseline = frames;
                    self.advance(720, "Check dedicated Play CPU and private memory");
                }
            }
            720 if usage::ready(a, 1)
                && a.display.held()
                && frames > self.baseline
                && a.current().ticket == self.ticket =>
            {
                usage::log_readings(a, &mut self.log);
                self.snap(a, "game-usage-window");
                if self.click_popup(a, Action::ExitPanel) {
                    self.advance(721, "Dismiss usage while keeping the game visible");
                }
            }
            721 if playing && a.usage.next.is_none() && self.normal == Self::window(a) => {
                if self.click_main(a, Action::Show(Panel::Profiles)) {
                    self.advance(502, "Click the game profile picker");
                }
            }
            502 if a.panel == Panel::Profiles => {
                self.snap(a, "profiles-timer");
                if self.click_popup(a, Action::PinProfiles) {
                    self.baseline = frames;
                    self.advance(726, "Pin real Play settings above the live page");
                }
            }
            726 if a.profiles_pinned
                && a.panel == Panel::Profiles
                && frames > self.baseline
                && profile(true, false, false) =>
            {
                if !a.display.held()
                    || a.current().ticket != self.ticket
                    || !a.current().page.as_ref().unwrap().check_bounds(a.bounds())
                {
                    self.end(a, "FAIL pin changed the game, screen request or bounds");
                    return;
                }
                self.snap(a, "profiles-pinned");
                if self.click_popup(a, Action::SetProfile(Profile::Focus)) {
                    self.advance(724, "Keep the panel visible while restoring game focus");
                }
            }
            724 if a.profiles_pinned
                && a.panel == Panel::Profiles
                && profile(true, false, false) =>
            {
                if self.click_popup(a, Action::PinProfiles) {
                    self.advance(725, "Unpin without changing profile settings");
                }
            }
            725 if !a.profiles_pinned && a.panel == Panel::Profiles => {
                if self.click_popup(a, Action::SetProfile(Profile::Focus)) {
                    self.advance(727, "An unpinned selection closes Play settings");
                }
            }
            727 if playing && profile(true, false, false) => {
                if self.click_main(a, Action::Show(Panel::Profiles)) {
                    self.advance(728, "Open settings again without a persistent side panel");
                }
            }
            728 if !a.profiles_pinned && a.panel == Panel::Profiles => {
                // Use the actual WebView2 GotFocus callback rather than a
                // simulated PageFocus event from the probe.
                a.current().page.as_ref().unwrap().focus();
                self.advance(729, "Dismiss unpinned settings by focusing the game");
            }
            729 if playing && a.current().ticket == self.ticket => {
                if self.click_main(a, Action::Show(Panel::Profiles)) {
                    self.advance(730, "Open timer choices on the unchanged game");
                }
            }
            730 if !a.profiles_pinned && a.panel == Panel::Profiles => {
                if self.click_popup(a, tick(C::Open)) {
                    self.advance(503, "Open the AFK timer");
                }
            }
            503 if seconds == Some(900) => {
                self.snap(a, "afk-timer");
                if self.click_main(a, tick(C::Preview)) {
                    self.advance(504, "Render a preview with no device output");
                }
            }
            504 if shots == 1 && !active && !a.timer_voice.active() => {
                if self.click_main(a, tick(C::Preset(0))) {
                    self.advance(505, "Clear the duration");
                }
            }
            505..=508 if seconds == Some(self.phase - 505) => {
                if seconds == Some(0) && a.hits.iter().any(|(_, k)| *k == tick(C::Save)) {
                    self.end(a, "FAIL zero-length timer can start");
                    return;
                }
                if self.click_main(a, tick(C::Step(Part::Seconds, 1))) {
                    self.advance(self.phase + 1, "Click +1 second");
                }
            }
            509 if seconds == Some(4) => {
                if self.click_main(a, tick(C::Save)) {
                    self.advance(510, "Start four seconds of AFK immediately");
                }
            }
            510 if active && afk && shots == 1 => {
                if !self.verify_budget(a, Some(10)) {
                    return;
                }
                if player::Player::new(&a.base).options.timer.seconds != 4 {
                    self.end(a, "FAIL duration was not saved");
                    return;
                }
                self.baseline = frames;
                self.snap(a, "afk-countdown");
                self.advance(
                    511,
                    "AFK is hidden, muted, LOW and unsuspended while the timer runs",
                );
            }
            511 if playing
                && shots == 2
                && profile(true, false, false)
                && frames > self.baseline =>
            {
                if !self.verify_budget(a, Some(75)) {
                    return;
                }
                if a.current().ticket != self.ticket
                    || self.since.elapsed() < Duration::from_secs(2)
                {
                    self.end(a, "FAIL timer fired early or replaced the game");
                    return;
                }
                event(Action::Dismiss);
                Self::key(a, VK_F10.0);
                self.advance(
                    512,
                    "Deadline resumed the same rendering page and emitted exactly one cue",
                );
            }
            512 if borderless && playing && shots == 2 => {
                if self.click_control(a, Action::Show(Panel::GameUsage)) {
                    self.advance(722, "Open usage directly from the F10 control strip");
                }
            }
            722 if borderless
                && a.panel == Panel::GameUsage
                && a.display.held()
                && profile(true, false, false)
                && a.usage
                    .rows
                    .first()
                    .and_then(|r| r.report)
                    .is_some_and(|m| m.mib.is_some()) =>
            {
                if self.click_popup(a, Action::ExitPanel) {
                    self.advance(723, "Close the popup and stay borderless");
                }
            }
            723 if borderless && playing && shots == 2 && a.usage.next.is_none() => {
                if self.click_control(a, tick(C::Open)) {
                    self.advance(513, "Click timer on the F10 strip");
                }
            }
            513 if borderless && seconds == Some(4) => {
                if self.click_main(a, tick(C::Save)) {
                    self.advance(514, "Restart last duration without leaving borderless mode");
                }
            }
            514 if borderless
                && afk
                && active
                && self.since.elapsed() > Duration::from_millis(1450) =>
            {
                self.snap(a, "afk-clock-tick");
                if self.click_main(a, Action::SetProfile(Profile::Afk)) {
                    self.advance(515, "Choose Stay AFK to cancel");
                }
            }
            515 if afk
                && !active
                && shots == 2
                && self.since.elapsed() >= Duration::from_secs(4) =>
            {
                if self.click_main(a, Action::SetProfile(Profile::Focus)) {
                    self.advance(516, "No late chime after cancellation. Resume now");
                }
            }
            516 if playing && borderless && profile(true, false, false) => {
                Self::key(a, VK_F10.0);
                self.advance(517, "Leave F10");
            }
            517 if playing && a.fullscreen.is_none() && Self::window(a) == self.normal => {
                event(Action::AfkTrigger);
                event(tick(C::Open));
                self.advance(518, "Enable automatic AFK on minimize");
            }
            518 if seconds == Some(4) && game.options.trigger == player::Trigger::Minimize => {
                if self.click_main(a, tick(C::Save)) {
                    self.advance(519, "Start the timer with an automatic trigger configured");
                }
            }
            519 if afk && active => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_MINIMIZE);
                }
                self.advance(520, "Minimize before the deadline");
            }
            520 if a.minimized && playing && shots == 3 && profile(false, false, false) => {
                if !self.verify_budget(a, Some(25)) {
                    return;
                }
                self.advance(521, "Focus returned without restoring the window");
            }
            521 if a.minimized
                && playing
                && shots == 3
                && self.since.elapsed() > Duration::from_secs(1) =>
            {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_RESTORE);
                }
                self.advance(522, "Automatic AFK did not override the completed timer");
            }
            522 if !a.minimized
                && playing
                && profile(true, false, false)
                && a.current().ticket == self.ticket
                && shots == 3 =>
            {
                event(Action::Dismiss);
                Self::key(a, VK_F11.0);
                self.advance(523, "Open the full screen strip");
            }
            523 if Self::covers_screen(a) => {
                if self.click_control(a, tick(C::Open)) {
                    self.advance(524, "Open the timer in full screen");
                }
            }
            524 if seconds == Some(4) && a.fullscreen.is_some() => {
                if self.click_main(a, tick(C::Tone(player::Tone::Off))) {
                    self.advance(525, "Disable the chime");
                }
            }
            525 if draft.is_some_and(|t| t.alarm.tone == player::Tone::Off) => {
                if self.click_main(a, tick(C::Save)) {
                    self.advance(526, "Start silent timed AFK from F11");
                }
            }
            526 if active && afk && a.fullscreen.is_none() => {
                if self.click_main(a, tick(C::Open)) {
                    self.advance(527, "Edit the running timer");
                }
            }
            527 if active && seconds == Some(4) => {
                if self.click_main(a, Action::ExitPanel) {
                    self.advance(528, "Keep the original deadline");
                }
            }
            528 if playing
                && profile(true, false, false)
                && shots == 3
                && a.current().ticket == self.ticket
                && Self::window(a) == self.normal =>
            {
                if self.click_main(a, Action::Show(Panel::Profiles)) {
                    self.advance(
                        600,
                        "Visible game holds screen, AFK and minimized game release it",
                    );
                }
            }
            600 if a.panel == Panel::Profiles => {
                if self.click_popup(a, Action::KeepScreenOn) {
                    self.advance(601, "Turn Keep screen on off");
                }
            }
            601 if !game.options.keep_screen_on
                && !player::Player::new(&a.base).options.keep_screen_on =>
            {
                event(Action::SetProfile(Profile::Focus));
                self.advance(602, "Return to Focus with idle sleep allowed");
            }
            602 if playing && profile(true, false, false) && !a.display.held() => {
                event(Action::KeepScreenOn);
                self.advance(603, "Restore Keep screen on");
            }
            603 if playing
                && a.display.held()
                && player::Player::new(&a.base).options.keep_screen_on =>
            {
                post(a.hwnd, Event::SystemSleep(true));
                self.advance(604, "Simulate manual suspend notification only");
            }
            604 if !a.display.held() => {
                post(a.hwnd, Event::Layout);
                self.advance(605, "No reacquisition during sleep");
            }
            605 if !a.display.held() => {
                post(a.hwnd, Event::SystemSleep(false));
                self.advance(606, "Simulate interactive resume notification");
            }
            606 if playing && a.display.held() => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_HIDE);
                }
                self.advance(608, "Hide without minimizing or resizing");
            }
            608 if !a.display.held() && !unsafe { IsWindowVisible(a.hwnd).as_bool() } => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_SHOWNOACTIVATE);
                }
                self.advance(609, "Show a live game without activating it");
            }
            609 if playing && a.display.held() && unsafe { IsWindowVisible(a.hwnd).as_bool() } => {
                event(Action::SetProfile(Profile::Pause));
                self.advance(607, "Pause releases power requests");
            }
            607 if game.mode == Profile::Pause && !a.display.held() => {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
