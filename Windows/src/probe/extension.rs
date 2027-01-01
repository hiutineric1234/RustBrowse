//! Opt-in extension installation and vault lifetime checks.
use super::*;

impl Probe {
    pub(super) fn extension_probe(&mut self, a: &mut App, waited: u128) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        match self.phase {
            201 => {
                event(Action::Go(self.server.clone()));
                self.advance(202, "Starting Chromium");
            }
            202 if a.current().page.is_some() && !a.current().loading => {
                if a.isolated {
                    if !self.click_main(a, Action::Bitwarden) {
                        return;
                    }
                } else {
                    event(Action::Bitwarden);
                }
                self.advance(203, "Opening setup");
            }
            203 if a.panel == Panel::Bitwarden => {
                self.snap(a, "bitwarden-setup");
                event(Action::Apply);
                self.advance(204, "Installing official release");
            }
            204 if a.panel == Panel::Vault && a.extensions.vault.is_some() && waited > 1600 => {
                self.advance(205, "Isolated extension panel opened");
            }
            204 if a.panel != Panel::DownloadBitwarden
                && a.panel != Panel::Vault
                && waited > 1500 =>
            {
                self.end(a, &format!("FAIL installing {:?} {:?}", a.panel, a.toast));
            }
            205..=206 if a.extensions.vault.is_none() => {
                self.end(
                    a,
                    &format!(
                        "FAIL lost panel {:?} {:?} tabs {} host {}",
                        a.panel,
                        a.toast,
                        a.tabs.len(),
                        crate::model::host(&a.current().url)
                    ),
                );
            }
            205 if waited > 4200 => {
                if !a.popup.as_ref().is_some_and(|p| p.in_front(a.hwnd))
                    || !renderer_matches(a, true, false, false, false)
                {
                    self.end(a, "FAIL Bitwarden popup covered or hid web page");
                    return;
                }
                a.extensions.vault.as_ref().unwrap().check_test_login();
                self.advance(206, "Check empty login screen in new test profile");
            }
            206 if waited > 2250 => {
                a.extensions.vault.as_ref().unwrap().check_test_login();
                self.advance(210, "Skip optional default-manager prompt");
            }
            210 if waited > 2250 && a.extensions.vault.is_some() => {
                a.extensions.vault.as_ref().unwrap().check_test_ready();
                self.advance(207, "Check fields");
            }
            207 if waited > 700 => {
                if fs::read_to_string(self.folder.join("extension-ready.json")).unwrap_or_default()
                    != "true"
                {
                    self.end(a, "FAIL login form did not load");
                    return;
                }
                event(Action::ExitPanel);
                self.advance(208, "Login form available");
            }
            208 if a.extensions.vault.is_none()
                && a.panel == Panel::Page
                && a.current().url == self.server =>
            {
                event(Action::Bitwarden);
                self.advance(209, "Underlying tab preserved");
            }
            209 if a.extensions.vault.is_some() && a.panel == Panel::Vault => {
                event(Action::ExitPanel);
                if a.isolated {
                    self.advance(213, "Reopened inside Play");
                    return;
                }
                event(Action::CloseCurrent);
                self.advance(211, "Reopened without a duplicate tab");
            }
            213 if a.panel == Panel::Page
                && a.extensions.vault.is_none()
                && a.tabs.len() == 1
                && a.player.is_some()
                && a.current().url == self.server =>
            {
                self.end(a, "PASS")
            }
            211 if a.home() && a.renderer.chromium_pids.is_empty() => {
                event(Action::Bitwarden);
                self.advance(212, "Opening directly from an empty home page");
            }
            212 if a.extensions.vault.is_some()
                && a.panel == Panel::Vault
                && a.tabs.len() == 1
                && a.home() =>
            {
                event(Action::ExitPanel);
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
