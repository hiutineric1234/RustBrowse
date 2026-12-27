use crate::player::{Player, Profile};
use crate::session::{self, Link, Session, Snapshot};
use crate::{
    model::{Engine, Mode, *},
    paint::{bx, Area},
    pair::Shared,
    *,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows::Win32::{
    Graphics::Dwm::*,
    UI::Controls::{EM_SETCUEBANNER, EM_SETSEL},
};

pub const TOP: i32 = 48;
pub const HEADER: i32 = 99;
const DELAY: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panel {
    Page,
    Profiles,
    LaunchPlay,
    LeavePlay,
    Archive,
    Preview,
    ClearArchive,
    Extensions,
    Install(String),
    RemoveExt(usize),
    Groups(bool),
    CloseGroup(String),
    DeleteSaved(usize),
    Engines,
    Settings,
    Library(bool),
    Sync,
    Confirm(Mode),
    ConfirmSite(Option<Engine>),
    Remove(usize),
    Discard,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Play,
    AfkKey,
    SetProfile(Profile),
    AfkSound,
    AfkTrigger,
    AutoFull,
    Archive(usize),
    ChooseFile,
    ImportKind(usize),
    ImportSync,
    New,
    NewGroup,
    SaveGroup,
    ChooseExtension,
    ChangeExt(usize),
    MoveGroup(String),
    OpenGroup(usize),
    Close(usize),
    CloseCurrent,
    Select(usize),
    Cycle(bool),
    Focus,
    Submit,
    Back,
    Forward,
    Reload,
    Home,
    ToggleOled,
    ToggleSaver,
    Dismiss,
    Mode(Mode),
    Site(Option<Engine>),
    Show(Panel),
    ExitPanel,
    Bookmark,
    Send,
    Go(String),
    Sync,
    Full,
    #[cfg(debug_assertions)]
    CloseApp,
    Scroll(i32),
    Remove(usize),
    Apply,
    Unload,
}
pub enum Event {
    Restore,
    ServoLocation,
    Extensions(Result<Vec<chromium::Extension>, String>),
    Updated(Result<(), String>),
    Action(Action),
    Environment(u64, Result<chromium::Environment, String>),
    Created(u64, Result<chromium::Page, String>),
    Exited(u32),
    Title(u64, String),
    Loading(u64),
    Loaded(u64, bool),
    Location(u64, String),
    Popup(u64, String),
    Video(u64, bool),
    Suspended(u64, bool),
    Failed(u64),
    Tick,
    Layout,
    Activate(bool),
}
pub struct Tab {
    pub group: String,
    pub ticket: u64,
    pub title: String,
    pub url: String,
    pub engine: Option<Engine>,
    pub why: &'static str,
    pub page: Option<chromium::Page>,
    pub servo: Option<servo::Servo>,
    pub loading: bool,
    pub error: Option<String>,
    pub hidden: Option<Instant>,
}
impl Tab {
    fn from_link(l: Link) -> Self {
        Self {
            url: l.url,
            title: l.title,
            group: l.group,
            ..Self::home()
        }
    }
    fn home() -> Self {
        Self {
            group: session::DEFAULT.into(),
            ticket: 0,
            title: "New tab".into(),
            url: String::new(),
            engine: None,
            why: "",
            page: None,
            servo: None,
            loading: false,
            error: None,
            hidden: None,
        }
    }
    pub fn live(&self) -> bool {
        self.page.is_some() || self.servo.as_ref().is_some_and(|s| s.attached())
    }
    fn off(&mut self) {
        self.ticket = 0;
        self.page = None;
        self.servo = None;
        self.loading = false;
        self.hidden = None;
        self.error = None;
    }
    fn fail(&mut self, msg: String) {
        self.off();
        self.error = Some(msg);
    }
}

pub struct App {
    pub hwnd: HWND,
    pub edit: HWND,
    pub scale: f32,
    pub w: i32,
    pub h: i32,
    pub base: PathBuf,
    pub archive: transfer::Archive,
    pub player: Option<Player>,
    pub prefs: Prefs,
    pub library: Shared,
    pub pairing: Option<pair::Pair>,
    pub panel: Panel,
    pub scroll: usize,
    pub was_tabs: bool,
    pub pair_status: Option<String>,
    pub extensions: Vec<chromium::Extension>,
    pub saved: Vec<Snapshot>,
    pub previous: Session,
    pub tabs: Vec<Tab>,
    pub sel: usize,
    pub first: usize,
    pub hits: Vec<(Area, Action)>,
    pub hover: Option<Action>,
    pub pressed: Option<Action>,
    pub toast: Option<(String, Instant)>,
    pub chromium_pids: Vec<u32>,
    pub active: bool,
    pub fullscreen: Option<screen::Screen>,
    pub minimized: bool,
    env: Option<chromium::Environment>,
    starting: bool,
    epoch: u64,
    serial: u64,
    edit_font: HFONT,
    font_size: i32,
    edit_pos: RECT,
    pub video: bool,
    pub next_tick: u32,
    pending_save: Option<Instant>,
    servo_failed: std::collections::HashSet<String>,
    servo_seen: std::collections::HashSet<String>,
    #[cfg(debug_assertions)]
    pub probe: Option<crate::probe::Probe>,
}
impl App {
    pub fn new(hwnd: HWND, edit: HWND, base: PathBuf, play: bool) -> Result<Self, String> {
        std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        let library = Library::open(base.join("Library.json"))?;
        let previous = Session::read(&base.join("Session.json"))?;
        let mut tabs: Vec<_> = previous
            .open
            .clone()
            .into_iter()
            .map(Tab::from_link)
            .collect();
        if tabs.is_empty() {
            tabs.push(Tab::home());
        }
        if play {
            tabs.truncate(1);
        }
        let sel = previous.active.min(tabs.len() - 1);
        let player = play.then(|| Player::new(&base));
        let mut prefs = Prefs::load(&base.join("Preferences.json"));
        if play {
            prefs.mode = Mode::Chromium;
            prefs.saver = false;
        }
        Ok(Self {
            hwnd,
            edit,
            w: 1100,
            h: 720,
            scale: 1.,
            prefs,
            base,
            player,
            archive: Default::default(),
            library: Arc::new(Mutex::new(library)),
            pairing: None,
            panel: Panel::Page,
            scroll: 0,
            was_tabs: false,
            pair_status: None,
            extensions: vec![],
            saved: previous.saved.clone(),
            previous,
            tabs,
            sel,
            first: 0,
            hits: vec![],
            hover: None,
            pressed: None,
            toast: None,
            chromium_pids: vec![],
            active: true,
            fullscreen: None,
            minimized: false,
            env: None,
            starting: false,
            epoch: 0,
            serial: 0,
            edit_font: HFONT::default(),
            font_size: 0,
            edit_pos: RECT::default(),
            video: false,
            next_tick: 0,
            pending_save: None,
            servo_failed: Default::default(),
            servo_seen: Default::default(),
            #[cfg(debug_assertions)]
            probe: None,
        })
    }
    pub fn groups(&self) -> Vec<String> {
        let mut groups = Vec::new();
        for tab in &self.tabs {
            if !groups.contains(&tab.group) {
                groups.push(tab.group.clone());
            }
        }
        groups
    }
    pub fn group_tabs(&self) -> Vec<usize> {
        self.tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.group == self.current().group)
            .map(|(i, _)| i)
            .collect()
    }
    fn session(&self) -> Session {
        Session {
            open: self.tabs.iter().map(Link::from_tab).collect(),
            active: self.sel,
            saved: self.saved.clone(),
        }
    }
    fn store_tabs(&mut self) {
        self.pending_save = None;
        let session = self.session();
        if session == self.previous {
            return;
        }
        match session.write(&self.base.join("Session.json")) {
            Ok(()) => self.previous = session,
            Err(e) => self.notice(format!("Tabs were not saved. {e}")),
        }
    }
    pub fn archive_field(&self) -> Area {
        let width = (self.w - 80).min(728);
        bx((self.w - width) / 2, HEADER + 82, width - 112, 39)
    }
    fn find_imported(&mut self, filter: usize) {
        let mut buf = [0u16; 1024];
        let n = unsafe { GetWindowTextW(self.edit, &mut buf) } as usize;
        let query = String::from_utf16_lossy(&buf[..n]);
        self.archive.search(filter, &query);
        self.scroll = 0;
    }
    pub fn group_field(&self) -> Area {
        let width = (self.w - 80).min(728);
        bx((self.w - width) / 2, HEADER + 92, width - 256, 42)
    }
    fn read_name(&self) -> Option<String> {
        if !matches!(self.panel, Panel::Groups(_)) {
            return None;
        }
        let mut buf = [0u16; 128];
        let n = unsafe { GetWindowTextW(self.edit, &mut buf) } as usize;
        session::group_name(&String::from_utf16_lossy(&buf[..n]))
    }
    pub fn current(&self) -> &Tab {
        &self.tabs[self.sel]
    }
    pub fn in_servo(&self) -> bool {
        self.current().servo.as_ref().is_some_and(|s| s.attached())
    }
    pub fn home(&self) -> bool {
        self.current().url.is_empty()
    }
    pub fn resting(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| p.mode != Profile::Focus)
    }
    pub fn header(&self) -> i32 {
        if self.fullscreen.is_some() {
            0
        } else if self.player.is_some() {
            60
        } else if self.in_servo() && self.panel == Panel::Page {
            TOP
        } else {
            HEADER
        }
    }
    pub fn notice(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now() + Duration::from_secs(4)));
    }
    pub fn refresh(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn save_prefs(&mut self) {
        if let Err(e) = write_atomic(
            &self.base.join("Preferences.json"),
            &serde_json::to_vec_pretty(&self.prefs).unwrap(),
        ) {
            self.notice(format!("Settings not saved. {e}"));
        }
    }
    pub fn address_rect(&self) -> Area {
        if self.player.is_some() && !self.home() {
            return bx(227, 10, self.w - 399, 40);
        }
        if self.home() {
            let w = (self.w - 92).min(624);
            let c = self.home_y();
            bx((self.w - w) / 2, c + 39, w, 56)
        } else {
            bx(167, TOP + 4, self.w - 300, 39)
        }
    }
    pub fn home_y(&self) -> i32 {
        HEADER + ((self.h - HEADER) * 42 / 100).max(146)
    }
    pub fn update_address(&self) {
        let text = HSTRING::from(self.current().url.as_str());
        let hint = HSTRING::from(if self.home() {
            "Search the web or type an address"
        } else {
            "Search or type an address"
        });
        unsafe {
            let _ = SetWindowTextW(self.edit, &text);
            SendMessageW(
                self.edit,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(hint.as_ptr() as isize)),
            );
        }
    }
    fn focus_edit(&self) {
        unsafe {
            let _ = SetFocus(Some(self.edit));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }
    fn focus_web(&self) {
        if let Some(page) = self.current().page.as_ref() {
            page.focus();
        } else {
            unsafe {
                let _ = SetFocus(Some(self.hwnd));
            }
        }
    }
    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| id != 0 && t.ticket == id)
    }
    pub fn bounds(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        r.top = (self.header() as f32 * self.scale).round() as i32;
        r
    }
    pub fn layout(&mut self) {
        unsafe {
            let mut r = RECT::default();
            if GetClientRect(self.hwnd, &mut r).is_err() {
                return;
            }
            self.minimized = IsIconic(self.hwnd).as_bool() || r.right < 1 || r.bottom < 1;
            if !self.minimized {
                self.scale = (GetDpiForWindow(self.hwnd) as f32 / 96.).max(1.);
                self.w = (r.right as f32 / self.scale).round() as i32;
                self.h = (r.bottom as f32 / self.scale).round() as i32;
            }
            if let Some(player) = self.player.as_mut() {
                player.update(self.active, self.minimized, Instant::now());
            }
            let show = !self.minimized && self.panel == Panel::Page && !self.resting();
            let groups = matches!(self.panel, Panel::Groups(_) | Panel::Archive);
            let need_edit = (show && self.fullscreen.is_none() && !self.in_servo())
                || (groups && !self.minimized);
            if need_edit {
                let size =
                    (if self.home() && !groups { 17. } else { 15. } * self.scale).round() as i32;
                if size != self.font_size {
                    let f = paint::font(size, false);
                    SendMessageW(
                        self.edit,
                        WM_SETFONT,
                        Some(WPARAM(f.0 as usize)),
                        Some(LPARAM(1)),
                    );
                    if !self.edit_font.is_invalid() {
                        let _ = DeleteObject(self.edit_font.into());
                    }
                    self.edit_font = f;
                    self.font_size = size;
                }
                let a = if self.panel == Panel::Archive {
                    self.archive_field()
                } else if groups {
                    self.group_field()
                } else {
                    self.address_rect()
                };
                let pad = if groups {
                    14
                } else if self.home() {
                    51
                } else {
                    39
                };
                let pos = bx(
                    a.x + pad,
                    a.cy() - 11,
                    a.w - pad - if self.home() && !groups { 55 } else { 15 },
                    23,
                )
                .pixels(self.scale);
                if self.edit_pos != pos || !IsWindowVisible(self.edit).as_bool() {
                    let _ = SetWindowPos(
                        self.edit,
                        None,
                        pos.left,
                        pos.top,
                        (pos.right - pos.left).max(20),
                        pos.bottom - pos.top,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    self.edit_pos = pos;
                }
                let _ = InvalidateRect(Some(self.edit), None, false);
            } else if IsWindowVisible(self.edit).as_bool() {
                let _ = ShowWindow(self.edit, SW_HIDE);
            }
            let bounds = self.bounds();
            let mut failed_pause = false;
            let mut failed_mute = false;
            for (index, t) in self.tabs.iter_mut().enumerate() {
                let visible = show && index == self.sel;
                if visible {
                    t.hidden = None
                } else if t.live() && t.hidden.is_none() {
                    t.hidden = Some(Instant::now());
                }
                if let Some(p) = t.page.as_mut() {
                    if let Some(player) = &self.player {
                        if player.mode != Profile::Pause {
                            p.resume();
                        }
                        if !p.mute(player.muted()) {
                            failed_mute = true;
                        }
                        p.position(bounds, visible, player.mode == Profile::Afk);
                        if player.mode == Profile::Pause
                            && !t.loading
                            && !p.suspend(self.hwnd, t.ticket, true)
                        {
                            failed_pause = true;
                        }
                    } else {
                        p.position(bounds, visible, self.prefs.saver);
                    }
                }
                if let Some(s) = t.servo.as_mut() {
                    s.position(bounds, visible);
                }
            }
            self.update_full_exit();
            if failed_pause {
                if let Some(p) = self.player.as_mut() {
                    p.manual(Profile::Afk);
                }
                self.notice("Pause unavailable. Switched to AFK.");
                self.layout();
                return;
            } else if failed_mute {
                self.notice("This runtime could not change page audio.");
            }
            self.refresh();
        }
    }
    pub fn apply_theme(&mut self) {
        let dark = 1u32;
        let caption = paint::color(if self.prefs.oled { 0x000000 } else { 0x131a1b });
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as _,
                4,
            );
            let _ =
                DwmSetWindowAttribute(self.hwnd, DWMWA_CAPTION_COLOR, &caption as *const _ as _, 4);
        }
        for t in &self.tabs {
            if let Some(p) = &t.page {
                p.appearance(self.prefs.oled);
            }
        }
        crate::set_edit_colors(self.prefs.oled);
    }
    fn query_extensions(&mut self) {
        if let Some(page) = self.tabs.iter().find_map(|t| t.page.as_ref()) {
            if let Err(e) = page.extensions(self.hwnd) {
                self.notice(e.to_string());
            }
        }
    }
    fn set_panel(&mut self, p: Panel) {
        if p == Panel::Extensions {
            self.query_extensions();
        }
        if !matches!(
            p,
            Panel::Extensions | Panel::RemoveExt(_) | Panel::Install(_)
        ) {
            self.extensions.clear();
        }
        if self.fullscreen.is_some() && p != Panel::Page {
            self.set_full(false);
        }
        if p != Panel::Sync {
            self.pairing = None;
        }
        if let Panel::Library(tabs) = p {
            self.was_tabs = tabs;
        }
        let was_group = matches!(self.panel, Panel::Groups(_) | Panel::Archive);
        if !matches!(p, Panel::Archive | Panel::Preview | Panel::ClearArchive) {
            self.archive = Default::default();
        }
        self.panel = p;
        self.scroll = 0;
        self.hover = None;
        self.toast = None;
        if self.panel == Panel::Archive {
            unsafe {
                let _ = SetWindowTextW(self.edit, &HSTRING::from(self.archive.query.as_str()));
                let hint = HSTRING::from("Search titles, folders or addresses");
                SendMessageW(
                    self.edit,
                    EM_SETCUEBANNER,
                    Some(WPARAM(1)),
                    Some(LPARAM(hint.as_ptr() as isize)),
                );
            }
        } else if matches!(self.panel, Panel::Groups(_)) {
            unsafe {
                let _ = SetWindowTextW(self.edit, w!(""));
                let hint = HSTRING::from("Group name");
                SendMessageW(
                    self.edit,
                    EM_SETCUEBANNER,
                    Some(WPARAM(1)),
                    Some(LPARAM(hint.as_ptr() as isize)),
                );
            }
        } else if was_group {
            self.update_address();
        }
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
        self.layout();
    }
    fn update_full_exit(&mut self) {
        if self.fullscreen.is_none() {
            return;
        }
        let show = !self.minimized && !self.resting();
        if let Some(screen) = self.fullscreen.as_mut() {
            screen.update(self.hwnd, show, self.w, self.scale);
        }
    }
    fn set_full(&mut self, full: bool) {
        if full == self.fullscreen.is_some() {
            return;
        }
        if let Some(p) = &mut self.player {
            p.pending_full = false;
        }
        if full {
            if self.minimized || self.resting() || !self.current().live() {
                return;
            }
            match screen::Screen::enter(self.hwnd, &self.current().url) {
                Ok(screen) => self.fullscreen = Some(screen),
                Err(_) => self.notice("Could not enter full screen on this monitor."),
            }
        } else if let Some(screen) = self.fullscreen.take() {
            screen.leave(self.hwnd);
            self.video = false;
        }
        self.layout();
    }
    fn check_full_origin(&mut self) {
        if let Some(display) = self.fullscreen.as_ref() {
            if !self.current().live() || display.origin != screen::origin(&self.current().url) {
                self.set_full(false);
            }
        }
    }
    fn init_edge(&mut self, id: u64) {
        if self.prefs.mode == Mode::Lite {
            return;
        }
        let err = if let Some(env) = &self.env {
            chromium::create(env, self.hwnd, id).err()
        } else if !self.starting {
            self.starting = true;
            self.epoch += 1;
            chromium::start(
                self.hwnd,
                &self.base.join("WebView2"),
                self.epoch,
                self.player.is_none(),
            )
            .err()
        } else {
            None
        };
        if let Some(e) = err {
            self.starting = false;
            if let Some(i) = self.tab_index(id) {
                self.tabs[i].fail(format!("WebView2 could not start. {e}"));
            }
        }
    }
    pub fn decision(&self, url: &str, mode: Mode) -> router::Decision {
        let site = host(url);
        router::decide(
            &self.prefs,
            mode,
            url,
            router::Context {
                chromium_running: !self.chromium_pids.is_empty()
                    || self.starting
                    || self.tabs.iter().any(|t| t.page.is_some()),
                under_pressure: mode == Mode::Auto && router::memory_pressure(),
                other_servo: self
                    .tabs
                    .iter()
                    .enumerate()
                    .any(|(i, t)| i != self.sel && t.servo.is_some()),
                servo_failed: self.servo_failed.contains(&site),
                servo_seen: self.servo_seen.contains(&site),
            },
        )
    }
    fn auto_retry(&self, url: &str) -> bool {
        self.prefs.mode == Mode::Auto && !self.prefs.rules.contains_key(&host(url))
    }
    fn load(&mut self, url: String) {
        if !web(&url) {
            self.notice("Only ordinary HTTP and HTTPS links can open.");
            return;
        }
        let opening = self.current().ticket == 0;
        if let Some(player) = self.player.as_mut() {
            player.pending_full = opening && player.options.fullscreen_on_start;
        }
        let choice = self.decision(&url, self.prefs.mode);
        let engine = choice.engine;
        self.tabs[self.sel].why = choice.reason;
        self.set_panel(Panel::Page);
        self.focus_web();
        let i = self.sel;
        if engine == Engine::Chromium && self.tabs[i].page.is_some() {
            let t = &mut self.tabs[i];
            t.url = url.clone();
            t.loading = true;
            if let Err(e) = t.page.as_ref().unwrap().open(&url) {
                t.fail(e.to_string());
            }
            self.update_address();
            self.layout();
            return;
        }
        self.tabs[i].off();
        self.serial += 1;
        let id = self.serial;
        let t = &mut self.tabs[i];
        t.url = url.clone();
        t.ticket = id;
        t.title = host(&url);
        t.loading = true;
        t.engine = Some(engine);
        self.update_address();
        match engine {
            Engine::Chromium => self.init_edge(id),
            Engine::Servo => {
                match servo::Servo::start(&url, &self.base, self.prefs.oled, self.w, self.h - TOP) {
                    Ok(s) => self.tabs[i].servo = Some(s),
                    Err(e) => {
                        self.servo_failed.insert(host(&url));
                        self.tabs[i].fail(e);
                        if self.auto_retry(&url) {
                            self.load(url);
                            self.notice("Servo could not start. Using Chromium.");
                            return;
                        }
                    }
                }
            }
        }
        self.layout();
    }
    fn select(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.set_full(false);
        if self.current().group != self.tabs[i].group {
            self.first = 0;
        }
        self.sel = i;
        self.set_panel(Panel::Page);
        self.update_address();
        if self.current().ticket == 0 && !self.home() && self.current().error.is_none() {
            self.load(self.current().url.clone());
        } else if self.home() {
            self.focus_edit()
        } else {
            self.focus_web()
        }
        self.layout();
    }
    fn new_tab(&mut self) {
        let group = self.current().group.clone();
        self.tabs.push(Tab {
            group,
            ..Tab::home()
        });
        self.select(self.tabs.len() - 1);
    }
    fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let previous = self.current().group.clone();
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::home());
        }
        let next = if i == self.sel {
            self.tabs
                .iter()
                .enumerate()
                .filter(|(_, t)| t.group == previous)
                .min_by_key(|(j, _)| j.abs_diff(i))
                .map(|(j, _)| j)
                .unwrap_or(i.min(self.tabs.len() - 1))
        } else if i < self.sel {
            self.sel - 1
        } else {
            self.sel
        };
        self.sel = next;
        self.select(next);
    }
    fn route_change(&mut self, mode: Mode, site: Option<Option<Engine>>) {
        let url = self.current().url.clone();
        let id = host(&url);
        let switched = self.current().engine == Some(Engine::Servo)
            && (mode == Mode::Chromium || site == Some(Some(Engine::Chromium)));
        if let Some(engine) = site {
            self.prefs.set_rule(&id, engine);
            self.servo_failed.remove(&id);
        }
        // Learn only from the foreground tab the user was looking at. A
        // global toggle is not a verdict on every background tab.
        if switched {
            self.prefs.prefer_after_switch(&url);
        }
        self.prefs.mode = mode;
        if mode == Mode::Lite {
            self.epoch += 1;
            self.starting = false;
        }
        let choice = self.decision(&url, mode);
        for (index, t) in self.tabs.iter_mut().enumerate() {
            if t.url.is_empty() {
                continue;
            }
            // A site override applies to this host. Other pages keep running.
            if site.is_some() && host(&t.url) != id {
                continue;
            }
            if mode == Mode::Auto && index != self.sel && site.is_none() {
                continue;
            }
            let engine = if index == self.sel || site.is_some() {
                choice.engine
            } else if mode == Mode::Lite {
                Engine::Servo
            } else {
                Engine::Chromium
            };
            if t.engine != Some(engine) {
                t.off();
                t.engine = Some(engine);
            }
            if index == self.sel {
                t.why = choice.reason;
            }
        }
        self.select(self.sel);
        self.save_prefs();
    }
    fn add(&mut self, kind: &str) {
        if self.home() {
            self.notice("Open a web page first.");
            return;
        }
        let t = self.current();
        let result = {
            let mut lib = self.library.lock().unwrap();
            let remove =
                kind == "bookmark" && self.panel == Panel::Page && lib.data.contains(kind, &t.url);
            lib.update(kind, &t.url, &t.title, remove).map(|_| remove)
        };
        match result {
            Ok(true) => self.notice("Bookmark removed"),
            Ok(false) if kind == "tab" => {
                self.notice("Shared tab saved. Choose Sync to send to your phone.")
            }
            Ok(_) => self.notice("Bookmark saved"),
            Err(e) => self.notice(e),
        }
    }
    fn set_profile(&mut self, profile: Profile) {
        if self.home() && profile != Profile::Focus {
            self.notice("Load a game first.");
            return;
        }
        if let Some(player) = self.player.as_mut() {
            player.manual(profile);
            self.set_full(false);
            self.set_panel(Panel::Page);
            if profile == Profile::Focus {
                self.focus_web();
            }
        }
    }
    fn open_player(&mut self) {
        match player::launch(&self.current().url) {
            Ok(true) if !self.home() => {
                // Keep a lazy tab in the main session. Do not run the same game twice.
                self.tabs[self.sel].off();
                self.new_tab();
                self.notice("Opened in Sable Play. The original tab is unloaded.");
            }
            Ok(true) => self.set_panel(Panel::Page),
            Ok(false) => self.notice("Play is already open. Your game is still running."),
            Err(e) => self.notice(format!("Could not open Play. {e}")),
        }
    }
    pub fn do_action(&mut self, a: Action) {
        if self.player.is_some() {
            match &a {
                Action::Play | Action::Show(Panel::Profiles | Panel::Settings | Panel::Engines) => {
                    if self.panel == Panel::Profiles {
                        self.set_panel(Panel::Page);
                    } else {
                        self.set_panel(Panel::Profiles);
                    }
                    return;
                }
                Action::New | Action::Home | Action::CloseCurrent => {
                    if self.home() {
                        self.focus_edit();
                    } else {
                        self.set_panel(Panel::LeavePlay);
                    }
                    return;
                }
                Action::Apply
                | Action::AfkKey
                | Action::SetProfile(_)
                | Action::AfkSound
                | Action::AfkTrigger
                | Action::AutoFull
                | Action::ExitPanel
                | Action::ToggleOled
                | Action::Dismiss
                | Action::Go(_) => {}
                Action::Focus
                | Action::Submit
                | Action::Back
                | Action::Forward
                | Action::Reload
                | Action::Full => {
                    if self.resting() {
                        self.set_profile(Profile::Focus);
                        return;
                    }
                }
                #[cfg(debug_assertions)]
                Action::CloseApp => {}
                _ => {
                    self.notice("Use the main Sable window for tabs and Library.");
                    self.refresh();
                    return;
                }
            }
        }
        match a {
            Action::Play => {
                if self.home() {
                    self.open_player();
                } else {
                    self.set_panel(Panel::LaunchPlay);
                }
            }
            Action::AfkKey => {
                if self.player.is_some() {
                    self.set_profile(if self.resting() {
                        Profile::Focus
                    } else {
                        Profile::Afk
                    });
                }
            }
            Action::SetProfile(profile) => self.set_profile(profile),
            Action::AfkSound | Action::AfkTrigger | Action::AutoFull => {
                if let Some(p) = self.player.as_mut() {
                    if a == Action::AutoFull {
                        p.options.fullscreen_on_start = !p.options.fullscreen_on_start;
                    } else if a == Action::AfkSound {
                        p.options.mute = !p.options.mute;
                    } else {
                        p.options.trigger = p.options.trigger.next();
                    }
                    if let Err(e) = p.save(&self.base) {
                        self.notice(e);
                    }
                    self.layout();
                }
            }
            Action::Archive(filter) => {
                if self.panel == Panel::Archive {
                    self.find_imported(filter);
                } else {
                    match self.archive.load(&self.base) {
                        Ok(()) => {
                            self.archive.search(filter, "");
                            self.set_panel(Panel::Archive);
                        }
                        Err(e) => self.notice(e),
                    }
                }
            }
            Action::ChooseFile if self.panel == Panel::Archive => {
                if let Some(file) = transfer::choose(self.hwnd) {
                    let result = self.archive.prepare(&file, &self.library.lock().unwrap());
                    match result {
                        Ok(()) => self.set_panel(Panel::Preview),
                        Err(e) => self.notice(e),
                    }
                }
            }
            Action::ChooseFile => {}
            Action::ImportKind(i) => {
                if let Some(plan) = self.archive.preview.as_mut() {
                    if i < 6 && plan.counts[i] > 0 {
                        plan.chosen[i] = !plan.chosen[i];
                    }
                }
            }
            Action::ImportSync => {
                if let Some(plan) = self.archive.preview.as_mut() {
                    if plan.can_share && plan.chosen[0] {
                        plan.library = !plan.library;
                    }
                }
            }
            Action::Dismiss => self.toast = None,
            Action::ChooseExtension => {
                if let Some(dir) = chromium::choose_extension(self.hwnd) {
                    if std::path::Path::new(&dir).join("manifest.json").is_file() {
                        self.set_panel(Panel::Install(dir));
                    } else {
                        self.notice("Select a folder containing manifest.json.");
                    }
                }
            }
            Action::ChangeExt(i) => {
                if let Some(ext) = self.extensions.get(i) {
                    if let Err(e) = ext.change(self.hwnd, false) {
                        self.notice(e.to_string());
                    }
                }
            }
            Action::New => self.new_tab(),
            Action::NewGroup => {
                let groups = self.groups();
                if let Some(name) = self.read_name() {
                    if groups.contains(&name) {
                        self.notice("Group already exists. Choose a new name.");
                    } else {
                        self.tabs.push(Tab {
                            group: name,
                            ..Tab::home()
                        });
                        self.select(self.tabs.len() - 1);
                    }
                } else {
                    self.notice("Type a group name first.");
                }
            }
            Action::SaveGroup => {
                let used = self
                    .saved
                    .iter()
                    .map(|t| t.name.clone())
                    .collect::<Vec<_>>();
                let name = session::distinct(
                    &used,
                    &self
                        .read_name()
                        .unwrap_or_else(|| self.current().group.clone()),
                );
                if let Some(snapshot) = self.session().snapshot(name.clone()) {
                    self.saved.insert(0, snapshot);
                    self.set_panel(Panel::Groups(true));
                    self.notice(format!("Saved {name}"));
                } else {
                    self.notice("Open a page before saving this group.");
                }
            }
            Action::MoveGroup(group) => {
                if self.groups().contains(&group) {
                    self.tabs[self.sel].group = group;
                    self.select(self.sel);
                }
            }
            Action::OpenGroup(i) => {
                if let Some(snapshot) = self.saved.get(i).cloned() {
                    let group = session::distinct(&self.groups(), &snapshot.name);
                    let active = self.tabs.len() + snapshot.active.min(snapshot.tabs.len() - 1);
                    for mut link in snapshot.tabs {
                        link.group = group.clone();
                        self.tabs.push(Tab::from_link(link));
                    }
                    self.select(active);
                }
            }
            Action::Select(i) => self.select(i),
            Action::Close(i) => self.close_tab(i),
            Action::CloseCurrent => self.close_tab(self.sel),
            Action::Cycle(forward) => {
                let v = self.group_tabs();
                let i = v.iter().position(|p| *p == self.sel).unwrap_or(0);
                self.select(v[(i + if forward { 1 } else { v.len() - 1 }) % v.len()]);
            }
            Action::Go(url) => {
                if matches!(self.panel, Panel::Library(_) | Panel::Archive) && !self.home() {
                    self.new_tab();
                }
                self.load(url);
            }
            Action::Focus => {
                if self.in_servo() {
                    self.new_tab();
                } else {
                    self.set_full(false);
                    self.set_panel(Panel::Page);
                    self.focus_edit();
                }
            }
            Action::Submit if self.panel == Panel::Archive => {
                self.find_imported(self.archive.filter)
            }
            Action::Submit if matches!(self.panel, Panel::Groups(_)) => {
                self.do_action(Action::NewGroup)
            }
            Action::Submit => {
                let mut buf = vec![0u16; 8192];
                let n = unsafe { GetWindowTextW(self.edit, &mut buf) } as usize;
                match address(&String::from_utf16_lossy(&buf[..n])) {
                    Ok(link) => self.load(link),
                    Err(e) => self.notice(e),
                }
            }
            Action::Home => {
                if !self.home() {
                    self.new_tab();
                } else {
                    self.set_panel(Panel::Page);
                    self.focus_edit();
                }
            }
            Action::Back => {
                if let Some(p) = &self.current().page {
                    p.back();
                }
            }
            Action::Forward => {
                if let Some(p) = &self.current().page {
                    p.forward();
                }
            }
            Action::Reload => {
                if let Some(p) = &self.current().page {
                    p.reload();
                } else if !self.home() {
                    self.load(self.current().url.clone());
                }
            }
            Action::ToggleOled => {
                self.prefs.oled = !self.prefs.oled;
                self.apply_theme();
                self.layout();
                self.save_prefs();
                if self.in_servo() {
                    self.notice("Servo pages use the new theme on their next launch.");
                }
            }
            Action::ToggleSaver => {
                self.prefs.saver = !self.prefs.saver;
                self.layout();
                self.save_prefs();
            }
            Action::Mode(mode) => {
                let will_close = self.tabs.iter().enumerate().any(|(i, t)| {
                    t.ticket != 0
                        && (mode != Mode::Auto || i == self.sel)
                        && t.engine != Some(self.decision(&t.url, mode).engine)
                });
                if will_close {
                    self.set_panel(Panel::Confirm(mode));
                } else {
                    self.route_change(mode, None);
                }
            }
            Action::Site(engine) => {
                if !self.home() {
                    self.set_panel(Panel::ConfirmSite(engine));
                }
            }
            Action::Show(panel) => {
                if self.panel == panel {
                    self.set_panel(Panel::Page)
                } else {
                    self.set_panel(panel);
                }
            }
            Action::ExitPanel if matches!(self.panel, Panel::Preview | Panel::ClearArchive) => {
                self.archive.preview = None;
                self.set_panel(Panel::Archive);
            }
            Action::ExitPanel => {
                self.set_full(false);
                self.set_panel(Panel::Page);
                self.update_address();
                self.focus_web();
            }
            Action::Bookmark => self.add("bookmark"),
            Action::Send => self.add("tab"),
            Action::Sync => {
                self.pairing = None;
                self.pair_status = None;
                self.set_panel(Panel::Sync);
                match pair::local_ip().and_then(|ip| pair::Pair::open(self.library.clone(), ip, ip))
                {
                    Ok(p) => self.pairing = Some(p),
                    Err(e) => self.pair_status = Some(e),
                }
            }
            Action::Full => {
                self.set_panel(Panel::Page);
                if self.current().live() {
                    self.set_full(self.fullscreen.is_none());
                    self.focus_web();
                } else {
                    self.notice("Open a page to use full screen.");
                }
            }
            #[cfg(debug_assertions)]
            Action::CloseApp => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            Action::Scroll(change) => {
                let n = match self.panel {
                    Panel::Archive => self.archive.visible.len(),
                    Panel::Extensions => self.extensions.len(),
                    Panel::Groups(true) => self.saved.len(),
                    Panel::Groups(false) => self.groups().len(),
                    _ => self
                        .library
                        .lock()
                        .unwrap()
                        .data
                        .active(if self.was_tabs { "tab" } else { "bookmark" })
                        .len(),
                };
                self.scroll = self
                    .scroll
                    .saturating_add_signed(change as isize)
                    .min(n.saturating_sub(self.rows()));
            }
            Action::Remove(n) => self.set_panel(Panel::Remove(n)),
            Action::Unload => self.set_panel(Panel::Discard),
            Action::Apply => match self.panel.clone() {
                Panel::LaunchPlay => self.open_player(),
                Panel::LeavePlay => {
                    if let Some(p) = self.player.as_mut() {
                        p.manual(Profile::Focus);
                    }
                    self.tabs = vec![Tab::home()];
                    self.sel = 0;
                    self.select(0);
                }
                Panel::ClearArchive => {
                    if let Err(e) = self.archive.clear(&self.base) {
                        self.notice(e);
                    } else {
                        self.prefs.imported_sites.clear();
                        self.save_prefs();
                        self.set_panel(Panel::Archive);
                    }
                }
                Panel::Preview => {
                    let applied = self.archive.apply(
                        &self.base,
                        &mut self.library.lock().unwrap(),
                        &mut self.prefs,
                        &mut self.saved,
                    );
                    self.save_prefs();
                    match applied {
                        Ok(summary) => {
                            self.archive = Default::default();
                            if let Err(e) = self.archive.load(&self.base) {
                                self.set_panel(Panel::Settings);
                                self.notice(e);
                            } else {
                                self.set_panel(Panel::Archive);
                                self.notice(format!("Imported {} links   ·   {} saved groups   ·   {} bookmarks in Library",summary.links,summary.groups,summary.shared));
                            }
                        }
                        Err(e) => self.notice(e),
                    }
                }
                Panel::Install(dir) => {
                    self.set_panel(Panel::Extensions);
                    if let Some(p) = self.tabs.iter().find_map(|t| t.page.as_ref()) {
                        if let Err(e) = p.install(self.hwnd, &dir) {
                            self.notice(e.to_string());
                        }
                    }
                }
                Panel::RemoveExt(i) => {
                    if let Some(ext) = self.extensions.get(i) {
                        if let Err(e) = ext.change(self.hwnd, true) {
                            self.notice(e.to_string());
                        }
                    }
                    self.set_panel(Panel::Extensions);
                }
                Panel::CloseGroup(g) => {
                    let active = self.current().group.clone();
                    let current = self.sel;
                    let prior_count = self.tabs[..current].iter().filter(|t| t.group != g).count();
                    self.tabs.retain(|t| t.group != g);
                    if self.tabs.is_empty() {
                        self.tabs.push(Tab::home());
                    }
                    self.sel = if active == g {
                        0
                    } else {
                        prior_count.min(self.tabs.len() - 1)
                    };
                    self.select(self.sel);
                }
                Panel::DeleteSaved(i) => {
                    if i < self.saved.len() {
                        self.saved.remove(i);
                    }
                    self.set_panel(Panel::Groups(true));
                }
                Panel::Confirm(mode) => self.route_change(mode, None),
                Panel::ConfirmSite(engine) => self.route_change(Mode::Auto, Some(engine)),
                Panel::Remove(n) => {
                    let result = {
                        let mut lib = self.library.lock().unwrap();
                        if let Some(item) = lib
                            .data
                            .active(if self.was_tabs { "tab" } else { "bookmark" })
                            .get(n)
                        {
                            lib.update(&item.kind, &item.url, "", true)
                        } else {
                            Ok(())
                        }
                    };
                    self.set_panel(Panel::Library(self.was_tabs));
                    if let Err(e) = result {
                        self.notice(e);
                    }
                }
                Panel::Discard => {
                    let mut n = 0;
                    for (i, t) in self.tabs.iter_mut().enumerate() {
                        if i != self.sel
                            && t.ticket != 0
                            && !t.page.as_ref().is_some_and(|p| p.busy_audio())
                        {
                            t.off();
                            n += 1;
                        }
                    }
                    self.set_panel(Panel::Page);
                    self.notice(format!("Unloaded {n} tabs. Select one to reload it."));
                }
                _ => {}
            },
        }
        self.refresh();
    }
    pub fn rows(&self) -> usize {
        ((self.h
            - HEADER
            - if matches!(self.panel, Panel::Groups(_) | Panel::Archive) {
                225
            } else {
                155
            })
            / 60)
            .max(1) as usize
    }

    fn tick(&mut self) {
        let now = Instant::now();
        self.update_full_exit();
        if self.pending_save.is_some_and(|until| now >= until) {
            self.store_tabs();
        }
        if self.toast.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.toast = None;
            self.refresh();
        }
        let mut relayout = self
            .player
            .as_mut()
            .is_some_and(|p| p.update(self.active, self.minimized, now));
        let mut retry = None;
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let Some(s) = &mut t.servo {
                match s.poll(self.hwnd) {
                    Ok(true) => {
                        t.loading = false;
                        relayout = true;
                    }
                    Err(e) => {
                        if i == self.sel && !s.attached() {
                            retry = Some(t.url.clone());
                        }
                        self.servo_failed.insert(host(&t.url));
                        t.fail(e);
                        relayout = true;
                    }
                    _ => {}
                }
            }
            if self.prefs.saver && t.hidden.is_some_and(|at| now.duration_since(at) >= DELAY) {
                if let Some(p) = t.page.as_mut() {
                    let _ = p.suspend(self.hwnd, t.ticket, false);
                }
            }
        }
        if let Some(url) = retry {
            if self.auto_retry(&url) {
                self.load(url);
                self.notice("Servo could not start. Using Chromium.");
            }
        }
        if let Some(p) = &self.pairing {
            let done = p.done.try_recv();
            if done.is_ok() || now >= p.until {
                self.pair_status = Some(match done {
                    Ok(Ok(n)) => format!("Synced {n} links. This code has been retired."),
                    Ok(Err(msg)) => msg,
                    _ => "Code expired. Request a new code.".to_string(),
                });
                self.pairing = None;
            }
            self.refresh();
        }
        if relayout {
            self.layout();
        }
    }
    pub fn schedule(&mut self) {
        let mut delay = 0;
        let mut want = |ms: u32| {
            if delay == 0 || ms < delay {
                delay = ms;
            }
        };
        if self.fullscreen.is_some() && self.active && !self.minimized && !self.resting() {
            want(225);
        }
        if self.player.as_ref().is_some_and(|p| p.needs_clock()) {
            want(1000);
        }
        if self.pairing.is_some() {
            want(1000);
        }
        if self.toast.is_some() {
            want(800);
        }
        if self.pending_save.is_some() {
            want(1000);
        }
        for t in &self.tabs {
            if let Some(s) = &t.servo {
                want(if s.attached() { 2500 } else { 60 });
            }
            if self.prefs.saver
                && t.page.as_ref().is_some_and(|p| !p.suspended)
                && t.hidden.is_some()
            {
                want(5000);
            }
        }
        #[cfg(debug_assertions)]
        if self.probe.is_some() {
            want(130);
        }
        if delay != self.next_tick {
            unsafe {
                if self.next_tick != 0 {
                    let _ = KillTimer(Some(self.hwnd), 1);
                }
                if delay != 0 {
                    SetTimer(Some(self.hwnd), 1, delay, None);
                }
            }
            self.next_tick = delay;
        }
    }
    fn sync_servo(&mut self) {
        let mut changed = false;
        for t in &mut self.tabs {
            if let Some((url, title)) = t
                .servo
                .as_ref()
                .and_then(|s| s.bar.as_ref())
                .and_then(|b| b.take())
            {
                self.servo_seen.insert(host(&url));
                if t.url != url || t.title != title {
                    if host(&t.url) != host(&url) {
                        t.why = "The existing tab kept its engine during navigation.";
                    }
                    t.url = url;
                    t.title = title;
                    changed = true;
                }
            }
        }
        if changed {
            self.pending_save
                .get_or_insert_with(|| Instant::now() + Duration::from_millis(600));
            self.refresh();
        }
    }
    pub fn event(&mut self, event: Event) {
        let check_origin = self.fullscreen.is_some()
            && matches!(
                &event,
                Event::Location(..)
                    | Event::ServoLocation
                    | Event::Action(_)
                    | Event::Failed(_)
                    | Event::Exited(_)
            );
        let persist = matches!(
            &event,
            Event::Popup(_, _)
                | Event::Restore
                | Event::Action(
                    Action::New
                        | Action::NewGroup
                        | Action::Close(_)
                        | Action::CloseCurrent
                        | Action::Select(_)
                        | Action::Cycle(_)
                        | Action::OpenGroup(_)
                        | Action::SaveGroup
                        | Action::MoveGroup(_)
                        | Action::Go(_)
                        | Action::Home
                        | Action::Apply
                        | Action::Focus
                        | Action::Submit
                        | Action::Mode(_)
                        | Action::Reload
                )
        );
        match event {
            Event::Extensions(r) => {
                match r {
                    Ok(v) => {
                        let enabled = v.iter().any(|e| e.enabled);
                        if enabled != self.prefs.has_extensions {
                            self.prefs.has_extensions = enabled;
                            self.save_prefs();
                        }
                        if self.panel == Panel::Extensions {
                            self.extensions = v;
                        }
                    }
                    Err(e) if self.panel == Panel::Extensions => self.notice(e),
                    _ => {}
                }
                self.refresh();
            }
            Event::Updated(r) => {
                if let Err(e) = r {
                    self.notice(format!("Extension change failed. {e}"));
                } else {
                    self.notice("Extensions updated. Reload your page to apply changes.");
                }
                self.query_extensions();
                self.refresh();
            }
            Event::ServoLocation => self.sync_servo(),
            Event::Restore => self.select(self.sel),
            Event::Action(a) => self.do_action(a),
            Event::Activate(yes) => {
                self.active = yes;
                self.update_full_exit();
                if self.player.is_some() {
                    self.layout();
                } else {
                    self.refresh();
                }
            }
            Event::Layout => self.layout(),
            Event::Environment(epoch, res) => {
                if epoch != self.epoch {
                    return;
                }
                self.starting = false;
                match res {
                    Ok(env) => {
                        let _ = chromium::observe(self.hwnd, &env);
                        self.env = Some(env);
                        let waiting = self
                            .tabs
                            .iter()
                            .filter(|t| {
                                t.engine == Some(Engine::Chromium) && t.loading && t.page.is_none()
                            })
                            .map(|t| t.ticket)
                            .collect::<Vec<_>>();
                        for id in waiting {
                            self.init_edge(id);
                        }
                    }
                    Err(e) => {
                        for t in &mut self.tabs {
                            if t.engine == Some(Engine::Chromium) && t.loading {
                                t.fail(format!("WebView2 unavailable. {e}"));
                            }
                        }
                    }
                }
                self.layout();
            }
            Event::Created(id, res) => {
                if let Ok(p) = &res {
                    if !self.chromium_pids.contains(&p.pid) {
                        self.chromium_pids.push(p.pid);
                    }
                }
                let Some(i) = self.tab_index(id) else {
                    drop(res);
                    self.refresh();
                    return;
                };
                if self.prefs.mode == Mode::Lite {
                    return;
                }
                let t = &mut self.tabs[i];
                match res {
                    Ok(page) => {
                        page.appearance(self.prefs.oled);
                        let result = page.open(&t.url);
                        if let Err(e) = result {
                            t.fail(e.to_string());
                        } else {
                            t.page = Some(page);
                        }
                    }
                    Err(e) => t.fail(format!("Unable to open Chromium. {e}")),
                }
                self.layout();
                if self.player.is_none()
                    && self.tabs[i].page.is_some()
                    && self.tabs.iter().filter(|t| t.page.is_some()).count() == 1
                {
                    if let Some(p) = self.tabs[i].page.as_ref() {
                        let _ = p.extensions(self.hwnd);
                    }
                }
                if self.sel == i
                    && self.panel == Panel::Page
                    && self.active
                    && unsafe { GetFocus() } != self.edit
                {
                    self.focus_web();
                }
            }
            Event::Exited(pid) => {
                self.chromium_pids.retain(|p| *p != pid);
                if self.chromium_pids.is_empty()
                    && self
                        .tabs
                        .iter()
                        .all(|t| t.engine != Some(Engine::Chromium) || t.ticket == 0)
                {
                    self.env = None;
                }
                self.refresh();
            }
            Event::Title(id, title) => {
                if let Some(i) = self.tab_index(id) {
                    let title = clean_title(&title);
                    if !title.is_empty() && title != self.tabs[i].title {
                        self.tabs[i].title = title;
                        // Coalesce frequent title updates on streaming and messaging sites.
                        self.pending_save
                            .get_or_insert_with(|| Instant::now() + Duration::from_secs(2));
                        if self.tabs[i].group == self.current().group {
                            self.refresh();
                        }
                    }
                }
            }
            Event::Location(id, url) => {
                if let Some(i) = self.tab_index(id) {
                    if self.tabs[i].url != url {
                        if host(&self.tabs[i].url) != host(&url) {
                            self.tabs[i].why =
                                "The existing tab kept its engine during navigation.";
                        }
                        self.tabs[i].url = url;
                        self.pending_save = Some(Instant::now() + Duration::from_millis(600));
                    }
                    if i == self.sel
                        && !matches!(self.panel, Panel::Groups(_) | Panel::Archive)
                        && unsafe { GetFocus() } != self.edit
                    {
                        self.update_address();
                    }
                    self.refresh();
                }
            }
            Event::Loading(id) => {
                if let Some(i) = self.tab_index(id) {
                    self.tabs[i].loading = true;
                    self.refresh();
                }
            }
            Event::Loaded(id, ok) => {
                if let Some(i) = self.tab_index(id) {
                    self.tabs[i].loading = false;
                    if let Some(p) = &mut self.player {
                        let launch = std::mem::take(&mut p.pending_full);
                        if launch && ok && i == self.sel && self.active && self.panel == Panel::Page
                        {
                            self.set_full(true);
                        }
                        self.layout();
                    }
                    if !ok && i == self.sel {
                        self.notice("Page could not finish loading. Check your connection.");
                    }
                    self.refresh();
                }
            }
            Event::Suspended(id, ok) => {
                if let Some(i) = self.tab_index(id) {
                    if let Some(p) = &mut self.tabs[i].page {
                        p.pending = false;
                        p.suspended = ok;
                        if !ok
                            && self
                                .player
                                .as_ref()
                                .is_some_and(|v| v.mode == Profile::Pause)
                        {
                            self.player.as_mut().unwrap().manual(Profile::Afk);
                            self.notice("Pause unavailable. Using AFK instead.");
                        }
                        self.layout();
                    }
                    self.refresh();
                }
            }
            Event::Popup(id, url) => {
                if self.tab_index(id).is_some() {
                    if self.player.is_some() {
                        self.notice("Play keeps one page open. Pop-up blocked.");
                        self.refresh();
                    } else {
                        self.new_tab();
                        self.load(url);
                    }
                }
            }
            Event::Video(id, full) => {
                if self.tab_index(id) == Some(self.sel)
                    && self.panel == Panel::Page
                    && !self.resting()
                {
                    if full {
                        if self.fullscreen.is_none() {
                            self.set_full(true);
                            self.video = self.fullscreen.is_some();
                        }
                    } else if self.video {
                        self.set_full(false);
                    }
                }
            }
            Event::Failed(id) => {
                if let Some(i) = self.tab_index(id) {
                    self.tabs[i].fail("The web process stopped. Reload to continue.".into());
                    self.layout();
                }
            }
            Event::Tick => {
                self.tick();
                #[cfg(debug_assertions)]
                if let Some(mut p) = self.probe.take() {
                    p.run(self);
                    self.probe = Some(p);
                }
            }
        }
        if check_origin || (self.fullscreen.is_some() && !self.current().live()) {
            self.check_full_origin();
        }
        if persist {
            self.store_tabs();
        }
        self.schedule();
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.sync_servo();
        self.store_tabs();
        self.tabs.clear();
        self.pairing = None;
        if !self.edit_font.is_invalid() {
            unsafe {
                let _ = DeleteObject(self.edit_font.into());
            }
        }
    }
}
