//! Sidebar, search, home shortcuts, window modes and key bindings.
use super::*;

impl Probe {
    pub(super) fn customization_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        let bitwarden_key = || {
            commands::COMMANDS
                .iter()
                .position(|c| c.tool == tools::Tool::Bitwarden)
                .unwrap()
        };
        let setting = |action| post(hwnd, Event::Preference(action));
        let binding = a.settings.as_ref().and_then(|w| w.capture);
        match self.phase {
            94 if a.tabs.len() == 1
                && a.player.is_none()
                && a.music.count() == 0
                && a.current().live() =>
            {
                if a.rail_width() < 180
                    || !a
                        .current()
                        .page
                        .as_ref()
                        .is_some_and(|p| p.check_bounds(a.bounds()))
                {
                    self.end(a, "FAIL expanded tabs bounds");
                    return;
                }
                event(Action::ToggleRail);
                self.advance(141, "Expanded vertical tabs clear of Chromium");
            }
            141 if a.rail_width() == 56
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_bounds(a.bounds())) =>
            {
                event(Action::New);
                self.advance(142, "Compact vertical tabs and renderer bounds");
            }
            142 if a.home() => {
                self.snap(a, "compact-tabs");
                event(Action::ToggleRail);
                event(Action::Show(Panel::Search));
                self.advance(143, "Home with compact tabs");
            }
            143 if a.panel == Panel::Search && a.prefs.search == model::Search::Google => {
                self.snap(a, "search");
                event(Action::SetSearch(model::Search::DuckDuckGo));
                event(Action::EditSite(None));
                self.advance(144, "Google by default, choose DuckDuckGo");
            }
            144 if matches!(a.panel, Panel::SiteAddress(None))
                && unsafe { IsWindowVisible(a.edit) }.as_bool() =>
            {
                edit::set(a.edit, "example.org/notes", "");
                self.snap(a, "add-site");
                event(Action::Submit);
                self.advance(145, "Enter new website");
            }
            145 if matches!(a.panel, Panel::SiteName(..)) => {
                edit::set(a.edit, "My notes", "");
                event(Action::Submit);
                self.advance(146, "Name the shortcut");
            }
            146 if a.panel == Panel::Page && a.prefs.sites.len() == 5 => {
                let saved = model::Prefs::load(&a.base.join("Preferences.json"));
                if saved.search != model::Search::DuckDuckGo
                    || saved.sites[4].title != "My notes"
                    || saved.sites[4].url != "https://example.org/notes"
                    || saved.compact_tabs
                {
                    self.end(a, "FAIL saved search or shortcut");
                    return;
                }
                event(Action::Dismiss);
                self.advance(147, "Custom sites and search persisted");
            }
            147 => {
                self.snap(a, "custom-home");
                event(Action::Show(Panel::Sites));
                event(Action::MoveSite(4, -1));
                self.advance(148, "Move shortcut up");
            }
            148 if a.panel == Panel::Sites && a.prefs.sites[3].title == "My notes" => {
                self.snap(a, "sites");
                event(Action::EditSite(Some(3)));
                self.advance(149, "Reordered sites");
            }
            149 if a.panel == Panel::SiteAddress(Some(3)) => {
                event(Action::Submit);
                self.advance(150, "Keep existing address");
            }
            150 if matches!(a.panel, Panel::SiteName(Some(3), _)) => {
                edit::set(a.edit, "Notebook", "");
                event(Action::Submit);
                self.advance(151, "Rename shortcut");
            }
            151 if a.prefs.sites[3].title == "Notebook" => {
                event(Action::Show(Panel::RemoveSite(3)));
                event(Action::Apply);
                event(Action::ExitPanel);
                event(Action::SetSearch(model::Search::Google));
                for _ in 0..a.rail_slots() + 2 {
                    event(Action::New);
                }
                self.advance(152, "Remove shortcut, restore Google, overflow tabs");
            }
            152 if a.first > 0 && a.prefs.sites.len() == 4 => {
                event(Action::ScrollRail(-99));
                self.advance(153, "Scroll vertical list independently");
            }
            153 if a.first == 0 && a.sel > 0 => {
                event(Action::Select(a.tabs[0].id));
                self.advance(154, "Return to first page");
            }
            154 if a.sel == 0 && a.current().live() => {
                self.normal = screen::visible_bounds(a.hwnd).unwrap();
                self.ticket = a.current().ticket;
                Self::key(a, VK_F10.0);
                self.advance(157, "F10 borderless");
            }
            157 if a.fullscreen.as_ref().is_some_and(|s| s.borderless) => {
                if self.normal != screen::visible_bounds(a.hwnd).unwrap()
                    || a.header() != 0
                    || a.rail_width() != 0
                    || !a
                        .current()
                        .page
                        .as_ref()
                        .is_some_and(|p| p.check_bounds(a.bounds()))
                    || !unsafe { screen::is_frameless(a.hwnd) }
                {
                    self.end(a, "FAIL frameless window geometry");
                    return;
                }
                Self::key(a, VK_F11.0);
                self.advance(
                    158,
                    "Frameless preserved window bounds, switching to full screen",
                );
            }
            158 if Self::covers_screen(a) => {
                Self::key(a, VK_F10.0);
                self.advance(159, "Return from F11 to F10");
            }
            159 if a.fullscreen.as_ref().is_some_and(|s| s.borderless)
                && self.normal == screen::visible_bounds(a.hwnd).unwrap() =>
            {
                Self::key(a, VK_ESCAPE.0);
                self.advance(160, "Escape restores window");
            }
            160 if a.fullscreen.is_none()
                && a.current().ticket == self.ticket
                && self.normal == screen::visible_bounds(a.hwnd).unwrap()
                && a.rail_width() > 0 =>
            {
                event(Action::Configure(settings::Section::Shortcuts));
                setting(Action::Bind(bitwarden_key()));
                self.advance(161, "Select a command to bind");
            }
            161 if binding == Some(bitwarden_key()) => {
                self.snap_settings(a, "keyboard-shortcuts");
                Self::settings_key(a, VK_F10.0);
                self.advance(162, "Try an existing shortcut");
            }
            162 if binding == Some(bitwarden_key())
                && a.settings.as_ref().is_some_and(|w| w.message.is_some())
                && a.fullscreen.is_none() =>
            {
                Self::settings_key(a, VK_F8.0);
                self.advance(163, "Assign F8 to Bitwarden");
            }
            163 if binding.is_none()
                && a.settings
                    .as_ref()
                    .is_some_and(|w| w.section == settings::Section::Shortcuts) =>
            {
                if model::Prefs::load(&a.base.join("Preferences.json"))
                    .key_action(keys::Chord::read(0x77))
                    != Some(Action::Bitwarden)
                {
                    self.end(a, "FAIL saved binding");
                    return;
                }
                if self.click_setting(
                    a,
                    Action::BrowseKeys(settings::KeyNav::Filter(settings::Filter::Custom)),
                ) {
                    self.advance(1120, "Filter to just the customized command");
                }
            }
            1120 if a.settings.as_ref().is_some_and(|w| {
                w.filter == settings::Filter::Custom
                    && w.hits
                        .iter()
                        .any(|(_, h)| *h == Action::DefaultKey(bitwarden_key()))
            }) =>
            {
                let w = a.settings.as_ref().unwrap();
                if w.hits
                    .iter()
                    .filter(|(_, op)| matches!(op, Action::Bind(_)))
                    .count()
                    != 1
                {
                    self.end(a, "FAIL unexpected custom shortcut count");
                    return;
                }
                self.snap_settings(a, "shortcuts-custom");
                Self::settings_key(a, VK_RIGHT.0);
                self.advance(1121, "Right wraps to all shortcut categories");
            }
            1121 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.filter == settings::Filter::All) =>
            {
                Self::settings_key(a, VK_RIGHT.0);
                self.advance(1122, "Select tab and split commands");
            }
            1122 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.filter == settings::Filter::Tabs) =>
            {
                Self::settings_key(a, VK_END.0);
                self.advance(1123, "Reveal the last filtered row by keyboard");
            }
            1123 if a.settings.as_ref().is_some_and(|w| w.focused.is_some()) => {
                let w = a.settings.as_ref().unwrap();
                let id = w.focused.unwrap();
                if !w.hits.iter().any(|(_, op)| *op == Action::Bind(id))
                    || !w.filter.includes(&commands::COMMANDS[id], &a.prefs)
                {
                    self.end(a, "FAIL selected command hidden by filtered scrolling");
                    return;
                }
                self.snap_settings(a, "shortcuts-tabs");
                Self::settings_key(a, VK_UP.0);
                self.advance(1124, "Move one command up in the filtered list");
            }
            1124 if a.settings.as_ref().is_some_and(|w| w.focused.is_some()) => {
                Self::settings_key(a, VK_RETURN.0);
                self.advance(1125, "Enter starts capture on the highlighted command");
            }
            1125 if binding.is_some()
                && a.settings.as_ref().is_some_and(|w| w.focused == binding) =>
            {
                Self::settings_key(a, VK_ESCAPE.0);
                self.advance(1126, "Escape cancels capture without touching bindings");
            }
            1126 if binding.is_none() && a.prefs.keys.len() == 1 => {
                Self::settings_key(a, VK_ESCAPE.0);
                self.advance(415, "Return to the page without reloading");
            }
            415 if a.settings.is_none() && a.current().ticket == self.ticket => {
                Self::key(a, VK_F8.0);
                self.advance(164, "Use the new binding");
            }
            164 if a.panel == Panel::Bitwarden => {
                event(Action::ExitPanel);
                event(Action::Configure(settings::Section::Shortcuts));
                setting(Action::Bind(bitwarden_key()));
                self.advance(165, "Capture again");
            }
            165 if binding == Some(bitwarden_key()) => {
                Self::settings_key(a, VK_DELETE.0);
                self.advance(166, "Clear binding");
            }
            166 if binding.is_none()
                && a.prefs
                    .binding(&commands::COMMANDS[bitwarden_key()])
                    .is_none() =>
            {
                setting(Action::DefaultKey(bitwarden_key()));
                self.advance(167, "Restore binding");
            }
            167 if a.prefs.keys.is_empty() => self.end(a, "PASS"),
            _ => {}
        }
    }
}
