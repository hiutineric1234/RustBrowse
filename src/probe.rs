use crate::{
    model::{Engine, Mode},
    *,
};
use std::{
    fs::{self, File},
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    time::{Duration, Instant},
};
mod finder;
pub mod game;
mod groups;
mod panes;
mod popups;
mod preferences;
mod spaces;
mod timer;
mod usage;
mod window_modes;
// Windows reuses process IDs. Reserve a fresh folder atomically for every
// probe, then allow only an explicit restart to use that same profile.
pub fn test_folder(resume: Option<u64>, play: bool) -> Result<PathBuf, String> {
    let parent = std::env::current_dir()
        .map_err(|e| e.to_string())?
        .join("test-results");
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    if let Some(id) = resume {
        let path = parent.join(format!("profile-{id}"));
        return path
            .join("Session.json")
            .is_file()
            .then_some(path)
            .ok_or_else(|| "Missing test session.".into());
    }
    loop {
        let mut key = [0u8; 8];
        getrandom::fill(&mut key).map_err(|e| e.to_string())?;
        let id = u64::from_le_bytes(key);
        let path = parent.join(format!("profile-{id}"));
        match fs::create_dir(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.to_string()),
            Ok(()) => {
                if !play {
                    fs::write(parent.join("test-profile.txt"), id.to_string())
                        .map_err(|e| e.to_string())?;
                }
                return Ok(path);
            }
        }
    }
}
// Compare the same host and WebView2 processes over both samples. Suppress
// the metric if the runtime respawns or a counter cannot be read.
#[derive(Default)]
struct Cpu {
    ids: Vec<u32>,
    total: u64,
}
impl Cpu {
    fn read(a: &App) -> Option<Self> {
        use windows::Win32::System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        let ids = a.current().page.as_ref()?.test_process_ids().ok()?;
        let mut total = 0;
        for &id in &ids {
            unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
                let mut times = [FILETIME::default(); 4];
                let ok = GetProcessTimes(
                    handle,
                    &mut times[0],
                    &mut times[1],
                    &mut times[2],
                    &mut times[3],
                );
                let _ = CloseHandle(handle);
                ok.ok()?;
                for t in &times[2..] {
                    total += ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
                }
            }
        }
        Some(Self { ids, total })
    }
    fn report(&self, a: &App) -> String {
        if let Some(value) = Self::read(a) {
            if self.ids.len() >= 3 && self.ids == value.ids && value.total >= self.total {
                return format!(
                    "{:.1} CPU ms across {} processes",
                    (value.total - self.total) as f64 / 10_000.,
                    self.ids.len()
                );
            }
        }
        "CPU counters unavailable or processes changed".into()
    }
}
pub struct Probe {
    cpu: Cpu,
    baseline: u64,
    normal: RECT,
    saw_space_hint: bool,
    ticket: u64,
    phase: u32,
    since: Instant,
    server: String,
    log: File,
    folder: PathBuf,
}
impl Probe {
    pub fn new(app: &App, resume: bool) -> Self {
        let folder = PathBuf::from("test-results");
        fs::create_dir_all(&folder).unwrap();
        let ext_test = !resume
            && !app.private
            && app.player.is_none()
            && std::env::args().any(|arg| arg == "--try-addon");
        if ext_test {
            fs::write(folder.join("extension-ready.json"), "pending").unwrap();
        }
        let usage = std::env::args().any(|arg| arg == "--usage-only");
        let finder = std::env::args().any(|arg| arg == "--finder-only");
        let groups = std::env::args().any(|arg| arg == "--groups-only");
        let windows = std::env::args().any(|arg| arg == "--windows-only");
        let panes = std::env::args().any(|arg| arg == "--panes-only");
        let game = std::env::args().any(|arg| arg == "--game-only");
        let timer = std::env::args().any(|arg| arg == "--timer-only");
        let features = std::env::args().any(|arg| arg == "--features-only");
        let log = File::create(folder.join(if ext_test {
            "extension-test.log"
        } else if app.private {
            "incognito.log"
        } else if timer {
            "timer.log"
        } else if game {
            "game.log"
        } else if panes {
            "panes.log"
        } else if usage {
            "usage.log"
        } else if finder {
            "finder.log"
        } else if groups {
            "groups.log"
        } else if windows {
            "windows.log"
        } else if features {
            "features.log"
        } else if app.player.is_some() {
            "play.log"
        } else if resume {
            "reopen.log"
        } else {
            "desktop.log"
        }))
        .unwrap();
        let port = if resume {
            let url = url::Url::parse(&app.current().url).unwrap();
            assert_eq!(url.host_str(), Some("127.0.0.1"));
            assert_eq!(
                url.path(),
                if panes {
                    "/pane-4"
                } else if groups {
                    "/pane-2"
                } else {
                    "/another"
                }
            );
            url.port().unwrap()
        } else {
            0
        };
        let svc = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let server = format!("http://{}/", svc.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut conn in svc.incoming().flatten() {
                let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
                let buf = popups::request(&mut conn);
                if buf.starts_with(b"GET /long ") {
                    let _=write!(conn,"HTTP/1.1 302 Found\r\nLocation: /destination?signature={}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n","a".repeat(5400));
                    continue;
                }
                let text = r#"<!doctype html><title>Sable local page</title><style>:root{color-scheme:dark}body{margin:8%;background:#0d1717;color:#cce5dc;font:18px system-ui}h1{color:#92dfbb}a{color:#a9bee9}</style><h1>Local test page</h1><p>Running offline in Sable.</p><a href="/another">Next page</a><br><br><input placeholder="Test input">"#;
                let text = if buf.starts_with(b"GET /pane-") {
                    include_str!("../tests/pane.html").to_owned()
                } else if buf.starts_with(b"GET /opener ")
                    || buf.starts_with(b"GET /results ")
                    || buf.starts_with(b"GET /receiver ")
                    || (buf.starts_with(b"POST /receipt ")
                        && buf.ends_with(b"\r\n\r\ntest=hello+world"))
                {
                    include_str!("../tests/windows.html").to_string()
                } else if buf.starts_with(b"GET /destination?signature=") {
                    "<title>Long redirect</title>".to_string()
                } else if buf.starts_with(b"GET /motion ") {
                    include_str!("../tests/motion.html").to_string()
                } else if buf.starts_with(b"GET /silent ") {
                    include_str!("../tests/media.html").to_string()
                } else if buf.starts_with(b"GET /another ") {
                    text.replace("Sable local page", "Second local page")
                } else if buf.starts_with(b"GET /servo-start ") {
                    text.replace(
                        "<title>",
                        r#"<meta http-equiv="refresh" content="1;url=/another"><title>"#,
                    )
                } else {
                    text.to_string()
                };
                let _=write!(conn,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",text.len());
            }
        });
        Self {
            cpu: Cpu::default(),
            baseline: 0,
            normal: RECT::default(),
            saw_space_hint: false,
            ticket: 0,
            phase: if ext_test {
                201
            } else if app.private {
                90
            } else if timer {
                500
            } else if game {
                330
            } else if resume && panes {
                325
            } else if panes {
                320
            } else if usage {
                670
            } else if finder {
                620
            } else if groups {
                if resume {
                    590
                } else {
                    540
                }
            } else if windows {
                220
            } else if features {
                70
            } else if app.player.is_some() {
                40
            } else if resume {
                30
            } else {
                0
            },
            since: Instant::now(),
            server,
            log,
            folder,
        }
    }
    fn silent_recording(a: &App) -> PathBuf {
        let mut bytes = b"RIFF".to_vec();
        let len = 160000u32;
        bytes.extend((36 + len).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend([1, 0, 1, 0]);
        bytes.extend(8000u32.to_le_bytes());
        bytes.extend(8000u32.to_le_bytes());
        bytes.extend([1, 0, 8, 0]);
        bytes.extend(b"data");
        bytes.extend(len.to_le_bytes());
        bytes.resize(44 + len as usize, 128);
        let path = a.base.join("Silence.wav");
        fs::write(&path, bytes).unwrap();
        path
    }
    fn enter_text(a: &App, text: &str) {
        edit::select_all(a.edit);
        unsafe {
            for unit in text.encode_utf16() {
                PostMessageW(Some(a.edit), WM_CHAR, WPARAM(unit as usize), LPARAM(1)).unwrap();
            }
            // The real message pump decides whether to submit this single Enter.
            PostMessageW(
                Some(a.edit),
                WM_KEYDOWN,
                WPARAM(VK_RETURN.0 as usize),
                LPARAM(1),
            )
            .unwrap();
        }
    }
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
    fn advance(&mut self, n: u32, s: &str) {
        let _ = writeln!(self.log, "{} -> {n} {s}", self.phase);
        let _ = self.log.flush();
        self.phase = n;
        self.since = Instant::now();
    }
    fn snap(&mut self, a: &App, name: &str) {
        unsafe {
            let hwnd = a
                .popup
                .as_ref()
                .filter(|_| a.panel.floating() || a.peek_rail)
                .map(|v| v.hwnd)
                .unwrap_or(a.hwnd);
            capture(hwnd, &self.folder.join(format!("{name}.bmp")));
        }
    }
    fn end(&mut self, a: &App, s: &str) {
        self.advance(999, s);
        post(a.hwnd, Event::Action(Action::CloseApp));
    }
    fn window(a: &App) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(a.hwnd, &mut r);
        }
        r
    }
    fn covers_screen(a: &App) -> bool {
        unsafe {
            let monitor = MonitorFromWindow(a.hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let bounds = a.bounds();
            a.fullscreen.is_some()
                && !IsWindowVisible(a.edit).as_bool()
                && GetMonitorInfoW(monitor, &mut info).as_bool()
                && Self::window(a) == info.rcMonitor
                && bounds.top == 0
                && bounds.right == info.rcMonitor.right - info.rcMonitor.left
                && bounds.bottom == info.rcMonitor.bottom - info.rcMonitor.top
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|page| page.check_bounds(bounds))
        }
    }
    fn key(a: &App, key: u16) {
        unsafe {
            let _ = PostMessageW(Some(a.hwnd), WM_KEYDOWN, WPARAM(key as usize), LPARAM(1));
        }
    }
    pub fn run(&mut self, a: &mut App) {
        let waited = self.since.elapsed().as_millis();
        if self.phase == 999 {
            return;
        }
        if waited
            > if self.phase == 204 {
                165_000
            } else if self.phase == 32 {
                60_000
            } else {
                18_000
            }
        {
            self.snap(a, "failure");
            self.end(
                a,
                &format!(
                    "FAIL timeout at tab {:?} error {:?} toast {:?} procs {:?} title {:?}",
                    a.current().engine,
                    a.current().error,
                    a.toast,
                    a.chromium_pids,
                    a.current().title
                ),
            );
            return;
        }
        if waited < 380 {
            return;
        }
        if self.phase >= 6 && self.phase <= 8 && waited < 730 {
            let _ = writeln!(
                self.log,
                "Extensions {:?} {:?}",
                a.extensions
                    .iter()
                    .map(|e| (&e.name, e.enabled))
                    .collect::<Vec<_>>(),
                a.toast
            );
        }
        let bitwarden_key = || {
            commands::COMMANDS
                .iter()
                .position(|c| c.tool == tools::Tool::Bitwarden)
                .unwrap()
        };
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        let setting = |action| post(hwnd, Event::Preference(action));
        let binding = a.settings.as_ref().and_then(|w| w.capture);
        use player::Profile;
        let profile = |visible, low, muted, paused| {
            a.current()
                .page
                .as_ref()
                .is_some_and(|p| p.check_profile(visible, low, muted, paused))
        };
        let frames = a
            .current()
            .title
            .strip_prefix("Orbit frame ")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        match self.phase {
            220..=229 | 250..=259 => self.popup_probe(a),
            230..=249 | 2280 | 2380 | 2490..=2493 => self.window_modes(a),
            260..=289 => self.space_probe(a),
            290..=329 => self.pane_probe(a),
            330..=399 => self.game_probe(a),
            500..=529 | 600..=609 | 720..=739 => self.timer_probe(a),
            670..=719 => self.usage_probe(a),
            540..=599 | 610..=619 => self.group_probe(a),
            620..=669 => self.finder_probe(a),
            400..=414 | 416..=426 | 750..=753 => self.settings_probe(a),
            201 => {
                event(Action::Go(self.server.clone()));
                self.advance(202, "Starting Chromium");
            }
            202 if a.current().page.is_some() && !a.current().loading => {
                event(Action::Bitwarden);
                self.advance(203, "Opening setup");
            }
            203 if a.panel == Panel::Bitwarden => {
                self.snap(a, "bitwarden-setup");
                event(Action::Apply);
                self.advance(204, "Installing official release");
            }
            204 if a.panel == Panel::Vault && a.vault.is_some() && waited > 1600 => {
                self.advance(205, "Isolated extension panel opened");
            }
            204 if a.panel != Panel::DownloadBitwarden
                && a.panel != Panel::Vault
                && waited > 1500 =>
            {
                self.end(a, &format!("FAIL installing {:?} {:?}", a.panel, a.toast));
            }
            205..=206 if a.vault.is_none() => {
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
                    || !profile(true, false, false, false)
                {
                    self.end(a, "FAIL Bitwarden popup covered or hid web page");
                    return;
                }
                a.vault.as_ref().unwrap().check_test_login();
                self.advance(206, "Check empty login screen in new test profile");
            }
            206 if waited > 2250 => {
                a.vault.as_ref().unwrap().check_test_login();
                self.advance(210, "Skip optional default-manager prompt");
            }
            210 if waited > 2250 && a.vault.is_some() => {
                a.vault.as_ref().unwrap().check_test_ready();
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
            208 if a.vault.is_none()
                && a.panel == Panel::Page
                && a.current().url == self.server =>
            {
                event(Action::Bitwarden);
                self.advance(209, "Underlying tab preserved");
            }
            209 if a.vault.is_some() && a.panel == Panel::Vault => {
                event(Action::ExitPanel);
                event(Action::CloseCurrent);
                self.advance(211, "Reopened without a duplicate tab");
            }
            211 if a.home() && a.chromium_pids.is_empty() => {
                event(Action::Bitwarden);
                self.advance(212, "Opening directly from an empty home page");
            }
            212 if a.vault.is_some()
                && a.panel == Panel::Vault
                && a.tabs.len() == 1
                && a.home() =>
            {
                event(Action::ExitPanel);
                self.end(a, "PASS");
            }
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
                    || !a.chromium_pids.iter().any(|pid| *pid > 0)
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
            70 => {
                let dir = a.source_root.join("Google/Chrome/User Data/Default");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("AccountBookmarks"),r#"{"roots":{"bar":{"name":"Studio","children":[{"url":"https://example.net/quiet","name":"Quiet notes"}]}}}"#).unwrap();
                for b in [
                    "Microsoft/Edge/User Data/Default",
                    "BraveSoftware/Brave-Browser/User Data/Profile 1",
                ] {
                    let other = a.source_root.join(b);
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
            72 if a.panel == Panel::Sources && a.sources.len() == 3 => {
                self.snap(a, "sources");
                event(Action::UseSource(0));
                self.advance(73, "Read account bookmarks");
            }
            73 if a.panel == Panel::Preview => {
                if a.archive.preview.as_ref().unwrap().counts != [1, 0, 0, 0, 0, 0]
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
            76 if a.panel == Panel::Archive && a.archive.items.len() == 1 => {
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
                && profile(true, false, false, false) =>
            {
                event(Action::Show(Panel::Profiles));
                self.advance(81, "Inline profiles");
            }
            81 if a.panel == Panel::Profiles => {
                self.snap(a, "inline-play");
                event(Action::SetProfile(Profile::Afk));
                self.advance(82, "Inline AFK");
            }
            82 if a.resting() && !a.display.held() && profile(false, true, true, false) => {
                self.snap(a, "inline-afk");
                event(Action::Play);
                self.advance(83, "Return to Browser");
            }
            83 if a.player.is_none()
                && !a.display.held()
                && a.sel == 0
                && profile(true, false, false, false) =>
            {
                a.tabs[1].hidden = Some(Instant::now() - Duration::from_secs(62));
                self.advance(84, "Age AFK game past the ordinary saver delay");
            }
            84 if waited > 1200 => {
                if a.tabs[1].parked != Some(Profile::Afk)
                    || !a.tabs[1]
                        .page
                        .as_ref()
                        .unwrap()
                        .check_profile(false, true, true, false)
                {
                    self.end(a, "FAIL parked game suspended");
                    return;
                }
                event(Action::Select(a.tabs[1].id));
                self.advance(530, "Return to the parked AFK game");
            }
            530 if a.resting() && a.current().ticket == self.ticket => {
                use player::TimerCommand as C;
                event(Action::Timer(C::Open));
                event(Action::Timer(C::Preset(4)));
                event(Action::Timer(C::Save));
                self.advance(531, "Start an in-tab timer");
            }
            531 if a.player.as_ref().is_some_and(|p| p.countdown.is_some())
                && profile(false, true, true, false) =>
            {
                event(Action::Play);
                self.advance(532, "Browse while the timer runs");
            }
            532 if a.player.is_none() && a.sel == 0 && a.tabs[1].parked_timer.is_some() => {
                event(Action::Select(a.tabs[1].id));
                self.advance(533, "Return to confirm the same countdown is still active");
            }
            533 if a.player.as_ref().is_some_and(|p| p.countdown.is_some())
                && a.current().ticket == self.ticket =>
            {
                event(Action::Play);
                self.advance(534, "Park the game again and wait for expiration");
            }
            534 if a.player.is_none() && a.sel == 0 && a.tabs[1].parked == Some(Profile::Focus) => {
                if a.tabs[1].parked_timer.is_some()
                    || !profile(true, false, false, false)
                    || !a.tabs[1]
                        .page
                        .as_ref()
                        .is_some_and(|p| p.check_profile(false, false, false, false))
                    || a.timer_voice.rendered != 1
                {
                    self.end(
                        a,
                        "FAIL in-tab timer failed to restore audio and memory policy",
                    );
                    return;
                }
                event(Action::Select(a.tabs[1].id));
                self.advance(
                    535,
                    "Parked timer restored Focus without selecting the game",
                );
            }
            535 if a.player.as_ref().is_some_and(|p| p.mode == Profile::Focus)
                && a.current().ticket == self.ticket
                && profile(true, false, false, false) =>
            {
                event(Action::Play);
                self.advance(85, "Resume and return without navigating");
            }
            85 if a.player.is_none()
                && a.sel == 1
                && a.current().ticket == self.ticket
                && profile(true, false, false, false) =>
            {
                event(Action::Show(Panel::Volume));
                event(Action::Sound(music::Control::Boost));
                event(Action::Sound(music::Control::Level(500)));
                self.advance(86, "Request page volume boost for silent audio");
            }
            86 if waited > 1250 => {
                if !a.popup.as_ref().is_some_and(|p| p.in_front(a.hwnd))
                    || !profile(true, false, false, false)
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
                    || !profile(true, false, false, false)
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
            40 => {
                self.snap(a, "play-start");
                self.normal = Self::window(a);
                event(Action::AutoFull);
                event(Action::Go(format!("{}motion", self.server)));
                self.advance(53, "Play launches a game with full screen enabled");
            }
            53 if Self::covers_screen(a) && frames > 3 => {
                let ctrl = a.fullscreen.as_ref().unwrap().exit_control();
                if !unsafe { IsWindowVisible(ctrl) }.as_bool()
                    || !player::Player::new(&a.base).options.fullscreen_on_start
                {
                    self.end(
                        a,
                        &format!(
                            "FAIL exit control visible={} preference={} active={}",
                            unsafe { IsWindowVisible(ctrl) }.as_bool(),
                            player::Player::new(&a.base).options.fullscreen_on_start,
                            a.active
                        ),
                    );
                    return;
                }
                self.snap(a, "play-full");
                self.ticket = a.current().ticket;
                self.baseline = frames;
                if !self.click_control(a, Action::ExitPanel) {
                    return;
                }
                self.advance(
                    54,
                    "Full monitor geometry, WebView bounds and exit control verified",
                );
            }
            54 if a.fullscreen.is_none()
                && Self::window(a) == self.normal
                && frames > self.baseline
                && a.current().ticket == self.ticket =>
            {
                event(Action::AutoFull);
                self.advance(41, "Exit control restored window and running animation");
            }
            41 if waited >= 1100 && frames > 3 && profile(true, false, false, false) => {
                self.cpu = Cpu::read(a).unwrap_or_default();
                if !self.verify_budget(a, Some(75)) {
                    return;
                }
                self.baseline = frames;
                self.advance(51, "Focus active. Counting animation callbacks.");
            }
            51 if waited >= 5500 && frames > self.baseline + 3 => {
                let cpu = self.cpu.report(a);
                self.snap(a, "play-focus");
                event(Action::Play);
                self.advance(
                    42,
                    &format!(
                        "Focus rendered {} callbacks over {waited}ms, {cpu}",
                        frames - self.baseline
                    ),
                );
            }
            42 if a.panel == Panel::Profiles => {
                self.snap(a, "profiles");
                event(Action::SetProfile(Profile::Afk));
                self.advance(43, "Choose AFK");
            }
            43 if waited >= 1100 && profile(false, true, true, false) => {
                self.cpu = Cpu::read(a).unwrap_or_default();
                self.baseline = frames;
                if !self.verify_budget(a, Some(10)) {
                    return;
                }
                self.advance(52, "AFK hidden, LOW and muted. Not suspended");
            }
            52 if waited >= 5500 => {
                let cpu = self.cpu.report(a);
                self.snap(a, "afk");
                event(Action::AfkSound);
                self.advance(
                    44,
                    &format!(
                        "AFK rendered {} callbacks over {waited}ms, {cpu}",
                        frames.saturating_sub(self.baseline)
                    ),
                );
            }
            44 if profile(false, true, false, false) => {
                event(Action::SetProfile(Profile::Pause));
                self.advance(45, "AFK sound override verified");
            }
            45 if profile(false, true, true, true) => {
                if !self.verify_budget(a, Some(10)) {
                    return;
                }
                self.snap(a, "paused");
                event(Action::SetProfile(Profile::Focus));
                self.advance(46, "Pause acknowledged by WebView2, hidden, muted and LOW");
            }
            46 if profile(true, false, false, false) && frames > self.baseline + 1 => {
                event(Action::AfkTrigger);
                self.advance(47, "Resumed with sound");
            }
            47 => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_MINIMIZE);
                }
                self.advance(48, "Minimize window with auto AFK enabled");
            }
            48 if a.minimized && profile(false, true, false, false) => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_RESTORE);
                }
                self.advance(49, "Automatic AFK verified");
            }
            49 if !a.minimized && profile(true, false, false, false) => {
                if a.tabs.len() != 1 || !a.base.ends_with("Play") {
                    self.end(a, "FAIL Play isolation");
                    return;
                }
                Self::key(a, VK_F11.0);
                self.advance(55, "F11 in Play");
            }
            55 if waited >= 4600 && Self::covers_screen(a) => {
                event(Action::AfkKey);
                self.advance(56, "AFK requested while full screen");
            }
            56 if a.fullscreen.is_none() && a.resting() && profile(false, true, false, false) => {
                event(Action::AfkKey);
                self.advance(57, "Full screen exited and AFK applied");
            }
            57 if profile(true, false, false, false)
                && Self::window(a) == self.normal
                && a.current().ticket == self.ticket =>
            {
                event(Action::Go(format!("{}results", self.server)));
                self.advance(250, "Click a search result from the game window");
            }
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
                self.advance(3, &format!("Chromium loaded PID {:?}", a.chromium_pids));
            }
            3 if a.saved().len() == 1 => {
                self.snap(a, "groups");
                event(Action::OpenGroup(0));
                self.advance(4, "Group saved");
            }
            4 if a.tabs.len() == 2 && a.current().page.is_some() && !a.current().loading => {
                event(Action::Show(Panel::Extensions));
                self.advance(5, "Saved group reopened");
            }
            5 => {
                let dir = a.base.join("test-extension");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("manifest.json"),r#"{"manifest_version":3,"name":"Sable offline fixture","version":"1.0","action":{"default_popup":"panel.html"},"content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["page.js"],"run_at":"document_end"}]}"#).unwrap();
                fs::write(dir.join("page.js"), "document.title = 'Extension active';").unwrap();
                fs::write(
                    dir.join("panel.html"),
                    "<title>Sable Action</title><h1>Offline action</h1>",
                )
                .unwrap();
                a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .install(a.hwnd, &dir.to_string_lossy())
                    .unwrap();
                self.advance(6, "Requested test extension");
            }
            6 if a
                .extensions
                .iter()
                .any(|e| e.name == "Sable offline fixture" && e.enabled) =>
            {
                self.snap(a, "extensions");
                a.event(Event::Action(Action::Show(Panel::Addons)));
                let Some(query) = a.pending_extension_query() else {
                    self.end(a, "FAIL profile query did not start");
                    return;
                };
                self.ticket = query;
                a.event(Event::Action(Action::Show(Panel::Extensions)));
                self.advance(171, "Requested a newer extension list");
            }
            171 if a.pending_extension_query().is_none() => {
                a.event(Event::Extensions(self.ticket, Ok(vec![])));
                let Some(ext) = a
                    .extensions
                    .iter()
                    .find(|e| e.name == "Sable offline fixture")
                else {
                    self.end(a, "FAIL stale extension query superseded the current list");
                    return;
                };
                if !a.prefs.extension_actions.contains_key(&ext.id) {
                    self.end(a, "FAIL action not stored");
                    return;
                }
                event(Action::Show(Panel::Addons));
                event(Action::Pin(tools::Tool::Extension(ext.id.clone())));
                event(Action::OpenExtension(ext.id.clone()));
                self.advance(
                    168,
                    "Ignored stale extension query and pinned the installed action",
                );
            }
            168 if a.panel == Panel::Vault
                && a.vault.is_some()
                && a.extension_selected.is_some() =>
            {
                event(Action::ExitPanel);
                event(Action::Reload);
                self.advance(21, "Extension added, testing content script");
            }
            21 if !a.current().loading && a.current().title == "Extension active" => {
                event(Action::Show(Panel::Extensions));
                self.advance(22, "Confirmed extension content script on local page");
            }
            22 if a
                .extensions
                .iter()
                .any(|e| e.name == "Sable offline fixture" && e.enabled) =>
            {
                event(Action::ChangeExt(
                    a.extensions
                        .iter()
                        .find(|e| e.name == "Sable offline fixture")
                        .unwrap()
                        .id
                        .clone(),
                ));
                self.advance(7, "Requested disable");
            }
            7 if a
                .extensions
                .iter()
                .any(|e| e.name == "Sable offline fixture" && !e.enabled) =>
            {
                event(Action::ExitPanel);
                event(Action::Reload);
                self.advance(23, "Disabled, checking script is gone");
            }
            23 if !a.current().loading && a.current().title == "Sable local page" => {
                event(Action::Show(Panel::Extensions));
                self.advance(24, "No script after disable");
            }
            24 if a
                .extensions
                .iter()
                .any(|e| e.name == "Sable offline fixture" && !e.enabled) =>
            {
                event(Action::Show(Panel::RemoveExt(
                    a.extensions
                        .iter()
                        .find(|e| e.name == "Sable offline fixture")
                        .unwrap()
                        .id
                        .clone(),
                )));
                event(Action::Apply);
                self.advance(8, "Extension disabled");
            }
            8 if !a
                .extensions
                .iter()
                .any(|e| e.name == "Sable offline fixture") =>
            {
                event(Action::Mode(Mode::Lite));
                self.advance(9, "Extension removed");
            }
            9 if a.panel == Panel::Confirm(Mode::Lite) => {
                a.tabs[a.sel].url = format!("{}servo-start", self.server);
                event(Action::Apply);
                self.advance(10, "Switch to Lite");
            }
            10 if a.chromium_pids.is_empty()
                && a.in_servo()
                && a.current().title == "Second local page"
                && a.current().url == format!("{}another", self.server) =>
            {
                self.snap(a, "servo");
                let _ = writeln!(
                    self.log,
                    "Servo redirect, title and current address verified"
                );
                event(Action::Show(Panel::Library(true)));
                self.advance(11, "Chromium group exited. Servo attached");
            }
            11 => {
                self.snap(a, "library");
                event(Action::ExitPanel);
                event(Action::New);
                event(Action::ToggleOled);
                self.advance(12, "Library");
            }
            12 => {
                if a.current().group != crate::session::DEFAULT
                    || a.current().return_to != Some(a.tabs[1].id)
                {
                    self.end(a, "FAIL new loose tab lost its grouped source");
                    return;
                }
                self.snap(a, "standard");
                event(Action::ToggleOled);
                event(Action::CloseCurrent);
                event(Action::Mode(Mode::Chromium));
                self.advance(13, "OLED toggle");
            }
            13 if a.panel == Panel::Confirm(Mode::Chromium) => {
                if a.sel != 1 || a.current().url != format!("{}another", self.server) {
                    self.end(
                        a,
                        "FAIL closing loose tab did not return to its grouped source",
                    );
                    return;
                }
                event(Action::Apply);
                self.advance(14, "Return to Chromium");
            }
            14 if a.current().engine == Some(Engine::Chromium)
                && a.current().title == "Second local page"
                && !a.current().loading =>
            {
                let session = crate::session::Session::read(&a.base.join("Session.json")).unwrap();
                if session.open.len() != 2
                    || !session.open[1].url.ends_with("/another")
                    || session.saved.len() != 1
                    || session.active != 1
                    || a.library.lock().unwrap().data.items.len() != 2
                {
                    self.end(a, "FAIL saved session");
                    return;
                }
                event(Action::Show(Panel::Tools));
                self.advance(15, "Verified session, selected tab and library");
            }
            15 => {
                self.snap(a, "settings");
                event(Action::ExitPanel);
                a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .open(&format!("{}another#restored", self.server))
                    .unwrap();
                self.advance(16, "Navigate the active tab to a new address");
            }
            16 if a.current().url.ends_with("/another#restored")
                && a.current().title == "Second local page"
                && !a.current().loading =>
            {
                self.end(a, "PASS");
            }
            30 if a.current().url.ends_with("/another#restored")
                && a.current().title == "Second local page"
                && a.current().live()
                && !a.current().loading =>
            {
                if a.tabs.len() != 2
                    || a.sel != 1
                    || a.tabs[0].ticket != 0
                    || a.tabs[0].live()
                    || a.tabs[0].group == a.tabs[1].group
                    || a.saved().len() != 1
                    || a.library.lock().unwrap().data.items.len() != 2
                {
                    self.end(a, "FAIL cold restore");
                    return;
                }
                self.snap(a, "restored");
                event(Action::Select(a.tabs[0].id));
                self.advance(
                    31,
                    "Restart restored the active URL and groups. Inactive tab stayed unloaded.",
                );
            }
            31 if a.sel == 0
                && a.current().live()
                && !a.current().loading
                && a.current().title == "Sable local page" =>
            {
                self.advance(
                    32,
                    "Inactive tab loaded on selection. Waiting for memory saver.",
                );
            }
            32 if a.tabs[1].page.as_ref().is_some_and(|p| p.suspended) && waited > 47_000 => {
                event(Action::Select(a.tabs[1].id));
                self.advance(33, "Inactive Chromium tab suspended");
            }
            33 if a.sel == 1
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| !p.suspended && p.visible) =>
            {
                event(Action::Import);
                self.advance(34, "Resumed. Opening local import.");
            }
            34 if a.panel == Panel::Import => {
                self.snap(a, "import");
                a.begin_review(transfer::Input::File("tests/transfer-sample.json".into()));
                self.advance(35, "Read transfer file");
            }
            35 if a.panel == Panel::Preview => {
                self.snap(a, "import-preview");
                event(Action::Apply);
                self.advance(36, "Confirmed local import");
            }
            36 if a.panel == Panel::Archive && a.archive.items.len() == 7 => {
                self.snap(a, "imported");
                if a.saved().len() != 3
                    || a.tabs.len() != 2
                    || a.library.lock().unwrap().data.items.len() != 3
                {
                    self.end(a, "FAIL incorrect archive, saved group or bookmark count");
                    return;
                }
                unsafe {
                    let _ = SetWindowTextW(a.edit, w!("Science"));
                }
                event(Action::Submit);
                self.advance(37, "Imported six categories without navigating");
            }
            37 if a.archive.visible.len() == 1 => {
                self.snap(a, "import-search");
                event(Action::ExitPanel);
                self.advance(38, "Search matched one history record");
            }
            38 if a.panel == Panel::Page => {
                if !a.archive.items.is_empty() || !a.prefs.prefer_chromium.contains("127.0.0.1") {
                    self.end(a, "FAIL releasing archive or remembering engine choice");
                    return;
                }
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
unsafe fn capture(hwnd: HWND, path: &Path) {
    capture_surfaces(hwnd, path, &[]);
}
unsafe fn capture_surfaces(hwnd: HWND, path: &Path, surfaces: &[(RECT, PathBuf)]) {
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    let w = r.right;
    let h = r.bottom;
    if w < 1 || h < 1 {
        return;
    }
    let src = GetDC(Some(hwnd));
    let dst = CreateCompatibleDC(Some(src));
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut ptr = std::ptr::null_mut();
    if let Ok(img) = CreateDIBSection(Some(src), &info, DIB_RGB_COLORS, &mut ptr, None, 0) {
        let prev = SelectObject(dst, img.into());
        let _ = BitBlt(dst, 0, 0, w, h, Some(src), 0, 0, SRCCOPY);
        if !surfaces.is_empty() {
            use windows::Win32::Graphics::GdiPlus::*;
            let mut graphics = std::ptr::null_mut();
            if GdipCreateFromHDC(dst, &mut graphics) == Ok {
                for (rect, file) in surfaces {
                    let mut preview = std::ptr::null_mut();
                    if GdipLoadImageFromFile(&HSTRING::from(file.as_os_str()), &mut preview) == Ok {
                        GdipDrawImageRectI(
                            graphics,
                            preview,
                            rect.left,
                            rect.top,
                            rect.right - rect.left,
                            rect.bottom - rect.top,
                        );
                        GdipDisposeImage(preview);
                    }
                }
                GdipDeleteGraphics(graphics);
            }
        }
        let _ = GdiFlush();
        if let Ok(mut out) = File::create(path) {
            let _ = out.write_all(b"BM");
            for v in [
                54 + w * h * 4,
                0,
                54,
                40,
                w,
                h,
                0x00200001,
                0,
                w * h * 4,
                0,
                0,
                0,
                0,
            ] {
                let _ = out.write_all(&v.to_le_bytes());
            }
            let _ = out.write_all(std::slice::from_raw_parts(
                ptr.cast::<u8>(),
                (w * h * 4) as usize,
            ));
        }
        SelectObject(dst, prev);
        let _ = DeleteObject(img.into());
    }
    let _ = DeleteDC(dst);
    ReleaseDC(Some(hwnd), src);
}
