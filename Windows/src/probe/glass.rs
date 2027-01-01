//! Offline smoke test. Exercise the same buttons in an inline and an isolated
//! Play window. The only extension is a temporary MV3 fixture on loopback.
use super::*;
use crate::{music::Control, player::Profile};

impl Probe {
    fn drag_game_volume(&mut self, a: &App, from: u16, to: u16) -> bool {
        let Some(pop) = a.popup.as_ref().filter(|p| p.in_front(a.hwnd)) else {
            self.end(a, "FAIL volume panel hidden");
            return false;
        };
        let Some((start, end)) = pop.slider_stop(from).zip(pop.slider_stop(to)) else {
            self.end(a, "FAIL missing volume track");
            return false;
        };
        Self::point(pop.hwnd, WM_LBUTTONDOWN, start.mid(), start.cy(), a.scale);
        Self::drag_to(pop.hwnd, end.mid(), end.cy(), a.scale);
        Self::point(pop.hwnd, WM_LBUTTONUP, end.mid(), end.cy(), a.scale);
        true
    }

    pub(super) fn glass_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let send = |cmd| post(hwnd, Event::Action(cmd));
        let page = a.current();
        let level = |n| Action::Sound(Control::Level(n));
        let ready = |n| page.volume.level == n && page.applied == n;
        let focus = |muted| {
            page.page
                .as_ref()
                .is_some_and(|p| p.check_profile(true, false, muted, false))
        };
        let suffix = if a.isolated { "isolated" } else { "inline" };
        if (854..=877).contains(&self.phase)
            && (a.tabs.len() != 1
                || page.ticket != self.ticket
                || a.player.is_none()
                || page.loading)
        {
            self.end(a, "FAIL game or Play controller changed");
            return;
        }
        match self.phase {
            850 => {
                if a.prefs.oled {
                    send(Action::ToggleOled);
                }
                self.advance(851, "Enable non-OLED browser appearance");
            }
            851 if !a.prefs.oled => {
                if !a.isolated {
                    self.snap(a, "liquid-home");
                    let Some(key) = self.target_main(a, Action::Bitwarden) else {
                        return;
                    };
                    a.hover = Some(Action::Bitwarden);
                    a.move_light(Some((key.mid(), key.cy() - 5)), false);
                    a.refresh_toolbar(0, a.w);
                }
                self.advance(852, "Let toolbar light settle");
            }
            852 => {
                if !a.isolated {
                    let Some(key) = self.target_main(a, Action::Bitwarden) else {
                        return;
                    };
                    if a.colors.glass()
                        && a.windual.motion()
                        && a.active
                        && !a
                            .toolbar_highlight()
                            .is_some_and(|h| h.x == key.mid() && h.intensity == 1.)
                    {
                        self.end(a, "FAIL hover light did not settle");
                        return;
                    }
                    self.snap(a, "liquid-hover");
                    a.hover = None;
                    a.move_light(None, false);
                }
                send(Action::Go(format!("{}web-audio", self.server)));
                self.advance(853, "Load silent Web Audio fixture");
            }
            853 if !page.loading && page.title == "Mixer 100" => {
                if a.toolbar_highlight().is_some() {
                    self.end(a, "FAIL stale hover light");
                    return;
                }
                self.ticket = page.ticket;
                if !a.isolated {
                    send(Action::Play);
                }
                self.advance(854, "Enter Play with the existing Web Audio mixer");
            }
            854 if focus(false) => {
                self.snap(a, &format!("play-tools-{suffix}"));
                if self.click_main(a, Action::Show(Panel::Volume)) {
                    self.advance(855, "Open volume from Play");
                }
            }
            855 if a.panel == Panel::Volume => {
                if self.drag_game_volume(a, 100, 40) {
                    self.advance(856, "Drag the slider from 100% to 40%");
                }
            }
            856 if ready(40) && page.title == "Mixer 40" && focus(false) => {
                self.snap(a, &format!("game-audio-{suffix}"));
                if self.drag_game_volume(a, 40, 0) {
                    self.advance(857, "Actual game gain is 40%, mute via WebView2");
                }
            }
            857 if ready(0) && focus(true) => {
                send(Action::ExitPanel);
                send(Action::SetProfile(if a.isolated {
                    Profile::Afk
                } else {
                    Profile::Pause
                }));
                self.advance(858, "Temporarily hide a user-muted game");
            }
            858 if a.resting()
                && page
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_profile(false, true, true, !a.isolated)) =>
            {
                send(Action::SetProfile(Profile::Focus));
                self.advance(859, "Return to Focus");
            }
            859 if ready(0) && focus(true) => {
                if self.click_main(a, Action::Show(Panel::Volume)) {
                    self.advance(860, "Preserved the original tab mute");
                }
            }
            860 if a.panel == Panel::Volume => {
                if self.click_popup(a, level(100)) {
                    self.advance(861, "Reset gain");
                }
            }
            861 if ready(100) && page.title == "Mixer 100" && focus(false) => {
                send(Action::ExitPanel);
                self.advance(862, "Verified both the game mixer and native unmute");
            }
            862 if a.panel == Panel::Page => {
                if self.click_main(a, Action::Bitwarden) {
                    self.advance(863, "Open the Play key button");
                }
            }
            863 if a.panel == Panel::Bitwarden => {
                self.snap(a, &format!("play-setup-{suffix}"));
                if a.prefs.bitwarden_id.is_some() || a.isolated != a.base.ends_with("Play") {
                    self.end(a, "FAIL unexpected extension profile");
                    return;
                }
                let dir = a.base.join("test-extension");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("manifest.json"),r#"{"manifest_version":3,"name":"Offline Play fixture","version":"1.0","action":{"default_popup":"panel.html"},"content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["page.js"],"run_at":"document_end"}]}"#).unwrap();
                fs::write(
                    dir.join("page.js"),
                    "document.documentElement.dataset.fixture='yes';",
                )
                .unwrap();
                fs::write(
                    dir.join("panel.html"),
                    "<title>Test extension</title><h1>Offline fixture</h1>",
                )
                .unwrap();
                a.set_panel(Panel::DownloadBitwarden);
                a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .install_bitwarden(hwnd, &dir)
                    .unwrap();
                self.advance(
                    864,
                    "Installed offline fixture using the managed extension API",
                );
            }
            864 if a.panel == Panel::Vault && a.extensions.vault.is_some() && focus(false) => {
                if !a.popup.as_ref().is_some_and(|p| p.in_front(hwnd)) {
                    self.end(a, "FAIL extension panel is behind the game");
                    return;
                }
                send(Action::ExitPanel);
                self.advance(865, "Extension panel appeared above the game");
            }
            865 if a.panel == Panel::Page && a.extensions.vault.is_none() => {
                self.normal = Self::window(a);
                send(Action::Borderless);
                self.advance(866, "Enter F10");
            }
            866 if a.fullscreen.is_some() => {
                if self.click_control(a, Action::Bitwarden) {
                    self.advance(867, "Open the extension using the F10 strip");
                }
            }
            867 if a.extensions.vault.is_some()
                && a.panel == Panel::Vault
                && a.fullscreen.is_some() =>
            {
                send(Action::ExitPanel);
                self.advance(868, "Close the extension only");
            }
            868 if a.panel == Panel::Page
                && a.fullscreen.is_some()
                && a.extensions.vault.is_none() =>
            {
                send(Action::Borderless);
                self.advance(869, "F10 survived opening and closing the panel");
            }
            869 if a.fullscreen.is_none() && Self::window(a) == self.normal && focus(false) => {
                if self.click_main(a, Action::Bitwarden) {
                    self.advance(870, "Reopen the extension using the key button");
                }
            }
            870 if a.panel == Panel::Vault && a.extensions.vault.is_some() => {
                let saved = model::Prefs::load(&a.base.join("Preferences.json"));
                if saved.bitwarden_id.is_none()
                    || saved.bitwarden_id != a.prefs.bitwarden_id
                    || !saved
                        .extension_actions
                        .contains_key(saved.bitwarden_id.as_ref().unwrap())
                {
                    self.end(a, "FAIL Play profile did not remember the extension");
                    return;
                }
                send(Action::ExitPanel);
                send(Action::Full);
                self.advance(871, "Enter F11, verify the saved extension ID and action");
            }
            871 if Self::covers_screen(a) && a.extensions.vault.is_none() => {
                if self.click_control(a, Action::Bitwarden) {
                    self.advance(872, "Open the extension using the F11 strip");
                }
            }
            872 if a.panel == Panel::Vault
                && a.extensions.vault.is_some()
                && a.fullscreen.is_some() =>
            {
                send(Action::ExitPanel);
                self.advance(873, "Dismiss the vault without exiting full screen");
            }
            873 if a.panel == Panel::Page
                && a.extensions.vault.is_none()
                && Self::covers_screen(a) =>
            {
                send(Action::Full);
                self.advance(874, "Exit F11");
            }
            874 if a.fullscreen.is_none() && Self::window(a) == self.normal => {
                if self.click_main(a, Action::Show(Panel::Volume)) {
                    self.advance(875, "Exercise the optional game boost");
                }
            }
            875 if a.panel == Panel::Volume => {
                send(Action::Sound(Control::Boost));
                send(level(500));
                self.advance(876, "Set the silent mixer to 500%");
            }
            876 if page.title == "Mixer 500" && ready(500) && focus(false) => {
                if self.drag_game_volume(a, 500, 0) {
                    self.advance(877, "Mute the boosted mixer before navigation");
                }
            }
            877 if ready(0) && focus(true) => {
                send(Action::ExitPanel);
                send(Action::Reload);
                self.advance(878, "Reload only the fixture to exercise a content script");
            }
            878 if page.title == "Mixer 100 + extension" && focus(false) && ready(100) => {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
