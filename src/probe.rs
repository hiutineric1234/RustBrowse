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
        let log = File::create(folder.join(if app.player.is_some() {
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
            assert_eq!(url.path(), "/another");
            url.port().unwrap()
        } else {
            0
        };
        let svc = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let server = format!("http://{}/", svc.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut conn in svc.incoming().flatten() {
                let mut buf = [0u8; 2048];
                let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = conn.read(&mut buf);
                let text = r#"<!doctype html><title>Sable local page</title><style>:root{color-scheme:dark}body{margin:8%;background:#0d1717;color:#cce5dc;font:18px system-ui}h1{color:#92dfbb}a{color:#a9bee9}</style><h1>Local test page</h1><p>Running offline in Sable.</p><a href="/another">Next page</a><br><br><input placeholder="Test input">"#;
                let text = if buf.starts_with(b"GET /motion ") {
                    include_str!("../tests/motion.html").to_string()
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
            ticket: 0,
            phase: if app.player.is_some() {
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
    fn advance(&mut self, n: u32, s: &str) {
        let _ = writeln!(self.log, "{} -> {n} {s}", self.phase);
        let _ = self.log.flush();
        self.phase = n;
        self.since = Instant::now();
    }
    fn snap(&mut self, a: &App, name: &str) {
        unsafe {
            capture(a.hwnd, &self.folder.join(format!("{name}.bmp")));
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
        if waited > if self.phase == 32 { 60_000 } else { 18_000 } {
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
        let event = |c| post(a.hwnd, Event::Action(c));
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
                unsafe {
                    let _ = PostMessageW(Some(ctrl), WM_LBUTTONUP, WPARAM(0), LPARAM(1));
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
                self.end(a, "PASS");
            }
            0 => {
                self.snap(a, "start");
                event(Action::Show(Panel::Engines));
                self.advance(1, "New tab");
            }
            1 => {
                self.snap(a, "engines");
                event(Action::ExitPanel);
                event(Action::Go(self.server.clone()));
                self.advance(2, "Auto launch");
            }
            2 if a.current().page.is_some()
                && !a.current().loading
                && a.current().title == "Sable local page" =>
            {
                self.snap(a, "chromium");
                self.normal = Self::window(a);
                self.ticket = a.current().ticket;
                let Some((area, _)) = a.hits.iter().find(|(_, action)| *action == Action::Full)
                else {
                    self.end(a, "FAIL no full screen button");
                    return;
                };
                let x = (area.mid() as f32 * a.scale) as isize;
                let y = (area.cy() as f32 * a.scale) as isize;
                unsafe {
                    for m in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
                        let _ = PostMessageW(Some(a.hwnd), m, WPARAM(0), LPARAM((y << 16) | x));
                    }
                }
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
            3 if a.saved.len() == 1 => {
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
                fs::write(dir.join("manifest.json"),r#"{"manifest_version":3,"name":"Sable offline fixture","version":"1.0","content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["page.js"],"run_at":"document_end"}]}"#).unwrap();
                fs::write(dir.join("page.js"), "document.title = 'Extension active';").unwrap();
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
                        .position(|e| e.name == "Sable offline fixture")
                        .unwrap(),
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
                        .position(|e| e.name == "Sable offline fixture")
                        .unwrap(),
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
                self.snap(a, "standard");
                event(Action::ToggleOled);
                event(Action::CloseCurrent);
                event(Action::Mode(Mode::Chromium));
                self.advance(13, "OLED toggle");
            }
            13 if a.panel == Panel::Confirm(Mode::Chromium) => {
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
                event(Action::Show(Panel::Settings));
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
                    || a.saved.len() != 1
                    || a.library.lock().unwrap().data.items.len() != 2
                {
                    self.end(a, "FAIL cold restore");
                    return;
                }
                self.snap(a, "restored");
                event(Action::Select(0));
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
                event(Action::Select(1));
                self.advance(33, "Inactive Chromium tab suspended");
            }
            33 if a.sel == 1
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| !p.suspended && p.visible) =>
            {
                event(Action::Archive(0));
                self.advance(34, "Resumed. Opening local import.");
            }
            34 if a.panel == Panel::Archive => {
                self.snap(a, "import");
                a.archive
                    .prepare(
                        Path::new("tests/transfer-sample.json"),
                        &a.library.lock().unwrap(),
                    )
                    .unwrap();
                event(Action::Show(Panel::Preview));
                self.advance(35, "Read transfer file");
            }
            35 if a.panel == Panel::Preview => {
                self.snap(a, "import-preview");
                event(Action::Apply);
                self.advance(36, "Confirmed local import");
            }
            36 if a.panel == Panel::Archive && a.archive.items.len() == 7 => {
                self.snap(a, "imported");
                if a.saved.len() != 3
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
