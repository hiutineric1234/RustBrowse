//! Dedicated Play window, focus profiles and resource sampling.
use super::*;

// Compare the same host and WebView2 processes over both samples. Suppress
// the metric if the runtime respawns or a counter cannot be read.
#[derive(Default)]
pub(super) struct Cpu {
    ids: Vec<u32>,
    total: u64,
}
impl Cpu {
    fn read(a: &App) -> Option<Self> {
        use windows::Win32::System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        let ids = a.current().page.as_ref()?.test_process_ids().ok()?;
        let mut total = 0;
        for &id in &ids {
            unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
                let mut times = [FILETIME::default(); 4];
                let ok = GetProcessTimes(
                    handle,
                    &mut times[0],
                    &mut times[1],
                    &mut times[2],
                    &mut times[3],
                );
                let _ = CloseHandle(handle);
                ok.ok()?;
                for t in &times[2..] {
                    total += ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
                }
            }
        }
        Some(Self { ids, total })
    }
    fn report(&self, a: &App) -> String {
        if let Some(value) = Self::read(a) {
            if self.ids.len() >= 3 && self.ids == value.ids && value.total >= self.total {
                return format!(
                    "{:.1} CPU ms across {} processes",
                    (value.total - self.total) as f64 / 10_000.,
                    self.ids.len()
                );
            }
        }
        "CPU counters unavailable or processes changed".into()
    }
}

impl Probe {
    pub(super) fn play_probe(&mut self, a: &mut App, waited: u128) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        use player::Profile;
        let frames = a
            .current()
            .title
            .strip_prefix("Orbit frame ")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        match self.phase {
            40 => {
                self.snap(a, "play-start");
                self.normal = Self::window(a);
                event(Action::AutoFull);
                event(Action::Go(format!("{}motion", self.server)));
                self.advance(53, "Play launches a game with full screen enabled");
            }
            53 if Self::covers_screen(a) && frames > 3 => {
                let ctrl = a.fullscreen.as_ref().unwrap().exit_control();
                if !unsafe { IsWindowVisible(ctrl) }.as_bool()
                    || !player::Player::new(&a.base).options.fullscreen_on_start
                {
                    self.end(
                        a,
                        &format!(
                            "FAIL exit control visible={} preference={} active={}",
                            unsafe { IsWindowVisible(ctrl) }.as_bool(),
                            player::Player::new(&a.base).options.fullscreen_on_start,
                            a.active
                        ),
                    );
                    return;
                }
                self.play_exit = ctrl;
                self.snap(a, "play-full");
                self.ticket = a.current().ticket;
                self.baseline = frames;
                if !self.click_control(a, Action::ExitPanel) {
                    return;
                }
                self.advance(
                    54,
                    "Full monitor geometry, WebView bounds and exit control verified",
                );
            }
            54 if a.fullscreen.is_none()
                && Self::window(a) == self.normal
                && frames > self.baseline
                && a.current().ticket == self.ticket =>
            {
                if unsafe { IsWindow(Some(self.play_exit)) }.as_bool() {
                    self.end(
                        a,
                        "FAIL full-screen Play controls survived the return to windowed mode",
                    );
                    return;
                }
                event(Action::AutoFull);
                self.advance(
                    41,
                    "Exit destroyed the overlay and restored window and running animation",
                );
            }
            41 if waited >= 1100
                && frames > 3
                && renderer_matches(a, true, false, false, false) =>
            {
                self.cpu = Cpu::read(a).unwrap_or_default();
                if !self.verify_budget(a, Some(75)) {
                    return;
                }
                self.baseline = frames;
                self.advance(51, "Focus active. Counting animation callbacks.");
            }
            51 if waited >= 5500 && frames > self.baseline + 3 => {
                let cpu = self.cpu.report(a);
                let page = a.current().page.as_ref().unwrap();
                if !page.check_bounds(a.bounds())
                    || page.test_preview(&a.base.join("play-focus.png")).is_err()
                {
                    self.end(a, "FAIL restored Play page bounds or preview");
                    return;
                }
                self.advance(
                    58,
                    &format!(
                        "Focus rendered {} callbacks over {waited}ms, {cpu}",
                        frames - self.baseline
                    ),
                );
            }
            58 => {
                let file = a.base.join("play-focus.png");
                let bounds = a.bounds();
                let Some((w, h)) = self.ready_preview(a, &file, bounds) else {
                    return;
                };
                if a.fullscreen.is_some()
                    || a.current().ticket != self.ticket
                    || !renderer_matches(a, true, false, false, false)
                {
                    self.end(a, &format!("FAIL restored game {w}x{h} at {bounds:?}"));
                    return;
                }
                unsafe {
                    capture_surfaces(
                        a.hwnd,
                        &self.folder.join("play-focus.bmp"),
                        &[(bounds, file)],
                    );
                }
                event(Action::Play);
                self.advance(
                    42,
                    &format!("Restored live game surface {w}x{h} with original controller"),
                );
            }
            42 if a.panel == Panel::Profiles => {
                self.snap(a, "profiles");
                event(Action::SetProfile(Profile::Afk));
                self.advance(43, "Choose AFK");
            }
            43 if waited >= 1100 && renderer_matches(a, false, true, true, false) => {
                self.cpu = Cpu::read(a).unwrap_or_default();
                self.baseline = frames;
                if !self.verify_budget(a, Some(10)) {
                    return;
                }
                self.advance(52, "AFK hidden, LOW and muted. Not suspended");
            }
            52 if waited >= 5500 => {
                let cpu = self.cpu.report(a);
                self.snap(a, "afk");
                event(Action::AfkSound);
                self.advance(
                    44,
                    &format!(
                        "AFK rendered {} callbacks over {waited}ms, {cpu}",
                        frames.saturating_sub(self.baseline)
                    ),
                );
            }
            44 if renderer_matches(a, false, true, false, false) => {
                event(Action::SetProfile(Profile::Pause));
                self.advance(45, "AFK sound override verified");
            }
            45 if renderer_matches(a, false, true, true, true) => {
                if !self.verify_budget(a, Some(10)) {
                    return;
                }
                self.snap(a, "paused");
                event(Action::SetProfile(Profile::Focus));
                self.advance(46, "Pause acknowledged by WebView2, hidden, muted and LOW");
            }
            46 if renderer_matches(a, true, false, false, false) && frames > self.baseline + 1 => {
                event(Action::AfkTrigger);
                self.advance(47, "Resumed with sound");
            }
            47 => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_MINIMIZE);
                }
                self.advance(48, "Minimize window with auto AFK enabled");
            }
            48 if a.minimized && renderer_matches(a, false, true, false, false) => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_RESTORE);
                }
                self.advance(49, "Automatic AFK verified");
            }
            49 if !a.minimized && renderer_matches(a, true, false, false, false) => {
                if a.tabs.len() != 1 || !a.base.ends_with("Play") {
                    self.end(a, "FAIL Play isolation");
                    return;
                }
                Self::key(a, VK_F11.0);
                self.advance(55, "F11 in Play");
            }
            55 if waited >= 4600 && Self::covers_screen(a) => {
                event(Action::AfkKey);
                self.advance(56, "AFK requested while full screen");
            }
            56 if a.fullscreen.is_none()
                && a.resting()
                && renderer_matches(a, false, true, false, false) =>
            {
                event(Action::AfkKey);
                self.advance(57, "Full screen exited and AFK applied");
            }
            57 if renderer_matches(a, true, false, false, false)
                && Self::window(a) == self.normal
                && a.current().ticket == self.ticket =>
            {
                event(Action::Go(format!("{}results", self.server)));
                self.advance(250, "Click a search result from the game window");
            }
            _ => {}
        }
    }
}
