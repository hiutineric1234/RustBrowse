//! Both processes are debug instances on an isolated desktop. The child
//! exports no URLs, cookies or user data. Measurements come from WebView2
//! controllers and the kernel job, independently of the parent's UI.
use super::*;
use serde::{Deserialize, Serialize};
use split::Pane;
pub const SAMPLE: u32 = WM_APP + 77;
#[derive(Debug, Serialize, Deserialize)]
struct Status {
    phase: u32,
    job: Option<u32>,
    processes: Vec<u32>,
    members: usize,
    profile: String,
    ticket: u64,
    frames: u64,
    mode: String,
    borderless: bool,
    dock: bool,
    hidden: bool,
    screen: bool,
    running: bool,
    paused: bool,
    afk: bool,
    options: bool,
    usage_ready: bool,
    measuring: bool,
    timer_editor: Option<u32>,
    timer_running: bool,
    cues: usize,
    bounds: [i32; 4],
    size: [i32; 2],
    hits: Vec<Option<(i32, i32)>>,
}
fn path(pid: u32) -> PathBuf {
    Path::new("test-results").join(format!("play-view-{pid}.json"))
}
pub fn sample(a: &App, phase: u32) {
    use player::Profile;
    let Some(ref page) = a.current().page else {
        return;
    };
    let Some(player) = a.player.as_ref() else {
        return;
    };
    let processes = page.test_process_ids().unwrap_or_default();
    let members = a.game_job.as_ref().map_or(0, |job| {
        processes.iter().filter(|&&pid| job.contains(pid)).count()
    });
    let job = a
        .game_job
        .as_ref()
        .and_then(|j| j.read_limit().ok().flatten());
    let buttons = [
        Action::SetProfile(Profile::Focus),
        Action::SetProfile(Profile::Afk),
        Action::SetProfile(Profile::Pause),
        Action::Show(Panel::Profiles),
        Action::GameCpu,
        Action::PopOut,
        Action::Timer(player::TimerCommand::Open),
        Action::Timer(player::TimerCommand::Preset(0)),
        Action::Timer(player::TimerCommand::Step(player::Part::Seconds, 1)),
        Action::Timer(player::TimerCommand::Save),
        Action::Show(Panel::GameUsage),
    ];
    let hits = buttons
        .iter()
        .map(|cmd| {
            a.hits.iter().find_map(|(r, action)| {
                (cmd == action).then_some((
                    (r.mid() as f32 * a.scale).round() as i32,
                    (r.cy() as f32 * a.scale).round() as i32,
                ))
            })
        })
        .collect();
    let b = a.bounds();
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(a.hwnd, &mut r);
    }
    let m = Status {
        phase,
        job,
        processes,
        members,
        ticket: a.current().ticket,
        profile: a.base.file_name().unwrap().to_string_lossy().into_owned(),
        frames: a
            .current()
            .title
            .strip_prefix("Orbit frame ")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        mode: player.mode.name().into(),
        borderless: a.fullscreen.as_ref().is_some_and(|s| s.borderless),
        dock: a.game.docked(),
        hidden: a.minimized,
        screen: a.display.held(),
        running: page.check_bounds(b) && page.check_profile(true, false, false, false),
        paused: page.check_profile(false, true, true, true),
        afk: page.check_profile(false, true, true, false),
        options: a.panel == Panel::Profiles,
        usage_ready: usage::ready(a, 1),
        measuring: a.usage.next.is_some(),
        timer_editor: match a.panel {
            Panel::AfkTimer(draft) => Some(draft.seconds),
            _ => None,
        },
        timer_running: player.countdown.is_some(),
        cues: a.timer_voice.rendered,
        bounds: [b.left, b.top, b.right, b.bottom],
        size: [r.right, r.bottom],
        hits,
    };
    let _ = model::write_atomic(&path(std::process::id()), &serde_json::to_vec(&m).unwrap());
    if phase == 337 && m.running {
        let _ = page.test_preview(
            &Path::new("test-results").join(format!("play-{}.png", std::process::id())),
        );
    }
    if phase == 364 && m.timer_editor.is_some() {
        unsafe {
            capture(a.hwnd, Path::new("test-results/dock-timer.bmp"));
        }
    }
    if phase == 373 && m.timer_editor.is_some() {
        unsafe {
            capture(a.hwnd, Path::new("test-results/dock-timer-small.bmp"));
        }
    }
    if phase == 370 && m.timer_running {
        unsafe {
            capture(a.hwnd, Path::new("test-results/dock-countdown.bmp"));
        }
    }
    if phase == 371 && m.running && a.timer_badge_until.is_some() {
        unsafe {
            capture(a.hwnd, Path::new("test-results/dock-timer-done.bmp"));
        }
    }
    if phase == 385 && m.usage_ready {
        if let Some(p) = &a.popup {
            unsafe {
                capture(p.hwnd, Path::new("test-results/game-usage-dock.bmp"));
            }
        }
    }
    if phase == 343 && m.options {
        unsafe {
            capture(a.hwnd, Path::new("test-results/game-options.bmp"));
        }
    }
}
impl Probe {
    fn game_view(&mut self, a: &App) -> Option<Status> {
        let peer = a.game.peer.filter(|p| p.alive())?;
        let result = fs::read(path(peer.pid))
            .ok()
            .and_then(|data| serde_json::from_slice::<Status>(&data).ok());
        if let Some(s) = result.filter(|s| s.phase == self.phase) {
            if self.phase != 337 {
                unsafe {
                    let _ = PostMessageW(
                        Some(peer.hwnd),
                        SAMPLE,
                        WPARAM(self.phase as usize),
                        LPARAM(0),
                    );
                }
            }
            return Some(s);
        }
        unsafe {
            let _ = PostMessageW(
                Some(peer.hwnd),
                SAMPLE,
                WPARAM(self.phase as usize),
                LPARAM(0),
            );
        }
        None
    }
    fn click_game(&mut self, a: &App, status: &Status, index: usize, phase: u32, label: &str) {
        let Some((x, y)) = status.hits[index] else {
            self.end(
                a,
                &format!("FAIL game control {index} unavailable {status:?}"),
            );
            return;
        };
        let game = a.game.peer.unwrap().hwnd;
        for msg in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
            Self::point(game, msg, x, y, 1.);
        }
        self.advance(phase, label);
    }
    pub(super) fn game_probe(&mut self, a: &App) {
        let event = |action| post(a.hwnd, Event::Action(action));
        match self.phase {
            330 => {
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(331, "Open a regular page");
                return;
            }
            331 if a.current().live() && !a.current().loading => {
                self.ticket = a.current().ticket;
                event(Action::New);
                event(Action::Go(format!("{}motion", self.server)));
                self.advance(332, "Open the local frame counter");
                return;
            }
            332 if a.current().title.starts_with("Orbit frame ") => {
                if self.click_main(a, Action::GameWindow) {
                    self.advance(333, "Click the pinned Play button");
                }
                return;
            }
            331 | 332 => return,
            350 if a.game.peer.is_none() && !a.game.paired => {
                event(Action::Select(a.tabs[1].id));
                self.advance(351, "Return to the original paused page");
                return;
            }
            351 if a.sel == 1
                && a.player.is_none()
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_profile(true, false, false, false)) =>
            {
                event(Action::Show(Panel::Split));
                self.advance(352, "Reopen Split on the restored original game");
                return;
            }
            352 if a.panel == Panel::Split => {
                if self.click_popup(a, Action::PlayLeft) {
                    self.advance(353, "Start a fresh game directly on the left");
                }
                return;
            }
            _ => {}
        }
        let Some(status) = self.game_view(a) else {
            return;
        };
        let peer = a.game.peer.unwrap();
        let normal = || {
            a.current().ticket == self.ticket
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_profile(true, false, false, false))
        };
        let game_area = || {
            a.split_plan()
                .and_then(|p| p.cell(Pane::Play))
                .map(|r| r.pixels(a.scale))
        };
        let aligned = || {
            let Some(rect) = game_area() else {
                return false;
            };
            let plan = a.split_plan().unwrap();
            let Some(tab) = plan.content(a.current().id).map(|r| r.pixels(a.scale)) else {
                return false;
            };
            let mut game = RECT::default();
            let mut pt = POINT::default();
            unsafe {
                if GetWindowRect(peer.hwnd, &mut game).is_err()
                    || !ClientToScreen(a.hwnd, &mut pt).as_bool()
                {
                    return false;
                }
            }
            rect.right <= tab.left
                && rect.left + pt.x == game.left
                && rect.top + pt.y == game.top
                && (rect.right - rect.left) == status.size[0]
                && (rect.bottom - rect.top) == status.size[1]
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_bounds(tab))
        };
        match self.phase {
            333 if status.borderless && status.running && status.frames > 0 && normal() => {
                let ids = a
                    .current()
                    .page
                    .as_ref()
                    .unwrap()
                    .test_process_ids()
                    .unwrap();
                let _ = writeln!(
                    self.log,
                    "Browser {ids:?}, game {:?}, job {:?}, members {}",
                    status.processes, status.job, status.members
                );
                if a.isolated
                    || a.game_job.is_some()
                    || a.player.is_some()
                    || !status.screen
                    || a.display.held()
                    || status.processes.len() < 3
                    || status.processes.iter().any(|p| ids.contains(p))
                    || status.members != status.processes.len()
                    || status.profile != "Play"
                    || !a.tabs[1].held_for_game
                    || !a.tabs[1]
                        .page
                        .as_ref()
                        .is_some_and(|p| p.check_profile(false, true, true, true))
                {
                    self.end(a, "FAIL jobs, profiles or source suspension");
                    return;
                }
                self.baseline = status.ticket;
                event(Action::Show(Panel::GameUsage));
                self.advance(
                    382,
                    "Read the separate Play window through its verified peer",
                );
            }
            382 if status.running
                && normal()
                && usage::ready(a, 1)
                && status.ticket == self.baseline =>
            {
                usage::log_readings(a, &mut self.log);
                if a.usage.rows[0].target != state::usage::Target::Play
                    || a.usage.rows[0].mode != Some(player::Profile::Focus)
                    || status.measuring
                {
                    self.end(
                        a,
                        "FAIL separate Play accounting or sleeping source counted twice",
                    );
                    return;
                }
                self.snap(a, "game-usage-peer");
                if self.click_popup(a, Action::ExitPanel) {
                    self.advance(383, "Dismiss the remote reading without activating Play");
                }
            }
            383 if a.panel == Panel::Page
                && a.usage.next.is_none()
                && status.running
                && normal() =>
            {
                event(Action::Show(Panel::Split));
                self.advance(334, "Independent processes verified. Open Split");
            }
            334 if a.panel == Panel::Split => {
                self.snap(a, "split-play-menu");
                if self.click_popup(a, Action::PlayLeft) {
                    self.advance(335, "Dock the running game on the left");
                }
            }
            335 if status.dock && a.game.paired && status.running && normal() && aligned() => {
                self.normal = game_area().unwrap();
                Self::drag_bar(a, 1, 68);
                self.advance(336, "Resize the shared divider");
            }
            336 if status.dock
                && status.running
                && aligned()
                && self.normal != game_area().unwrap() =>
            {
                let _ = writeln!(
                    self.log,
                    "Resized child {:?}, CPU {:?}",
                    status.size, status.job
                );
                let _ = a
                    .current()
                    .page
                    .as_ref()
                    .unwrap()
                    .test_preview(&a.base.join("normal.png"));
                self.advance(337, "Both live views align with their allocated rectangles");
            }
            337 if status.running && status.dock && normal() && aligned() => {
                let file = self.folder.join(format!("play-{}.png", peer.pid));
                if !file.is_file() || !a.base.join("normal.png").is_file() {
                    return;
                }
                let mut left = game_area().unwrap();
                left.top += status.bounds[1];
                let right = a
                    .split_plan()
                    .unwrap()
                    .content(a.current().id)
                    .unwrap()
                    .pixels(a.scale);
                unsafe {
                    capture_surfaces(
                        a.hwnd,
                        &self.folder.join("play-left.bmp"),
                        &[(left, file), (right, a.base.join("normal.png"))],
                    );
                }
                self.click_game(
                    a,
                    &status,
                    10,
                    385,
                    "Read live usage from the docked Play pane",
                );
            }
            385 if status.usage_ready
                && status.dock
                && status.running
                && status.screen
                && normal()
                && aligned() =>
            {
                self.click_game(
                    a,
                    &status,
                    10,
                    386,
                    "Close usage and stop sampling in the docked process",
                );
            }
            386 if !status.measuring && status.dock && status.running && normal() && aligned() => {
                self.click_game(a, &status, 1, 338, "Click AFK on the game side");
            }
            338 if status.afk && status.job == Some(10) && normal() => {
                self.click_game(a, &status, 2, 339, "AFK is muted and capped. Click Pause");
            }
            339 if status.paused && status.job == Some(10) && normal() => {
                self.click_game(
                    a,
                    &status,
                    0,
                    340,
                    "Only the game was suspended. Resume Focus",
                );
            }
            340 if status.running && normal() && status.dock && status.job == Some(75) => {
                event(Action::Focus);
                self.advance(
                    341,
                    "Focused game is at 75%. Move focus to the browser address",
                );
            }
            341 if status.job == Some(25) && normal() && unsafe { GetFocus() } == a.edit => {
                self.click_game(
                    a,
                    &status,
                    0,
                    342,
                    "Browser focus reduced the game to 25%. Focus the game again",
                );
            }
            342 if status.job == Some(75) && normal() && status.running => {
                self.click_game(a, &status, 6, 364, "Open AFK timer on the left side");
            }
            364 if status.timer_editor.is_some() && normal() => {
                self.normal = game_area().unwrap();
                Self::drag_bar(a, 1, -a.w);
                self.advance(373, "Shrink the timer to minimum pane width");
            }
            373 if status.timer_editor.is_some()
                && normal()
                && aligned()
                && status.size[0] < self.normal.right - self.normal.left =>
            {
                self.click_game(a, &status, 7, 365, "Clear duration in the narrow game pane");
            }
            365..=368 if status.timer_editor == Some(self.phase - 365) && normal() => {
                self.click_game(a, &status, 8, self.phase + 1, "Set the seconds field");
            }
            369 if status.timer_editor == Some(4) && normal() => {
                let delta =
                    (self.normal.right - self.normal.left - status.size[0]) as f32 / a.scale;
                Self::drag_bar(a, 1, delta.round() as i32);
                self.advance(374, "Restore width without losing the draft");
            }
            374 if status.timer_editor == Some(4)
                && aligned()
                && normal()
                && (status.size[0] - (self.normal.right - self.normal.left)).abs() < 3 =>
            {
                self.click_game(a, &status, 9, 370, "Start timed AFK in the split");
            }
            370 if status.afk
                && !status.screen
                && status.timer_running
                && status.job == Some(10)
                && normal() =>
            {
                event(Action::Focus);
                self.advance(371, "Focus the browser address while waiting for the game");
            }
            371 if status.running
                && status.screen
                && status.dock
                && !status.timer_running
                && status.cues == 1
                && aligned()
                && normal()
                && status.job == Some(25)
                && status.ticket == self.baseline =>
            {
                if unsafe { GetFocus() } != a.edit {
                    self.end(a, "FAIL docked timer stole input focus");
                    return;
                }
                self.click_game(
                    a,
                    &status,
                    0,
                    372,
                    "Docked timer finished without stealing input. Focus the game",
                );
            }
            372 if status.job == Some(75) && normal() && status.running && status.cues == 1 => {
                self.click_game(
                    a,
                    &status,
                    3,
                    343,
                    "Game is at 75%. Open game settings in its pane",
                );
            }
            343 if status.options && normal() => {
                self.click_game(a, &status, 4, 344, "Set manual 75% in the game process");
            }
            344 if status.options && status.job == Some(75) && normal() => {
                self.click_game(a, &status, 4, 345, "Choose the 50% CPU budget");
            }
            345 if status.job == Some(50) && normal() => {
                self.click_game(a, &status, 3, 346, "Return to the game");
            }
            346 if !status.options && status.running && status.job == Some(50) && normal() => {
                self.click_game(a, &status, 5, 347, "Pop out the still-running game");
            }
            347 if !status.dock
                && status.borderless
                && !a.game.paired
                && status.running
                && normal() =>
            {
                if status.ticket != self.baseline
                    || status.job != Some(50)
                    || !a.current().page.as_ref().unwrap().check_bounds(a.bounds())
                {
                    self.end(a, "FAIL popped-out game or browser was replaced");
                    return;
                }
                event(Action::PlayLeft);
                self.advance(348, "Redock and check the original game survives");
            }
            348 if status.dock && status.running && aligned() && normal() => {
                event(Action::Split(split::Command::Exit));
                self.advance(349, "Exit split from browser side");
            }
            349 if !status.dock
                && !a.game.paired
                && status.running
                && status.ticket == self.baseline
                && normal() =>
            {
                unsafe {
                    let _ = PostMessageW(Some(peer.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                self.advance(
                    350,
                    "Normal view and game survived both transitions. Close test game",
                );
            }
            353 if status.dock && status.running && normal() && aligned() => {
                if status.job != Some(50) || status.borderless || !a.tabs[1].held_for_game {
                    self.end(a, &format!("FAIL Play settings or direct dock {status:?}"));
                    return;
                }
                self.baseline = status.ticket;
                event(Action::Configure(settings::Section::Play));
                self.advance(354, "Change the game CPU limit from browser Settings");
            }
            354 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.play.cpu == player::Budget::Half && w.play.keep_screen_on)
                && status.screen =>
            {
                if self.click_setting(a, Action::KeepScreenOn) {
                    self.advance(
                        380,
                        "Allow idle sleep from the regular browser's Play settings",
                    );
                }
            }
            380 if !status.screen
                && status.running
                && normal()
                && a.settings.as_ref().is_some_and(|w| !w.play.keep_screen_on) =>
            {
                if self.click_setting(a, Action::KeepScreenOn) {
                    self.advance(381, "Keep the docked game awake without reloading it");
                }
            }
            381 if status.screen
                && status.running
                && normal()
                && status.ticket == self.baseline
                && a.settings.as_ref().is_some_and(|w| w.play.keep_screen_on) =>
            {
                if self.click_setting(a, Action::GameCpu) {
                    self.advance(355, "Choose 25% while the game stays docked");
                }
            }
            355 if status.job == Some(25) && normal() && status.running => {
                if self.click_setting(a, Action::GameCpu) {
                    self.advance(356, "Turn off the job CPU cap");
                }
            }
            356 if status.job.is_none()
                && status.members == status.processes.len()
                && status.running
                && normal() =>
            {
                if self.click_setting(a, Action::GameCpu) {
                    self.advance(357, "Restore Auto and return to the split");
                }
            }
            357 if matches!(status.job, Some(25 | 75)) && status.running && normal() => {
                Self::settings_key(a, VK_ESCAPE.0);
                event(Action::Borderless);
                self.advance(358, "Expand the right pane with F10");
            }
            358 if status.hidden
                && !status.screen
                && status.dock
                && a.fullscreen.is_some()
                && normal() =>
            {
                event(Action::Borderless);
                self.advance(359, "F10 restores both views");
            }
            359 if status.running && status.dock && aligned() && normal() => {
                self.click_game(a, &status, 3, 360, "Open settings in the game");
            }
            360 if status.options && normal() => {
                event(Action::Configure(settings::Section::Play));
                self.advance(361, "Verify both settings views can be open");
            }
            361 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.play.cpu == player::Budget::Auto) =>
            {
                self.click_game(a, &status, 4, 362, "Update the other window from the game");
            }
            362 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.play.cpu == player::Budget::High)
                && status.job == Some(75)
                && normal() =>
            {
                Self::settings_key(a, VK_ESCAPE.0);
                self.click_game(
                    a,
                    &status,
                    3,
                    363,
                    "Verify settings update both ways without navigation",
                );
            }
            363 if status.running
                && status.dock
                && aligned()
                && normal()
                && status.ticket == self.baseline =>
            {
                let _ = writeln!(
                    self.log,
                    "Closing the test browser while game {} is docked",
                    peer.pid
                );
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
