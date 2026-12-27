//! Tests against a local server and a real WebView2. No account or network.
use super::*;

pub(super) fn request(connection: &mut std::net::TcpStream) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    while bytes.len() < 96 * 1024 {
        let Ok(size) = connection.read(&mut buf) else {
            break;
        };
        if size == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..size]);
        let Some(offset) = bytes.windows(4).position(|s| s == b"\r\n\r\n") else {
            continue;
        };
        let header = String::from_utf8_lossy(&bytes[..offset]);
        let length = header
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, n)| n.trim().parse::<usize>().ok())
            .unwrap_or(0);
        if bytes.len() - offset - 4 >= length {
            break;
        }
    }
    bytes
}
impl Probe {
    fn click_fixture(&mut self, a: &App, next: u32, message: &str) {
        let page = a.current();
        if !page.url.starts_with(&self.server)
            || !page.page.as_ref().is_some_and(|p| p.test_click().is_ok())
        {
            self.end(a, "FAIL no local click target");
            return;
        }
        self.advance(next, message);
    }
    pub(super) fn popup_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        let ready = |title: &str| {
            a.current().page.is_some() && !a.current().loading && a.current().title == title
        };
        match self.phase {
            250 if ready("Results ready") && a.tabs.len() == 1 => {
                self.ticket = a.current().ticket;
                self.click_fixture(a, 251, "User-initiated target=_blank from Focus");
            }
            251 if a.toast.as_ref().is_some_and(|(s, _)| s.contains("blocked")) => {
                self.end(a, "FAIL link was blocked while in Focus");
            }
            251 if ready("Second local page") && a.current().opener == Some(self.ticket) => {
                if a.current().page.as_ref().unwrap().pid != a.tabs[0].page.as_ref().unwrap().pid {
                    self.end(a, "FAIL link escaped the game profile");
                    return;
                }
                event(Action::CloseCurrent);
                self.advance(
                    252,
                    "Opened link in the same game profile, return to parent",
                );
            }
            252 if ready("Results ready")
                && a.tabs.len() == 1
                && a.current().ticket == self.ticket =>
            {
                Self::key(a, VK_F10.0);
                self.advance(253, "Open game controls on the borderless window");
            }
            253 if a.fullscreen.as_ref().is_some_and(|s| s.borderless) => {
                let control = a.fullscreen.as_ref().unwrap().exit_control();
                unsafe {
                    capture(control, &self.folder.join("game-controls.bmp"));
                }
                if self.click_control(a, Action::SetProfile(player::Profile::Afk)) {
                    self.advance(254, "Clicked AFK directly on the game window");
                }
            }
            254 if a.resting() && a.fullscreen.is_some() => {
                if self.click_control(a, Action::SetProfile(player::Profile::Pause)) {
                    self.advance(255, "Clicked Pause on the same window");
                }
            }
            255 if a.current().page.as_ref().is_some_and(|p| p.suspended) => {
                if self.click_control(a, Action::SetProfile(player::Profile::Focus)) {
                    self.advance(256, "Clicked Focus from suspended page");
                }
            }
            256 if a.current().ticket == self.ticket
                && a.fullscreen.as_ref().is_some_and(|s| s.borderless)
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_profile(true, false, false, false)) =>
            {
                self.click_fixture(
                    a,
                    257,
                    "Resumed and clicked a link without leaving the borderless game",
                );
            }
            257 if ready("Second local page") && a.current().opener == Some(self.ticket) => {
                event(Action::Back);
                self.advance(258, "Use Back to return to the game");
            }
            258 if ready("Results ready") && a.current().ticket == self.ticket => {
                self.end(a, "PASS");
            }
            220 => {
                event(Action::Go(format!("{}opener", self.server)));
                self.advance(221, "Starting window.open and form fixtures");
            }
            221 if ready("Opener ready") && a.tabs.len() == 1 => {
                self.ticket = a.current().ticket;
                self.click_fixture(
                    a,
                    222,
                    "Opening blank window and redirecting from its parent",
                );
            }
            222 if ready("Opener connected")
                && a.tabs.len() == 1
                && a.current().ticket == self.ticket =>
            {
                self.click_fixture(
                    a,
                    223,
                    "Verified postMessage in both directions and child window.close",
                );
            }
            223 if ready("POST retained")
                && a.tabs.len() == 2
                && a.current().opener == Some(self.ticket)
                && a.current().group == a.tabs[0].group =>
            {
                if a.private && a.base.join("Session.json").exists() {
                    self.end(a, "FAIL private popup persisted");
                    return;
                }
                self.click_fixture(a, 224, "Verified form method and POST body in a new tab");
            }
            224 if ready("Opener connected")
                && a.current().ticket == self.ticket
                && a.tabs.len() == 1 =>
            {
                // A stale or ordinary window.close must never close a restored tab.
                post(hwnd, Event::WindowClosed(self.ticket));
                event(Action::Go(format!("{}long", self.server)));
                self.advance(225, "Returned to original tab, requesting a long redirect");
            }
            225 if ready("Long redirect")
                && a.current().url.len() > 4096
                && a.current().ticket == self.ticket =>
            {
                if edit::submitted_text(a.edit).as_deref() != Some(&a.current().url) {
                    self.end(a, "FAIL address of long redirect truncated");
                    return;
                }
                event(Action::New);
                self.advance(226, "Verified live long redirect and full address field");
            }
            226 if a.tabs.len() == 2 && a.home() => {
                if a.private {
                    if a.base.join("Session.json").exists() {
                        self.end(a, "FAIL incognito navigations persisted");
                        return;
                    }
                } else {
                    let restored = session::Session::read(&a.base.join("Session.json"));
                    if !restored
                        .is_ok_and(|s| s.open.len() == 2 && s.open.iter().all(|t| t.url.is_empty()))
                    {
                        self.end(a, "FAIL transient redirect persisted");
                        return;
                    }
                }
                event(Action::CloseCurrent);
                self.advance(227, "Skipped transient address during persistence");
            }
            227 if a.tabs.len() == 1 && a.current().ticket == self.ticket => {
                if a.private {
                    self.advance(999, "PASS");
                    event(Action::CloseCurrent);
                } else {
                    Self::key(a, VK_F10.0);
                    self.advance(230, "Enter a resizable borderless window");
                }
            }
            _ => {}
        }
    }
}
