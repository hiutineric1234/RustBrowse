//! Exercise the actual WebView2 process-to-frame mapping, not a fabricated
//! PID list. A normal tab, a parked AFK page and an active game coexist.
use super::*;
use crate::{commands::Menu, player::Profile, state::usage::Target};

pub(super) fn ready(a: &App, n: usize) -> bool {
    a.panel == Panel::GameUsage
        && a.usage.rows.len() == n
        && a.usage.rows.iter().all(|r| {
            r.report.is_some_and(|m| {
                m.mib.is_some_and(|x| x > 0) && m.cpu.is_some_and(|x| x <= 1000) && !m.partial
            })
        })
}
pub(super) fn log_readings(a: &App, file: &mut File) {
    for row in &a.usage.rows {
        let _ = writeln!(
            file,
            "{:?} {:?}, shared {} {:?}",
            row.target, row.mode, row.shared, row.report
        );
    }
}
impl Probe {
    pub(super) fn usage_probe(&mut self, a: &App) {
        let event = |cmd| post(a.hwnd, Event::Action(cmd));
        let show = Action::Show(Panel::GameUsage);
        let playback = Panel::Category(Menu::Playback);
        let same = || a.current().ticket == self.ticket && a.current().live();
        let parked = |i: usize| {
            a.tabs[i].parked == Some(Profile::Afk)
                && a.tabs[i]
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_profile(false, true, true, false))
        };
        let frames = a
            .current()
            .title
            .strip_prefix("Orbit frame ")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        match self.phase {
            670 => {
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(671, "Start an ordinary tab on a clean profile");
            }
            671 if a.current().title == "Weekend reading" => {
                event(Action::New);
                event(Action::Go(format!("{}pane-2", self.server)));
                self.advance(672, "Open the first inline game");
            }
            672 if a.current().title == "Project notebook" => {
                event(Action::Play);
                event(Action::SetProfile(Profile::Afk));
                event(Action::Play);
                self.advance(673, "Park the first game in AFK and return to the browser");
            }
            673 if a.sel == 0 && parked(1) => {
                event(Action::New);
                event(Action::Go(format!("{}motion", self.server)));
                self.advance(674, "Open a second game");
            }
            674 if frames > 2 => {
                self.ticket = a.current().ticket;
                event(Action::Play);
                self.advance(675, "Keep the second game in Focus");
            }
            675 if same() && a.player.is_some() && a.display.held() => {
                if a.usage.next.is_some() {
                    self.end(a, "FAIL background monitoring before opening the panel");
                    return;
                }
                self.baseline = frames;
                if self.click_main(a, show) {
                    self.advance(676, "Read game CPU and RAM while frames keep rendering");
                }
            }
            676 if ready(a, 2) && frames > self.baseline && same() && parked(1) => {
                log_readings(a, &mut self.log);
                if a.usage.rows[0].target != Target::Tab(a.current().id)
                    || a.usage.rows[1].target != Target::Tab(a.tabs[1].id)
                    || a.usage.rows[1].mode != Some(Profile::Afk)
                    || !a.display.held()
                {
                    self.end(a, "FAIL game attribution or focus changed");
                    return;
                }
                self.snap(a, "game-usage-tabs");
                if self.click_popup(a, Action::ExitPanel) {
                    self.advance(677, "Dismiss and stop sampling");
                }
            }
            676 if self.since.elapsed() > Duration::from_secs(7) => {
                log_readings(a, &mut self.log);
                let frames: Vec<_> = a
                    .tabs
                    .iter()
                    .map(|t| (t.id, t.page.as_ref().and_then(|p| p.main_frame())))
                    .collect();
                let _ = writeln!(self.log, "Frame ids: {frames:?}, panel {:?}", a.panel);
                self.snap(a, "usage-failure");
                self.end(a, "FAIL did not receive renderer measurements");
            }
            677 if a.panel == Panel::Page
                && a.usage.next.is_none()
                && a.usage.rows.is_empty()
                && same() =>
            {
                event(Action::SetProfile(Profile::Afk));
                event(Action::Show(Panel::FindTabs));
                self.advance(678, "Switch from a second AFK game using tab search");
            }
            678 if a.panel == Panel::FindTabs && a.resting() => {
                self.advance(679, "Search and submit directly from the editor");
                self.type_name(a, "Weekend reading");
            }
            679 if a.panel == Panel::Page
                && a.sel == 0
                && a.tabs.len() == 3
                && parked(1)
                && parked(2) =>
            {
                if self.click_main(a, Action::Show(Panel::Tools)) {
                    self.advance(680, "Open the main menu");
                }
            }
            680 if a.panel == Panel::Tools => {
                if self.click_popup(a, Action::Show(playback)) {
                    self.advance(681, "Find the Play and media group");
                }
            }
            681 if a.panel == playback => {
                self.snap(a, "usage-menu");
                if self.click_popup(a, show) {
                    self.advance(682, "Check both parked renderers while browsing");
                }
            }
            682 if ready(a, 2) && parked(1) && parked(2) && !a.display.held() => {
                log_readings(a, &mut self.log);
                self.snap(a, "game-usage-parked");
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_MINIMIZE);
                }
                self.advance(683, "Minimize with a live usage popup");
            }
            683 if a.minimized && a.usage.next.is_none() && a.usage.rows.is_empty() => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_RESTORE);
                }
                self.advance(684, "Confirm the timer and samples were cleared");
            }
            684 if !a.minimized => {
                event(Action::ExitPanel);
                self.advance(685, "Close the monitor after restore");
            }
            685 if a.usage.next.is_none() && a.usage.rows.is_empty() && parked(1) && parked(2) => {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
