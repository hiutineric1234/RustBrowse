//! Incognito profile isolation and private tab search.
use super::*;

impl Probe {
    pub(super) fn private_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        match self.phase {
            90 => {
                self.snap(a, "incognito");
                if !a.home()
                    || !a.private
                    || !a.saved().is_empty()
                    || a.prefs.mode != Mode::Chromium
                {
                    self.end(a, "FAIL private initial state");
                    return;
                }
                event(Action::Go(self.server.clone()));
                self.advance(91, "Starting private WebView2");
            }
            91 if a.current().page.is_some()
                && !a.current().loading
                && a.current().title == "Sable local page" =>
            {
                event(Action::Bookmark);
                event(Action::SaveGroup);
                event(Action::Sync);
                event(Action::Import);
                event(Action::Mode(Mode::Lite));
                event(Action::ToggleOled);
                event(Action::New);
                self.advance(92, "Runtime confirmed InPrivate before local navigation");
            }
            92 if a.tabs.len() == 2 && a.home() => {
                if !a.saved().is_empty()
                    || a.pairing.is_some()
                    || !a.library.lock().unwrap().data.items.is_empty()
                    || a.prefs.mode != Mode::Chromium
                    || !a.renderer.chromium_pids.iter().any(|pid| *pid > 0)
                    || [
                        "Library.json",
                        "Session.json",
                        "Preferences.json",
                        "Imported.json",
                        "Play.json",
                    ]
                    .iter()
                    .any(|file| a.base.join(file).exists())
                {
                    self.end(a, "FAIL private persistence");
                    return;
                }
                event(Action::Show(Panel::FindTabs));
                self.advance(740, "Check that Incognito only searches its own tabs");
            }
            740 if a.panel == Panel::FindTabs && a.finder.ids.len() == 2 => {
                self.advance(741, "Search the private local page");
                self.type_name(a, "Sable local");
            }
            741 if a.current().live() && a.panel == Panel::Page => {
                event(Action::CloseCurrent);
                event(Action::Reopen);
                event(Action::Show(Panel::GameUsage));
                self.advance(
                    742,
                    "Do not retain recovery data or query another window in Incognito",
                );
            }
            742 if a.tabs.len() == 1
                && a.home()
                && !a.can_reopen()
                && a.usage.next.is_none()
                && a.panel == Panel::Page =>
            {
                event(Action::Go(self.server.clone()));
                self.advance(93, "No library, saved tabs, preferences, transfer or sync");
            }
            93 if a.tabs.len() == 1 && a.current().live() => {
                self.advance(220, "Checking InPrivate popup ownership");
            }
            _ => {}
        }
    }
}
