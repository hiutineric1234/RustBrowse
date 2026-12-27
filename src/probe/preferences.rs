use super::*;
use settings::Section as S;
impl Probe {
    pub(super) fn settings_key(a: &App, key: u16) {
        let window = a.settings.as_ref().unwrap();
        unsafe {
            let _ = PostMessageW(
                Some(window.hwnd),
                WM_KEYDOWN,
                WPARAM(key as usize),
                LPARAM(1),
            );
        }
    }
    pub(super) fn click_setting(&mut self, a: &App, action: Action) -> bool {
        let Some(w) = a.settings.as_ref() else {
            self.end(a, "FAIL settings window missing");
            return false;
        };
        let Some(area) = w
            .hits
            .iter()
            .find_map(|(area, k)| (*k == action).then_some(*area))
        else {
            self.end(a, &format!("FAIL settings control missing {action:?}"));
            return false;
        };
        Self::click_area(w.hwnd, area, w.scale());
        true
    }
    pub(super) fn snap_settings(&mut self, a: &App, name: &str) {
        let w = a.settings.as_ref().unwrap();
        unsafe {
            capture(w.hwnd, &self.folder.join(format!("{name}.bmp")));
        }
    }
    pub(super) fn settings_probe(&mut self, a: &App) {
        use player::{TimerCommand as C, Tone};
        let timer = a
            .settings
            .as_ref()
            .map(|w| w.play.timer)
            .unwrap_or_default();
        let showing = |section: S| {
            a.settings.as_ref().is_some_and(|w| {
                w.section == section
                    && unsafe {
                        IsWindowVisible(w.hwnd).as_bool()
                            && GetWindow(w.hwnd, GW_OWNER).ok() == Some(a.hwnd)
                    }
            })
        };
        let tools = |menu| Action::Show(Panel::Category(menu));
        let prefs = |section| Action::Configure(section);
        match self.phase {
            400 if a.panel == Panel::Category(commands::Menu::Library) => {
                self.snap(a, "category-library");
                if self.click_popup(a, Action::Pin(tools::Tool::Sync)) {
                    self.advance(401, "Pin Sync from Library");
                }
            }
            401 if a.prefs.pinned.contains(&tools::Tool::Sync) => {
                if self.click_popup(a, Action::Show(Panel::Tools)) {
                    self.advance(402, "Return to the compact root menu");
                }
            }
            402 if a.panel == Panel::Tools => {
                if self.click_popup(a, prefs(S::General)) {
                    self.advance(403, "Open the native Settings window");
                }
            }
            403 if showing(S::General) => {
                self.snap_settings(a, "settings-general");
                if self.click_setting(a, Action::SetSearch(model::Search::Google)) {
                    self.advance(404, "Choose Google from Settings");
                }
            }
            404 if a.prefs.search == model::Search::Google => {
                if self.click_setting(a, prefs(S::Appearance)) {
                    self.advance(405, "Open appearance settings");
                }
            }
            405 if showing(S::Appearance) && a.prefs.large_text && a.prefs.tool_names => {
                self.snap_settings(a, "settings-appearance");
                if self.click_setting(a, Action::ToggleTextSize) {
                    self.advance(750, "Use the original browser text size");
                }
            }
            750 if !a.prefs.large_text => {
                self.snap_settings(a, "settings-appearance-small");
                if self.click_setting(a, Action::ToggleTextSize) {
                    self.advance(751, "Restore larger browser text");
                }
            }
            751 if a.prefs.large_text => {
                if self.click_setting(a, Action::ToggleToolNames) {
                    self.advance(752, "Hide the extra tool names");
                }
            }
            752 if !a.prefs.tool_names => {
                self.snap(a, "toolbar-compact");
                if self.click_setting(a, Action::ToggleToolNames) {
                    self.advance(753, "Restore labeled buttons");
                }
            }
            753 if showing(S::Appearance) && a.prefs.tool_names => {
                if !model::Prefs::read(&a.base.join("Preferences.json"))
                    .is_ok_and(|p| p.large_text && p.tool_names)
                {
                    self.end(a, "FAIL appearance preferences were not saved");
                    return;
                }
                if self.click_setting(a, Action::TogglePeek) {
                    self.advance(406, "Toggle tab hover off");
                }
            }
            406 if !a.prefs.hover_tabs => {
                if self.click_setting(a, Action::TogglePeek) {
                    self.advance(407, "Restore hover behavior");
                }
            }
            407 if a.prefs.hover_tabs => {
                if self.click_setting(a, prefs(S::Toolbar)) {
                    self.advance(408, "Toolbar preferences");
                }
            }
            408 if showing(S::Toolbar) => {
                self.snap_settings(a, "settings-toolbar");
                post(a.hwnd, Event::Preference(Action::Scroll(5)));
                self.advance(409, "Scroll without scrolling the browser");
            }
            409 if a.settings.as_ref().is_some_and(|w| w.scroll == 5) => {
                if self.click_setting(a, prefs(S::Performance)) {
                    self.advance(410, "Performance options");
                }
            }
            410 if showing(S::Performance) => {
                self.snap_settings(a, "settings-performance");
                if self.click_setting(a, prefs(S::Play)) {
                    self.advance(416, "Open Play settings without leaving Settings");
                }
            }
            416 if showing(S::Play) => {
                self.snap_settings(a, "settings-play");
                if self.click_setting(a, Action::Timer(C::Open)) {
                    self.advance(419, "Open timer defaults");
                }
            }
            419 if showing(S::AfkTimer) => {
                self.snap_settings(a, "settings-timer");
                if self.click_setting(a, Action::Timer(C::Tone(Tone::Glass))) {
                    self.advance(420, "Select Glass");
                }
            }
            420 if timer.alarm.tone == Tone::Glass => {
                if self.click_setting(a, Action::Timer(C::Volume(-5))) {
                    self.advance(421, "Reduce the alert gain");
                }
            }
            421 if timer.alarm.level == 75 => {
                if self.click_setting(a, Action::Timer(C::Repeats)) {
                    self.advance(422, "Change repeats");
                }
            }
            422 if timer.alarm.plays == 1 => {
                if self.click_setting(a, Action::Timer(C::Preset(1800))) {
                    self.advance(423, "Set a 30-minute default");
                }
            }
            423 if timer.seconds == 1800 => {
                if self.click_setting(a, Action::Timer(C::Save)) {
                    self.advance(424, "Save the draft without starting AFK");
                }
            }
            424 if showing(S::Play) => {
                let game = player::Player::new(&a.base.join("Play"));
                if game.options.timer != timer
                    || timer.alarm.tone != Tone::Glass
                    || timer.alarm.level != 75
                    || timer.seconds != 1800
                    || timer.alarm.plays != 1
                    || game.countdown.is_some()
                    || a.player.is_some()
                    || player::Player::new(&a.base).options.timer != player::Timer::default()
                {
                    self.end(a, "FAIL incorrect saved timer defaults");
                    return;
                }
                if self.click_setting(a, Action::AfkTrigger) {
                    self.advance(417, "Choose automatic AFK on minimize");
                }
            }
            417 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.play.trigger == player::Trigger::Minimize) =>
            {
                if self.click_setting(a, Action::AutoFull) {
                    self.advance(418, "Enable full screen for the next standalone game");
                }
            }
            418 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.play.fullscreen_on_start) =>
            {
                let saved = player::Player::new(&a.base.join("Play"));
                if !saved.options.fullscreen_on_start
                    || saved.options.trigger != player::Trigger::Minimize
                    || player::Player::new(&a.base).options.fullscreen_on_start
                {
                    self.end(a, "FAIL separate Play preference storage");
                    return;
                }
                Self::settings_key(a, VK_ESCAPE.0);
                self.advance(411, "Dismiss only the settings window");
            }
            411 if a.settings.is_none() && a.panel == Panel::Page => {
                if self.click_main(a, Action::Show(Panel::Tools)) {
                    self.advance(412, "Open the grouped menu again");
                }
            }
            412 if a.panel == Panel::Tools => {
                if self.click_popup(a, tools(commands::Menu::Playback)) {
                    self.advance(413, "Open Play and media");
                }
            }
            413 if a.panel == Panel::Category(commands::Menu::Playback) => {
                if self.click_popup(a, Action::Pin(tools::Tool::Volume)) {
                    self.advance(155, "Unpin Volume through the group");
                }
            }
            _ => {}
        }
    }
}
