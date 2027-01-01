//! Transfer, playback profiles, timers, tab audio and local music.
use super::*;

impl Probe {
    pub(super) fn features_probe(&mut self, a: &mut App, waited: u128) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        use player::Profile;
        match self.phase {
            70 => {
                let dir = a
                    .imports
                    .source_root
                    .join("Google/Chrome/User Data/Default");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("AccountBookmarks"),r#"{"roots":{"bar":{"name":"Studio","children":[{"url":"https://example.net/quiet","name":"Quiet notes"}]}}}"#).unwrap();
                for b in [
                    "Microsoft/Edge/User Data/Default",
                    "BraveSoftware/Brave-Browser/User Data/Profile 1",
                ] {
                    let other = a.imports.source_root.join(b);
                    fs::create_dir_all(&other).unwrap();
                    fs::copy(dir.join("AccountBookmarks"), other.join("Bookmarks")).unwrap();
                }
                event(Action::Import);
                self.advance(71, "Transfer setup");
            }
            71 if a.panel == Panel::Import => {
                self.snap(a, "transfer-guide");
                event(Action::FindSources);
                self.advance(72, "Manual profile discovery using fixtures");
            }
            72 if a.panel == Panel::Sources && a.imports.sources.len() == 3 => {
                self.snap(a, "sources");
                event(Action::UseSource(0));
                self.advance(73, "Read account bookmarks");
            }
            73 if a.panel == Panel::Preview => {
                if a.imports.archive.preview.as_ref().unwrap().counts != [1, 0, 0, 0, 0, 0]
                    || a.base.join("Imported.json").exists()
                {
                    self.end(a, "FAIL import preview");
                    return;
                }
                event(Action::ExitPanel);
                self.advance(74, "Canceled before writing");
            }
            74 if a.panel == Panel::Sources => {
                event(Action::UseSource(0));
                self.advance(75, "Reopen preview");
            }
            75 if a.panel == Panel::Preview => {
                event(Action::ImportSync);
                event(Action::Apply);
                self.advance(76, "Opt out of Library and import");
            }
            76 if a.panel == Panel::Archive && a.imports.archive.items.len() == 1 => {
                if !a.library.lock().unwrap().data.items.is_empty() {
                    self.end(a, "FAIL library opt-out");
                    return;
                }
                event(Action::ExitPanel);
                event(Action::Show(Panel::Tools));
                self.advance(77, "Tools");
            }
            77 if a.panel == Panel::Tools => {
                if !a.prefs.pinned.contains(&tools::Tool::Bitwarden)
                    || a.prefs.pinned.contains(&tools::Tool::Sync)
                {
                    self.end(a, "FAIL default pins");
                    return;
                }
                self.snap(a, "tools");
                if self.click_popup(a, Action::Show(Panel::Category(commands::Menu::Library))) {
                    self.advance(400, "Choose a tool category");
                }
            }
            155 if a.panel == Panel::Category(commands::Menu::Playback)
                && !a.prefs.pinned.contains(&tools::Tool::Volume) =>
            {
                let pins = model::Prefs::load(&a.base.join("Preferences.json")).pinned;
                if !pins.contains(&tools::Tool::Sync) || pins.contains(&tools::Tool::Volume) {
                    self.end(a, "FAIL pin persistence");
                    return;
                }
                self.snap(a, "tools-more");
                event(Action::Show(Panel::Addons));
                self.advance(156, "Open extensions folder");
            }
            156 if a.panel == Panel::Addons && a.extension_page().is_some() => {
                self.snap(a, "extensions-folder");
                event(Action::Pin(tools::Tool::Bitwarden));
                event(Action::Pin(tools::Tool::Bitwarden));
                event(Action::Go(self.server.clone()));
                self.advance(78, "Open two local tabs");
            }
            78 if a.current().live() && !a.current().loading => {
                event(Action::New);
                event(Action::Go(format!("{}silent", self.server)));
                self.advance(79, "Media fixture");
            }
            79 if a.tabs.len() == 2 && a.current().title == "Local silent recording" => {
                self.ticket = a.current().ticket;
                event(Action::Play);
                self.advance(80, "Enter Play with the same Chromium controller");
            }
            80 if a.player.is_some()
                && a.display.held()
                && !a.isolated
                && a.current().ticket == self.ticket
                && renderer_matches(a, true, false, false, false) =>
            {
                event(Action::Show(Panel::Profiles));
                self.advance(81, "Inline profiles");
            }
            81 if a.panel == Panel::Profiles => {
                self.snap(a, "inline-play");
                if a.afk_available()
                    || a.hits.iter().any(|(_, cmd)| cmd.requires_standalone_play())
                    || a.popup
                        .as_ref()
                        .is_none_or(|p| p.offers_afk() || !p.in_front(a.hwnd))
                    || !renderer_matches(a, true, false, false, false)
                {
                    self.end(a, "FAIL AFK or timer offered in inline Play");
                    return;
                }
                event(Action::ExitPanel);
                event(Action::AfkKey);
                event(Action::SetProfile(Profile::Afk));
                event(Action::Timer(player::TimerCommand::Open));
                self.advance(
                    82,
                    "Inline Play rejects AFK shortcuts, profile and timer commands",
                );
            }
            82 if a.panel == Panel::Page
                && !a.resting()
                && a.display.held()
                && a.player.as_ref().is_some_and(|p| p.countdown.is_none())
                && renderer_matches(a, true, false, false, false) =>
            {
                event(Action::SetProfile(Profile::Pause));
                self.advance(83, "Pause remains available by choice");
            }
            83 if a.resting()
                && !a.display.held()
                && renderer_matches(a, false, true, true, true) =>
            {
                if a.hits.iter().any(|(_, cmd)| cmd.requires_standalone_play()) {
                    self.end(a, "FAIL inline pause exposes AFK");
                    return;
                }
                self.snap(a, "inline-pause");
                event(Action::Play);
                self.advance(84, "Browse while the game is paused");
            }
            84 if a.player.is_none()
                && a.sel == 0
                && a.tabs[1].parked == Some(Profile::Pause)
                && renderer_matches(a, true, false, false, false) =>
            {
                event(Action::Select(a.tabs[1].id));
                self.advance(530, "Return to the same paused game");
            }
            530 if a.resting()
                && a.current().ticket == self.ticket
                && a.timer_voice.rendered == 0 =>
            {
                event(Action::SetProfile(Profile::Focus));
                self.advance(535, "Resume the same controller with no alarm");
            }
            535 if a.player.as_ref().is_some_and(|p| p.mode == Profile::Focus)
                && a.current().ticket == self.ticket
                && renderer_matches(a, true, false, false, false) =>
            {
                event(Action::Play);
                self.advance(85, "Resume and return without navigating");
            }
            85 if a.player.is_none()
                && a.sel == 1
                && a.current().ticket == self.ticket
                && renderer_matches(a, true, false, false, false) =>
            {
                event(Action::Show(Panel::Volume));
                event(Action::Sound(music::Control::Boost));
                event(Action::Sound(music::Control::Level(500)));
                self.advance(86, "Request page volume boost for silent audio");
            }
            86 if waited > 1250 => {
                if !a.popup.as_ref().is_some_and(|p| p.in_front(a.hwnd))
                    || !renderer_matches(a, true, false, false, false)
                {
                    self.end(a, "FAIL video popup must be above a visible page");
                    return;
                }
                if a.current().applied != 500 {
                    self.end(
                        a,
                        &format!(
                            "FAIL media graph callback {:?} {:?}",
                            a.current().applied,
                            a.toast
                        ),
                    );
                    return;
                }
                self.snap(a, "video-volume");
                event(Action::Sound(music::Control::Boost));
                event(Action::Show(Panel::Music));
                self.advance(87, "500% Web Audio graph confirmed");
            }
            87 if a.current().applied == 100 && a.panel == Panel::Music => {
                let file = Self::silent_recording(a);
                if let Err(e) = a.music.play_files(vec![file.clone(), file]) {
                    self.end(a, &format!("FAIL {e}"));
                    return;
                }
                event(Action::Sound(music::Control::Boost));
                event(Action::Sound(music::Control::Level(500)));
                self.advance(88, "Play two silent WAV fixtures");
            }
            88 if a.music.position().as_millis() > 200 && a.music.volume.level == 500 => {
                if !a.popup.as_ref().is_some_and(|p| p.in_front(a.hwnd))
                    || !renderer_matches(a, true, false, false, false)
                {
                    self.end(a, "FAIL music popup must keep current page live");
                    return;
                }
                self.snap(a, "music");
                event(Action::Sound(music::Control::Step(1)));
                event(Action::Sound(music::Control::Seek(10)));
                event(Action::Sound(music::Control::Toggle));
                self.advance(89, "Seek, next and pause");
            }
            89 if !a.music.playing() && a.music.index == 1 && a.music.position().as_secs() >= 9 => {
                event(Action::Sound(music::Control::Clear));
                event(Action::ExitPanel);
                event(Action::Play);
                event(Action::CloseCurrent);
                event(Action::Apply);
                self.advance(94, "Close only the game");
            }
            _ => {}
        }
    }
}
