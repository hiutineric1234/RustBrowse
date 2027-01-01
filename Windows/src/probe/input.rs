//! Rich Edit composition, navigation and full screen round trips.
use super::*;

impl Probe {
    fn edit_ranges(a: &App) -> bool {
        use windows::Win32::UI::Controls::{EM_GETSEL, EM_SETSEL};
        // Use UTF-16 offsets, including a surrogate pair, and a moving selection.
        for (initial, lo, hi, inserted, expected) in [
            (
                "www.demo.test/path",
                4,
                8,
                "two.three",
                "www.two.three.test/path",
            ),
            ("https://abcde/path", 11, 11, "..", "https://abc..de/path"),
            ("a🌙d", 3, 3, "中文", "a🌙中文d"),
            ("ab測試ef", 2, 4, "茶", "ab茶ef"),
        ] {
            edit::set(a.edit, initial, "");
            unsafe {
                SendMessageW(a.edit, EM_SETSEL, Some(WPARAM(lo)), Some(LPARAM(hi)));
                for unit in inserted.encode_utf16() {
                    SendMessageW(
                        a.edit,
                        WM_CHAR,
                        Some(WPARAM(unit as usize)),
                        Some(LPARAM(1)),
                    );
                }
                let caret = lo + inserted.encode_utf16().count();
                let range = SendMessageW(a.edit, EM_GETSEL, None, None).0 as u32;
                if edit::submitted_text(a.edit).as_deref() != Some(expected)
                    || range != (caret as u32 * 65537)
                {
                    return false;
                }
            }
        }
        true
    }
    fn type_url(&mut self, a: &App, step: usize) -> bool {
        let url = "google.com";
        let sent = step.min(url.len());
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(a.edit, &mut buf) } as usize;
        let range =
            unsafe { SendMessageW(a.edit, windows::Win32::UI::Controls::EM_GETSEL, None, None) }.0
                as u32;
        if sent > 0
            && (String::from_utf16_lossy(&buf[..n]) != url[..sent] || range != sent as u32 * 65537)
        {
            self.snap(a, "input-error");
            self.end(
                a,
                &format!("FAIL typing after {sent} length {n} selection {range}"),
            );
            return false;
        }
        if sent == url.len() {
            return true;
        }
        let key = usize::from(url.as_bytes()[sent]);
        unsafe {
            let _ = PostMessageW(Some(a.edit), WM_CHAR, WPARAM(key), LPARAM(1));
        }
        false
    }
    pub(super) fn input_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        match self.phase {
            0 => {
                use windows::Win32::UI::Controls::RichEdit::*;
                let flags = unsafe { SendMessageW(a.edit, EM_GETEDITSTYLE, None, None) }.0 as u32;
                if flags & SES_USECTF == 0 {
                    self.end(a, "FAIL TSF not enabled");
                    return;
                }
                self.snap(a, "start");
                self.advance(100, "Home typing");
            }
            100..=110 => {
                if !self.type_url(a, (self.phase - 100) as usize) {
                    if self.phase != 999 {
                        self.phase += 1;
                        self.since = Instant::now();
                    }
                    return;
                }
                self.snap(a, "input-home");
                event(Action::PlaceEdit(true));
                self.advance(111, "Transfer home input to top bar without selecting it");
            }
            111 => {
                if !self.type_url(a, 10) || !a.top_edit {
                    self.end(a, "FAIL top edit placement");
                    return;
                }
                self.snap(a, "input-new-tab-top");
                event(Action::Show(Panel::Engines));
                self.advance(1, "New tab");
            }
            1 => {
                self.snap(a, "engines");
                event(Action::ExitPanel);
                event(Action::Focus);
                self.advance(112, "Focus before submitting a new address");
            }
            112 => {
                if !Self::edit_ranges(a) {
                    self.end(a, "FAIL insertion or replacement in the address control");
                    return;
                }
                Self::enter_text(a, &self.server);
                self.advance(2, "Insertion, Unicode and replacement. Submit a dynamic loopback URL with one Enter");
            }
            2 if a.current().page.is_some()
                && !a.current().loading
                && a.current().title == "Sable local page" =>
            {
                event(Action::Focus);
                self.advance(120, "Address typing");
            }
            120..=130 => {
                if self.phase == 127 {
                    // A redirect can arrive while an IME or menu briefly owns focus.
                    unsafe {
                        let _ = SetFocus(Some(a.hwnd));
                    }
                    let id = a.current().ticket;
                    a.event(Event::Location(id, format!("{}redirect", self.server)));
                    a.event(Event::Location(id, self.server.clone()));
                    unsafe {
                        let _ = SetFocus(Some(a.edit));
                    }
                }
                if !self.type_url(a, (self.phase - 120) as usize) {
                    if self.phase != 999 {
                        self.phase += 1;
                        self.since = Instant::now();
                    }
                    return;
                }
                self.snap(a, "input-address");
                Self::enter_text(a, &format!("{}article.one..two?q=abc.def", self.server));
                self.advance(132, "Submit a path with punctuation from a loaded page");
            }
            132 if !a.current().loading
                && a.current().url == format!("{}article.one..two?q=abc.def", self.server) =>
            {
                event(Action::ExitPanel);
                if std::env::args().any(|v| v == "--input-only") {
                    self.end(a, "PASS");
                    return;
                }
                self.advance(131, "Address and caret verified");
            }
            131 => {
                self.snap(a, "chromium");
                self.normal = Self::window(a);
                self.ticket = a.current().ticket;
                let Some((area, _)) = a.hits.iter().find(|(_, action)| *action == Action::Full)
                else {
                    self.end(a, "FAIL no full screen button");
                    return;
                };
                Self::click_area(a.hwnd, *area, a.scale);
                self.advance(61, "Regular toolbar full screen button clicked");
            }
            61 if Self::covers_screen(a) => {
                Self::key(a, VK_ESCAPE.0);
                self.advance(62, "Escape from full screen");
            }
            62 if a.fullscreen.is_none()
                && Self::window(a) == self.normal
                && a.current().ticket == self.ticket =>
            {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_MAXIMIZE);
                }
                self.advance(63, "Window geometry restored");
            }
            63 if unsafe { IsZoomed(a.hwnd) }.as_bool() => {
                let key = keys::Chord::read(u32::from(VK_F11.0));
                let _ = writeln!(
                    self.log,
                    "F11 binding before dispatch {:?}",
                    a.prefs.key_action(key)
                );
                Self::key(a, VK_F11.0);
                self.advance(64, "F11 in maximized window");
            }
            64 if Self::covers_screen(a) => {
                Self::key(a, VK_F11.0);
                self.advance(65, "F11 to return");
            }
            65 if a.fullscreen.is_none() && unsafe { IsZoomed(a.hwnd) }.as_bool() => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_RESTORE);
                }
                self.advance(66, "Maximized state restored");
            }
            66 if Self::window(a) == self.normal && a.current().ticket == self.ticket => {
                event(Action::Bookmark);
                event(Action::Send);
                event(Action::SaveGroup);
                self.advance(
                    3,
                    &format!("Chromium loaded PID {:?}", a.renderer.chromium_pids),
                );
            }
            _ => {}
        }
    }
}
