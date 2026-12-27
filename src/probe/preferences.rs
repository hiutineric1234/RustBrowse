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
            405 if showing(S::Appearance) => {
                self.snap_settings(a, "settings-appearance");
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
