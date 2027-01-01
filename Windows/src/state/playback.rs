//! Inline Play retains the tab and its WebView. Isolated Play launches a
//! separate profile. Audio adjustments follow the requesting document.
use super::*;
mod timer;

impl Action {
    pub(crate) fn requires_standalone_play(&self) -> bool {
        matches!(
            self,
            Self::AfkKey
                | Self::Timer(_)
                | Self::SetProfile(Profile::Afk)
                | Self::Show(Panel::AfkTimer(_))
                | Self::AfkSound
                | Self::AfkTrigger
        )
    }

    pub(crate) fn change_play_option(
        &self,
        p: &mut Player,
        base: &std::path::Path,
    ) -> Result<(), String> {
        p.change_options(base, |options| match self {
            Action::GameCpu => options.cpu = options.cpu.next(),
            Action::KeepScreenOn => options.keep_screen_on = !options.keep_screen_on,
            Action::AutoFull => options.fullscreen_on_start = !options.fullscreen_on_start,
            Action::AfkSound => options.mute = !options.mute,
            Action::AfkTrigger => options.trigger = options.trigger.next(),
            _ => unreachable!("unrelated Play preference"),
        })
    }
}
impl App {
    /// Return true when the Play window consumed this command. Some commands
    /// leave inline Play and then continue in the normal browser.
    pub(super) fn handle_play_action(&mut self, a: &Action) -> bool {
        if self.isolated && self.game.docked() {
            match a {
                Action::CyclePane(forward) => {
                    self.leave_play_pane_by_key(*forward);
                    return true;
                }
                Action::FocusDock => {
                    self.game_focus(self.current().ticket);
                    if self.panel == Panel::Page && !self.resting() {
                        self.focus_web();
                    }
                    return true;
                }
                Action::CloseCurrent if self.sel == 0 => {
                    if self.home() {
                        self.close_dock();
                    } else {
                        self.set_panel(Panel::LeavePlay);
                    }
                    return true;
                }
                Action::PopOut => {
                    self.pop_out();
                    return true;
                }
                Action::Full | Action::Borderless => {
                    if !self.pop_out()
                        || (*a == Action::Borderless
                            && self.fullscreen.as_ref().is_some_and(|s| s.borderless))
                    {
                        return true;
                    }
                }
                _ => {}
            }
        }
        if self.player.is_some() {
            match a {
                Action::Show(Panel::FindTabs) | Action::Find(_) if !self.isolated => {}
                Action::Scroll(_) if matches!(self.panel, Panel::FindTabs | Panel::GameUsage) => {}
                Action::Reopen if !self.isolated => {}
                Action::Play if !self.isolated => {
                    self.back_to_browser(false);
                    return true;
                }
                Action::New | Action::Home if !self.isolated => {
                    self.back_to_browser(true);
                    return true;
                }
                Action::Cycle(_) if !self.isolated && self.resting() => {
                    self.back_to_browser(false);
                    return true;
                }
                Action::CloseCurrent if self.isolated && self.sel != 0 => {
                    self.close_tab(self.sel);
                    return true;
                }
                Action::CloseCurrent if !self.isolated && self.home() => {
                    self.player = None;
                    self.close_tab(self.sel);
                    return true;
                }
                Action::Import
                | Action::Archive(_)
                | Action::Sync
                | Action::Bookmark
                | Action::SaveGroup
                | Action::Cycle(_)
                | Action::Show(
                    Panel::Groups(_) | Panel::Library(_) | Panel::Engines | Panel::Tools,
                ) if !self.isolated => {
                    self.back_to_browser(false);
                }
                Action::Play
                | Action::GameWindow
                | Action::Show(Panel::Profiles | Panel::Tools | Panel::Engines) => {
                    if self.panel == Panel::Profiles {
                        self.set_panel(Panel::Page);
                    } else {
                        self.set_panel(Panel::Profiles);
                    }
                    return true;
                }
                Action::New | Action::Home | Action::CloseCurrent => {
                    if self.home() {
                        self.focus_edit();
                    } else {
                        self.set_panel(Panel::LeavePlay);
                    }
                    return true;
                }
                Action::Apply
                | Action::PinProfiles
                | Action::Bitwarden
                | Action::OpenExtensionLink(_)
                | Action::Show(Panel::Music | Panel::Volume | Panel::GameUsage)
                | Action::Sound(_)
                | Action::AfkKey
                | Action::Timer(_)
                | Action::SetProfile(_)
                | Action::AfkSound
                | Action::AfkTrigger
                | Action::AutoFull
                | Action::KeepScreenOn
                | Action::Borderless
                | Action::GameCpu
                | Action::ExitPanel
                | Action::ToggleOled
                | Action::Dismiss
                | Action::Go(_) => {}
                Action::Focus
                | Action::PlaceEdit(_)
                | Action::Submit
                | Action::Back
                | Action::Forward
                | Action::Reload
                | Action::Full => {
                    if self.resting() {
                        self.set_profile(Profile::Focus);
                        return true;
                    }
                }
                #[cfg(debug_assertions)]
                Action::CloseApp => {}
                _ => {
                    self.notice("Use the main Sable window for tabs and Library.");
                    self.refresh();
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn update_display_request(&mut self) {
        let want = self.player.as_ref().is_some_and(|player| {
            player.options.keep_screen_on
                && player.mode == Profile::Focus
                && !self.minimized
                && unsafe { IsWindowVisible(self.hwnd).as_bool() }
                && self.panel.shows_page()
                && !self.home()
                && self
                    .current()
                    .page
                    .as_ref()
                    .is_some_and(|page| page.visible && !page.suspended)
        });
        if self.display.update(want).is_err() {
            self.notice("Windows could not keep the screen on for this game.");
        }
    }

    pub(super) fn apply_game_budget(&mut self) {
        let (Some(job), Some(player)) = (&mut self.game_job, &self.player) else {
            return;
        };
        let limit = player
            .options
            .cpu
            .limit(player.mode, self.active && !self.minimized);
        if job.apply(limit).is_err() {
            self.game_job = None;
            self.notice("Windows could not apply the game CPU limit.");
        }
    }

    pub(super) fn set_profile(&mut self, profile: Profile) {
        if profile == Profile::Afk && !self.afk_available() {
            return;
        }
        if self.current().page.is_none() && profile != Profile::Focus {
            self.notice("Load a game first.");
            return;
        }
        if let Some(player) = self.player.as_mut() {
            player.manual(profile);
            if self.fullscreen.as_ref().is_some_and(|s| !s.borderless) && profile != Profile::Focus
            {
                self.set_full(false);
            }
            if self.panel == Panel::Profiles && self.profiles_pinned {
                self.layout();
            } else {
                self.set_panel(Panel::Page);
            }
            if profile == Profile::Focus {
                if let Some(s) = self.fullscreen.as_mut() {
                    s.hide_controls();
                }
                self.focus_web();
            }
        }
    }
    // In-window Play reuses the tab's existing WebView, profile, history and page state.
    // An explicit switch from Servo is the only case that needs to reload the URL.
    pub(super) fn enter_play(&mut self, reload_servo: bool) {
        if self.prefs.mode == Mode::Lite {
            self.set_panel(Panel::Engines);
            self.notice("Play needs Chromium. Choose On or Auto, then select Play.");
            return;
        }
        if self.current().engine == Some(Engine::Servo) && !reload_servo {
            self.set_panel(Panel::ReloadForPlay);
            return;
        }
        let mut player = Player::new(&self.base);
        let full = player.options.fullscreen_on_start;
        player.pending_full = full && self.current().loading;
        self.player = Some(player);
        if reload_servo {
            self.tabs[self.sel].off();
            self.load(self.current().url.clone());
            return;
        }
        self.set_panel(Panel::Page);
        self.update_address();
        if self.home() {
            self.focus_edit();
        } else {
            if full && !self.current().loading {
                self.set_full(true);
            }
            self.focus_web();
        }
    }
    /// Leave an inline game without implicitly picking another tab. A direct
    /// switch (search, reopen) already has an explicit destination.
    pub(super) fn leave_inline_game(&mut self) -> bool {
        if self.isolated || self.player.is_none() {
            return false;
        }
        self.set_full(false);
        let player = self.player.take().unwrap();
        if player.mode != Profile::Focus && self.current().page.is_some() {
            self.tabs[self.sel].parked = Some(player.mode);
            return true;
        }
        false
    }
    pub(super) fn back_to_browser(&mut self, new_tab: bool) {
        if self.isolated || self.player.is_none() {
            return;
        }
        if self.leave_inline_game() {
            if !new_tab {
                let next = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| {
                        t.parked.is_none()
                            && t.group == self.current().group
                            && t.space == self.current().space
                            && (t.live() || t.url.is_empty())
                    })
                    .min_by_key(|(i, _)| i.abs_diff(self.sel))
                    .map(|(i, _)| i);
                if let Some(i) = next {
                    self.select(i);
                    return;
                }
            }
            self.new_tab();
            return;
        }
        if new_tab {
            self.new_tab();
        } else {
            self.set_panel(Panel::Page);
            self.update_address();
            if self.home() {
                self.focus_edit();
            } else {
                self.focus_web();
            }
        }
    }
}
