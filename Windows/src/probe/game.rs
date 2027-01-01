//! Both processes are debug instances on an isolated desktop. The child
//! exports no URLs, cookies or user data. Measurements come from WebView2
//! controllers and the kernel job, independently of the parent's UI.
use super::*;
use serde::{Deserialize, Serialize};
use split::Pane;
use std::collections::BTreeMap;

mod sample;
pub use sample::sample;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
enum Button {
    Focus,
    Afk,
    Pause,
    Settings,
    Cpu,
    PopOut,
    FocusDock,
    Close,
    Cancel,
    Confirm,
    Usage,
    Bitwarden,
    Volume,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Target {
    x: i32,
    y: i32,
    popup: bool,
}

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
    windowed: bool,
    borderless: bool,
    dock: bool,
    hidden: bool,
    screen: bool,
    running: bool,
    paused: bool,
    afk: bool,
    options: bool,
    usage_ready: bool,
    bitwarden: bool,
    volume: bool,
    measuring: bool,
    afk_controls: bool,
    next_binding: Option<keys::Chord>,
    confirming: bool,
    timer_running: bool,
    cues: usize,
    bounds: [i32; 4],
    size: [i32; 2],
    hits: BTreeMap<Button, Target>,
}
fn path(pid: u32) -> PathBuf {
    Path::new("test-results").join(format!("play-view-{pid}.json"))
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
    fn click_game(&mut self, a: &App, status: &Status, button: Button, phase: u32, label: &str) {
        let Some(&Target { x, y, popup }) = status.hits.get(&button) else {
            self.end(
                a,
                &format!("FAIL game control {button:?} unavailable {status:?}"),
            );
            return;
        };
        let game = a.game.peer.unwrap().hwnd;
        let game = if popup {
            let Ok(child) = (unsafe { FindWindowExW(Some(game), None, crate::popup::CLASS, None) })
            else {
                self.end(a, "FAIL game popup not found");
                return;
            };
            child
        } else {
            game
        };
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
            378 if a.game.peer.is_none()
                && !a.game.paired
                && !a.splitting()
                && a.current().ticket == self.ticket
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_bounds(a.bounds())) =>
            {
                self.ticket = a.tabs[0].ticket;
                event(Action::OpenGroup(0));
                self.advance(391, "Reopening the saved Play split uses the last Play session, without a browser URL");
                return;
            }
            392 if a.game.peer.is_none() && !a.game.paired && !a.splitting() => {
                event(Action::Select(a.tabs[1].id));
                self.advance(
                    351,
                    "Only Play closed. Original normal browser and source tab survived",
                );
                return;
            }
            351 if a.sel == 1
                && a.player.is_none()
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_profile(true, false, false, false)) =>
            {
                event(Action::Split(split::Command::Main(true)));
                event(Action::Split(split::Command::Add(Some(a.tabs[0].id))));
                self.advance(398, "Pair the original game and browser in Main + sides");
                return;
            }
            398 if a
                .split_plan()
                .is_some_and(|plan| plan.main == Some(Pane::Tab(a.tabs[1].id))) =>
            {
                self.normal = a
                    .split_plan()
                    .unwrap()
                    .cell(Pane::Tab(a.tabs[1].id))
                    .unwrap()
                    .pixels(a.scale);
                Self::drag_bar(a, 1, -52);
                self.advance(
                    399,
                    "Customize the two-pane main area before launching Play",
                );
                return;
            }
            399 if a.main_split()
                && a.split_plan()
                    .and_then(|p| p.cell(Pane::Tab(a.tabs[1].id)))
                    .is_some_and(|r| r.pixels(a.scale) != self.normal) =>
            {
                self.normal = a
                    .split_plan()
                    .unwrap()
                    .cell(Pane::Tab(a.tabs[1].id))
                    .unwrap()
                    .pixels(a.scale);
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
        if status.dock
            && (status.afk_controls
                || status.timer_running
                || status.mode == "AFK"
                || status.cues != 0)
        {
            self.end(
                a,
                &format!("FAIL docked Play entered or offered AFK: {status:?}"),
            );
            return;
        }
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
            (rect.right <= tab.left
                || rect.left >= tab.right
                || rect.bottom <= tab.top
                || rect.top >= tab.bottom)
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
            333 if status.running && status.frames > 0 && normal() => {
                if !status.windowed || status.dock || status.borderless {
                    self.end(a, "FAIL default Play must have its normal resizable frame");
                    return;
                }
                let _ = writeln!(
                    self.log,
                    "Default Play is windowed and resizable after first navigation"
                );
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
                self.advance(364, "Start a real standalone Play timer before docking");
            }
            364 if status.afk && status.timer_running && normal() => {
                event(Action::Show(Panel::Split));
                self.advance(334, "AFK active only in standalone. Open Split");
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
                let normal = a.base.join("normal.png");
                let mut left = game_area().unwrap();
                left.top += status.bounds[1];
                let right = a
                    .split_plan()
                    .unwrap()
                    .content(a.current().id)
                    .unwrap()
                    .pixels(a.scale);
                if self.ready_preview(a, &file, left).is_none()
                    || self.ready_preview(a, &normal, right).is_none()
                {
                    return;
                }
                unsafe {
                    capture_surfaces(
                        a.hwnd,
                        &self.folder.join("play-left.bmp"),
                        &[(left, file), (right, normal)],
                    );
                }
                self.click_game(
                    a,
                    &status,
                    Button::Usage,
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
                    Button::Usage,
                    386,
                    "Close usage and stop sampling in the docked process",
                );
            }
            386 if !status.measuring && status.dock && status.running && normal() && aligned() => {
                self.click_game(
                    a,
                    &status,
                    Button::Bitwarden,
                    387,
                    "Open Bitwarden in split Play",
                );
            }
            387 if status.bitwarden && status.dock && status.running && normal() && aligned() => {
                self.click_game(
                    a,
                    &status,
                    Button::Bitwarden,
                    388,
                    "Close setup without installing",
                );
            }
            388 if !status.bitwarden && status.running && normal() && aligned() => {
                self.click_game(
                    a,
                    &status,
                    Button::Volume,
                    389,
                    "Open the docked game volume",
                );
            }
            389 if status.volume && status.running && normal() && aligned() => {
                self.click_game(
                    a,
                    &status,
                    Button::Volume,
                    390,
                    "Close volume and preserve both views",
                );
            }
            390 if !status.volume && status.dock && status.running && normal() && aligned() => {
                if !status.hits.contains_key(&Button::Close) {
                    self.end(a, "FAIL missing main Play close button");
                    return;
                }
                self.advance(338, "Try blocked AFK commands in the game process");
            }
            338 if status.dock && status.running && normal() => {
                self.click_game(
                    a,
                    &status,
                    Button::Pause,
                    339,
                    "Click manual Pause with AFK disabled",
                );
            }
            339 if status.paused && status.job == Some(10) && normal() => {
                self.click_game(
                    a,
                    &status,
                    Button::Focus,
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
                    Button::Focus,
                    342,
                    "Browser focus reduced the game to 25%. Focus the game again",
                );
            }
            342 if status.job == Some(75) && normal() && status.running => {
                event(Action::Split(split::Command::Main(true)));
                self.advance(365, "Choose Main + sides on the real browser pane");
            }
            365 if status.running
                && aligned()
                && normal()
                && a.split_plan()
                    .is_some_and(|p| p.main == Some(Pane::Tab(a.current().id))) =>
            {
                self.click_game(
                    a,
                    &status,
                    Button::FocusDock,
                    366,
                    "Click Play to promote it into the largest slot",
                );
            }
            366 if status.running
                && aligned()
                && normal()
                && a.split_plan().is_some_and(|p| p.main == Some(Pane::Play))
                && status.ticket == self.baseline =>
            {
                if self.click_main(a, Action::Split(split::Command::Focus(a.current().id))) {
                    self.advance(367, "Bring the normal pane back to main");
                }
            }
            367 if status.running
                && aligned()
                && normal()
                && a.split_plan()
                    .is_some_and(|p| p.main == Some(Pane::Tab(a.current().id))) =>
            {
                self.click_game(
                    a,
                    &status,
                    Button::FocusDock,
                    1100,
                    "Promote Play again before leaving it by keyboard",
                );
            }
            1100 if status.running
                && aligned()
                && normal()
                && a.split_plan().is_some_and(|p| p.main == Some(Pane::Play))
                && status.ticket == self.baseline =>
            {
                self.advance(1101, "Send F6 inside the docked Play process");
            }
            1101 if status.running
                && aligned()
                && normal()
                && status.ticket == self.baseline
                && a.split_plan()
                    .is_some_and(|p| p.main == Some(Pane::Tab(a.current().id))) =>
            {
                event(
                    a.prefs
                        .key_action(keys::Chord {
                            shift: true,
                            ..keys::key(0x75)
                        })
                        .unwrap(),
                );
                self.advance(
                    368,
                    "Shift+F6 restores Play as main without waking any other tab",
                );
            }
            368 if status.running
                && aligned()
                && normal()
                && a.split_plan().is_some_and(|p| p.main == Some(Pane::Play)) =>
            {
                self.click_game(
                    a,
                    &status,
                    Button::Settings,
                    343,
                    "Game is at 75%. Open game settings in its pane",
                );
            }
            343 if status.options && status.running && status.screen && normal() => {
                self.click_game(
                    a,
                    &status,
                    Button::Cpu,
                    344,
                    "Set manual 75% in the game process",
                );
            }
            344 if status.options && status.running && status.job == Some(75) && normal() => {
                self.click_game(a, &status, Button::Cpu, 345, "Choose the 50% CPU budget");
            }
            345 if status.job == Some(50) && normal() => {
                self.click_game(a, &status, Button::Settings, 346, "Return to the game");
            }
            346 if !status.options && status.running && status.job == Some(50) && normal() => {
                self.click_game(
                    a,
                    &status,
                    Button::PopOut,
                    347,
                    "Pop out the still-running game",
                );
            }
            347 if !status.dock
                && status.windowed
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
                if self.click_main(a, Action::AskClosePlay(peer.pid)) {
                    self.advance(
                        375,
                        "Use the Play sidebar X, require confirmation within the game",
                    );
                }
            }
            375 if status.confirming && normal() => {
                self.click_game(
                    a,
                    &status,
                    Button::Cancel,
                    376,
                    "Cancel keeps the running game",
                );
            }
            376 if status.running && status.ticket == self.baseline && normal() => {
                event(Action::Split(split::Command::Main(true)));
                self.advance(370, "Set a named main layout with Play");
            }
            370 if aligned() && status.running && a.main_split() && normal() => {
                if self.click_main(a, Action::Split(split::Command::FocusPlay(a.current().id))) {
                    self.advance(371, "Promote the game using its separate Play rail row");
                }
            }
            371 if aligned()
                && normal()
                && status.running
                && a.split_plan().is_some_and(|p| p.main == Some(Pane::Play)) =>
            {
                self.normal = game_area().unwrap();
                event(Action::ToggleRail);
                self.advance(350, "Collapse the rail while Play occupies the main slot");
            }
            350 if a.rail_width() < 100 && status.running && aligned() && normal() => {
                if !a.rail().play_is_main()
                    || a.hits.iter().any(|(_, cmd)| *cmd == Action::CloseCurrent)
                {
                    self.end(
                        a,
                        "FAIL compact close can hit the wrong tab while Play is main",
                    );
                    return;
                }
                if self.click_main(a, Action::AskClosePlay(peer.pid)) {
                    self.advance(379, "Compact close must ask the game for confirmation");
                }
            }
            379 if status.confirming && normal() => {
                self.click_game(a, &status, Button::Cancel, 384, "Cancel from inside Play");
                event(Action::ToggleRail);
            }
            384 if aligned()
                && normal()
                && status.running
                && a.rail_width() >= 100
                && game_area() == Some(self.normal) =>
            {
                if self.click_main(a, Action::Show(Panel::SaveSplit)) {
                    self.advance(372, "Name the mixed layout");
                }
            }
            372 if a.panel == Panel::SaveSplit => {
                self.advance(373, "Save only ordinary addresses and one Play marker");
                self.type_name(a, "Game and notes");
            }
            373 if a.panel == Panel::Groups(true) && a.saved().len() == 1 => {
                let g = &a.saved()[0];
                if g.name != "Game and notes"
                    || g.tabs.len() != 1
                    || g.tabs[0].url != a.tabs[0].url
                    || !g
                        .layout
                        .as_ref()
                        .is_some_and(|tree| tree.follows_focus() && tree.contains(Pane::Play))
                {
                    self.end(
                        a,
                        "FAIL saved split lost its shape or copied the Play source",
                    );
                    return;
                }
                self.snap(a, "saved-play-split");
                event(Action::Split(split::Command::Exit));
                self.advance(349, "Exit split from browser side");
            }
            349 if !status.dock
                && !a.game.paired
                && status.running
                && status.ticket == self.baseline
                && normal() =>
            {
                event(Action::OpenGroup(0));
                self.advance(
                    374,
                    "Manually open saved Play split and reuse the live game",
                );
            }
            374 if status.dock
                && aligned()
                && status.running
                && a.current().live()
                && !a.current().loading =>
            {
                if a.tabs.len() != 3
                    || a.tabs[0].ticket != self.ticket
                    || a.tabs[0].held_for_game
                    || a.current().held_for_game
                    || status.ticket != self.baseline
                    || Some(self.normal) != game_area()
                {
                    self.end(
                        a,
                        "FAIL changed the running game or browser when restoring the mixed split",
                    );
                    return;
                }
                self.ticket = a.current().ticket;
                self.advance(
                    369,
                    "Verify the saved layout and the original Play controller",
                );
            }
            369 if status.dock && status.running && aligned() && normal() => {
                self.click_game(
                    a,
                    &status,
                    Button::Close,
                    377,
                    "Click X on the main Play tab",
                );
            }
            377 if status.confirming && normal() => {
                self.click_game(
                    a,
                    &status,
                    Button::Confirm,
                    378,
                    "Confirm close of the game only",
                );
            }
            391 if status.dock
                && status.running
                && status.frames > 0
                && aligned()
                && a.current().live() =>
            {
                if a.tabs[0].ticket != self.ticket
                    || a.current().held_for_game
                    || a.tabs.len() != 4
                    || Some(self.normal) != game_area()
                {
                    self.end(
                        a,
                        "FAIL launching the saved Play slot changed the ordinary browser",
                    );
                    return;
                }
                unsafe {
                    let _ = PostMessageW(Some(peer.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                self.advance(
                    392,
                    "Fresh Play reused its own last game, leaving every browser tab intact",
                );
            }
            353 if status.dock && status.running && normal() && aligned() => {
                if !a.main_split() || game_area() != Some(self.normal) || a.sel != 0 {
                    self.end(
                        a,
                        "FAIL hosting a two-pane game changed the main divider or the other pane",
                    );
                    return;
                }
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
                self.click_game(
                    a,
                    &status,
                    Button::Settings,
                    360,
                    "Open settings in the game",
                );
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
                self.click_game(
                    a,
                    &status,
                    Button::Cpu,
                    362,
                    "Update the other window from the game",
                );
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
                    Button::Settings,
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
                event(Action::Configure(settings::Section::Shortcuts));
                self.advance(1102, "Check shortcut changes in the live Play process");
            }
            1102 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.section == settings::Section::Shortcuts)
                && status.next_binding == Some(keys::key(0x75)) =>
            {
                let index = crate::commands::COMMANDS
                    .iter()
                    .position(|c| c.action == Action::CyclePane(true))
                    .unwrap();
                post(a.hwnd, Event::Preference(Action::Bind(index)));
                self.advance(1103, "Select the Next split pane shortcut");
            }
            1103 if a.settings.as_ref().is_some_and(|w| w.capture.is_some()) => {
                Self::settings_key(a, VK_F8.0);
                self.advance(1104, "Reassign Next split pane to F8");
            }
            1104 if status.next_binding == Some(keys::key(0x77))
                && status.ticket == self.baseline
                && normal() =>
            {
                let index = crate::commands::COMMANDS
                    .iter()
                    .position(|c| c.action == Action::CyclePane(true))
                    .unwrap();
                if self.click_setting(a, Action::DefaultKey(index)) {
                    self.advance(1105, "Reset to F6 and wait for the game to see it");
                }
            }
            1105 if status.next_binding == Some(keys::key(0x75))
                && status.ticket == self.baseline
                && normal()
                && a.prefs.keys.is_empty() =>
            {
                Self::settings_key(a, VK_ESCAPE.0);
                self.advance(1106, "Close shortcut settings without disturbing the split");
            }
            1106 if status.running
                && normal()
                && a.settings.is_none()
                && status.dock
                && aligned() =>
            {
                event(Action::Split(split::Command::Main(true)));
                event(Action::Split(split::Command::Fill));
                self.advance(393, "Add the other two regular tabs next to Play");
            }
            393 | 394
                if a.split_tree()
                    .is_some_and(|tree| tree.count() == (self.phase - 389) as usize)
                    && !a.current().loading
                    && status.running =>
            {
                event(Action::Split(split::Command::Add(None)));
                event(Action::Go(format!(
                    "{}pane-{}",
                    self.server,
                    self.phase - 390
                )));
                self.advance(self.phase + 1, "Add a page to the mixed main layout");
            }
            395 if a.split_tree().is_some_and(|t| t.count() == 6)
                && !a.current().loading
                && status.running =>
            {
                Self::drag_bar(a, 1, 1600);
                self.advance(
                    396,
                    "Shrink the side containing Play below its full toolbar width",
                );
            }
            396 if status.running
                && status.dock
                && aligned()
                && status.size[0] < (280.0 * a.scale) as i32
                && status.ticket == self.baseline
                && a.tabs[0].ticket == self.ticket =>
            {
                self.click_game(
                    a,
                    &status,
                    Button::FocusDock,
                    397,
                    "Promote the compact Play pane with five other web pages open",
                );
            }
            397 if status.running
                && aligned()
                && status.screen
                && status.ticket == self.baseline
                && a.split_plan()
                    .is_some_and(|p| p.main == Some(Pane::Play) && p.panes.len() == 6) =>
            {
                let plan = a.split_plan().unwrap();
                if a.tabs
                    .iter()
                    .filter(|t| t.page.as_ref().is_some_and(|p| p.visible))
                    .count()
                    != 5
                    || a.tabs
                        .iter()
                        .filter_map(|t| plan.content(t.id).map(|area| (t, area)))
                        .any(|(tab, area)| {
                            !tab.page.as_ref().is_some_and(|p| {
                                p.check_bounds(area.pixels(a.scale))
                                    && p.check_profile(true, false, false, false)
                            })
                        })
                {
                    self.end(
                        a,
                        "FAIL six mixed slots did not contain five live ordinary controllers",
                    );
                    return;
                }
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
