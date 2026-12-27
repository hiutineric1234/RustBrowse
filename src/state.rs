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
use windows::Win32::Graphics::Dwm::*;

mod child;
mod closed;
mod confirmation;
pub(crate) mod drag;
mod extensions;
pub(crate) mod finder;
pub mod game;
mod groups;
mod home;
mod navigation;
mod organize;
pub use organize::Organize;
mod panes;
mod persistence;
mod playback;
pub(crate) mod rail;
pub(crate) mod usage;

pub const TOP: i32 = 48;
pub const HEADER: i32 = 99;
const DELAY: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panel {
    Page,
    Search,
    Sites,
    SiteAddress(Option<usize>),
    SiteName(Option<usize>, HomeSite),
    RemoveSite(usize),
    Profiles,
    GameUsage,
    AfkTimer(player::Timer),
    Music,
    Volume,
    ReloadForPlay,
    LeavePlay,
    Import,
    Sources,
    Reading,
    Archive,
    Preview,
    ClearArchive,
    Extensions,
    Addons,
    Bitwarden,
    DownloadBitwarden,
    Vault,
    Install(String),
    RemoveExt(String),
    Groups(bool),
    TabGroups,
    FindTabs,
    EditGroup(Option<String>),
    Spaces,
    Split,
    EditSpace(Option<u32>),
    RemoveSpace(u32),
    CloseGroup(String),
    DeleteSaved(usize),
    Engines,
    Tools,
    Category(commands::Menu),
    Library(bool),
    Sync,
    Confirm(Mode),
    ConfirmSite(String, Option<Engine>),
    ConfirmTab(u64, String, Option<Engine>),
    EngineDefaults,
    SiteRules,
    Remove(Box<Entry>),
    Discard,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Incognito,
    DefaultBrowser,
    Configure(settings::Section),
    TogglePeek,
    EndPrivate,
    Sound(music::Control),
    Play,
    GameWindow,
    PlayLeft,
    PopOut,
    AfkKey,
    Timer(player::TimerCommand),
    SetProfile(Profile),
    AfkSound,
    AfkTrigger,
    AutoFull,
    KeepScreenOn,
    GameCpu,
    Archive(usize),
    Import,
    FindSources,
    UseSource(usize),
    TransferFolder,
    Guide,
    ChooseFile,
    ImportKind(usize),
    ImportSync,
    New,
    ToggleRail,
    ScrollRail(i32),
    SetSearch(Search),
    EditSite(Option<usize>),
    MoveSite(usize, i32),
    SitePage(i32),
    Organize(Organize),
    Split(split::Command),
    Find(finder::Command),
    NewGroup,
    SaveGroup,
    ChooseExtension,
    Bitwarden,
    Pin(tools::Tool),
    Bind(usize),
    Captured(keys::Chord),
    DefaultKey(usize),
    OpenExtension(String),
    OpenExtensionLink(String),
    ChangeExt(String),
    MoveGroup(String),
    OpenGroup(usize),
    Close(u64),
    CloseCurrent,
    Reopen,
    Select(u64),
    Cycle(bool),
    Focus,
    PlaceEdit(bool),
    Submit,
    Back,
    Forward,
    Reload,
    Home,
    ToggleOled,
    ToggleSaver,
    ToggleTextSize,
    ToggleToolNames,
    Dismiss,
    Mode(Mode),
    Site(Option<Engine>),
    TabEngine(Option<Engine>),
    TryEngine,
    Show(Panel),
    ExitPanel,
    Bookmark,
    Send,
    Go(String),
    Sync,
    Full,
    Borderless,
    #[cfg(debug_assertions)]
    CloseApp,
    Scroll(i32),
    Apply,
    Unload,
}
impl Action {
    // Allow-list actions which can run without touching persistent storage,
    // switching engines, launching an isolated game or pairing a phone.
    pub fn in_private(&self) -> bool {
        #[cfg(debug_assertions)]
        if *self == Self::CloseApp {
            return true;
        }
        matches!(
            self,
            Self::Incognito
                | Self::EndPrivate
                | Self::New
                | Self::ToggleRail
                | Self::ScrollRail(_)
                | Self::SetSearch(_)
                | Self::Show(Panel::Search | Panel::FindTabs)
                | Self::Find(_)
                | Self::Scroll(_)
                | Self::Close(_)
                | Self::CloseCurrent
                | Self::Select(_)
                | Self::Cycle(_)
                | Self::Focus
                | Self::PlaceEdit(_)
                | Self::Submit
                | Self::Back
                | Self::Forward
                | Self::Reload
                | Self::Home
                | Self::ToggleOled
                | Self::ToggleSaver
                | Self::Dismiss
                | Self::Show(Panel::Tools | Panel::Category(_) | Panel::Music | Panel::Volume)
                | Self::Sound(_)
                | Self::ExitPanel
                | Self::Go(_)
                | Self::Full
                | Self::Borderless
        )
    }
}
pub enum Event {
    Restore,
    External(String),
    ServoLocation,
    Extensions(u64, Result<Vec<chromium::Extension>, String>),
    ExtensionAction(String, tools::ExtensionAction),
    Updated(Result<(), String>),
    BitwardenAdded(Result<(String, tools::ExtensionAction), String>),
    VaultReady(u64, Result<chromium::Vault, String>),
    VaultClosed(u64, bool),
    Action(Action),
    Environment(u64, Result<chromium::Environment, String>),
    Created(u64, Result<chromium::Page, String>),
    Exited(u32),
    Game(game::Signal, HWND),
    PlayUsage(HWND, usize),
    Renderers(u64, Option<Vec<chromium::usage::Renderer>>),
    #[cfg(debug_assertions)]
    GameSample(u32),
    Preference(Action),
    PageFocus(u64),
    BrowserFocus,
    FindQuery,
    SystemSleep(bool),
    WindowVisibility,
    RailPeek(bool),
    SplitChanged,
    Title(u64, String),
    IconChanged(u64),
    SiteIcon(u64, u64, Option<paint::SiteIcon>),
    Loading(u64, u64),
    Loaded(u64, u64, bool),
    Location(u64, String),
    NewWindow(u64, chromium::WindowRequest),
    WindowClosed(u64),
    ExtensionLink(u64, String),
    Video(u64, bool),
    Volume(u64, u64, i32),
    Suspended(u64, bool),
    Failed(u64),
    Tick,
    Layout,
    Activate(bool),
}
pub struct Tab {
    // Unlike a view ticket, this identity survives unloading or changing engines.
    pub id: u64,
    pub group: String,
    pub space: u32,
    pub pinned: bool,
    pub last_in_space: bool,
    pub engine_choice: Option<Engine>,
    servo_fallback: bool,
    pub ticket: u64,
    pub opener: Option<u64>,
    // Session-local tab ID, independent of the live renderer's opener ticket.
    // Keep it through navigation and engine changes, never across a restart.
    pub return_to: Option<u64>,
    pub title: String,
    pub url: String,
    pub engine: Option<Engine>,
    pub why: &'static str,
    pub page: Option<chromium::Page>,
    pub servo: Option<servo::Servo>,
    pub loading: bool,
    navigation: Option<u64>,
    pub error: Option<String>,
    pub hidden: Option<Instant>,
    pub parked: Option<Profile>,
    pub parked_timer: Option<player::Countdown>,
    pub held_for_game: bool,
    pub volume: music::Volume,
    boost_id: u64,
    pub applied: u16,
    retry_volume: Option<Instant>,
}

pub struct App {
    pub hwnd: HWND,
    pub edit: HWND,
    pub top_edit: bool,
    pub scale: f32,
    pub w: i32,
    pub h: i32,
    pub base: PathBuf,
    pub archive: transfer::Archive,
    pub source_root: PathBuf,
    pub sources: Vec<transfer::local::Source>,
    review: Option<transfer::Review>,
    pub player: Option<Player>,
    pub isolated: bool,
    pub game_job: Option<player::GameJob>,
    pub game: game::Bridge,
    pub private: bool,
    pub music: music::Music,
    pub display: player::Display,
    pub timer_voice: player::Voice,
    timer_display: Option<u32>,
    pub timer_badge_until: Option<Instant>,
    pub prefs: Prefs,
    settings_readable: bool,
    pub library: Shared,
    pub pairing: Option<pair::Pair>,
    pub panel: Panel,
    pub scroll: usize,
    pub was_tabs: bool,
    pub pair_status: Option<String>,
    pub extensions: Vec<chromium::Extension>,
    bitwarden_job: Option<bitwarden::Job>,
    extension_host: Option<chromium::Page>,
    host_ticket: u64,
    extension_query: Option<u64>,
    adding_bitwarden: bool,
    pub vault: Option<chromium::Vault>,
    pub popup: Option<popup::Popup>,
    pub peek_rail: bool,
    pub settings: Option<settings::Window>,
    vault_ticket: u64,
    pub extension_selected: Option<String>,
    store: persistence::Store,
    closed: closed::History,
    pub finder: finder::Finder,
    pub usage: usage::Monitor,
    pub spaces: Vec<session::Space>,
    pub group_styles: Vec<session::GroupStyle>,
    pub splits: split::Layouts,
    pub split_axis: split::Axis,
    pub drag: Option<split::Drag>,
    pub tab_drag: Option<drag::RailDrag>,
    pub organizing_tab: Option<u64>,
    pub pending_color: u8,
    pub tabs: Vec<Tab>,
    pub sel: usize,
    pub first: usize,
    pub manual_scroll: bool,
    pub site_page: usize,
    pub hits: Vec<(Area, Action)>,
    pub(crate) hints: crate::hints::Hints,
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
    pending_windows: std::collections::BTreeMap<u64, (u64, chromium::WindowRequest)>,
    edit_font: HFONT,
    font_size: i32,
    edit_pos: RECT,
    pub video: bool,
    pub next_tick: u32,
    pending_save: Option<Instant>,
    servo_failed: std::collections::HashSet<String>,
    #[cfg(debug_assertions)]
    pub probe: Option<crate::probe::Probe>,
}
impl App {
    pub fn new(
        hwnd: HWND,
        edit: HWND,
        base: PathBuf,
        play: bool,
        private: bool,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        let library = Library::open(base.join("Library.json"))?;
        let previous = if private {
            Session::default()
        } else {
            Session::open_profile(&base)?
        };
        let mut tabs: Vec<_> = previous
            .open
            .clone()
            .into_iter()
            .map(Tab::from_link)
            .collect();
        if tabs.is_empty() {
            tabs.push(Tab {
                space: previous.spaces[0].id,
                ..Tab::home()
            });
        }
        if play {
            tabs.truncate(1);
        }
        let sel = previous.active.min(tabs.len() - 1);
        let player = play.then(|| Player::new(&base));
        let loaded = Prefs::read(&base.join("Preferences.json"));
        let settings_readable = loaded.is_ok();
        let mut prefs = loaded.unwrap_or_default();
        if play || private {
            prefs.mode = Mode::Chromium;
        }
        if play {
            prefs.saver = false;
        }
        Ok(Self {
            hwnd,
            edit,
            top_edit: false,
            w: 1100,
            h: 720,
            scale: 1.,
            prefs,
            settings_readable,
            source_root: base
                .parent()
                .ok_or("Missing local data folder.")?
                .to_path_buf(),
            sources: vec![],
            review: None,
            base,
            player,
            isolated: play,
            // Install the Play-only job before creating its WebView2 environment.
            game: Default::default(),
            game_job: if play {
                player::GameJob::create().ok()
            } else {
                None
            },
            private,
            music: Default::default(),
            display: Default::default(),
            timer_voice: Default::default(),
            timer_display: None,
            timer_badge_until: None,
            archive: Default::default(),
            library: Arc::new(Mutex::new(library)),
            pairing: None,
            panel: Panel::Page,
            scroll: 0,
            was_tabs: false,
            pair_status: None,
            extensions: vec![],
            bitwarden_job: None,
            extension_host: None,
            host_ticket: 0,
            extension_query: None,
            adding_bitwarden: false,
            vault: None,
            popup: None,
            peek_rail: false,
            settings: None,
            vault_ticket: 0,
            extension_selected: None,
            spaces: previous.spaces.clone(),
            group_styles: previous.group_styles.clone(),
            splits: if play || private {
                Default::default()
            } else {
                panes::restore(&previous.layouts, &tabs)
            },
            split_axis: Default::default(),
            drag: None,
            tab_drag: None,
            organizing_tab: None,
            pending_color: 0,
            store: persistence::Store::new(previous),
            closed: Default::default(),
            finder: Default::default(),
            usage: Default::default(),
            tabs,
            sel,
            first: 0,
            manual_scroll: false,
            site_page: 0,
            hits: vec![],
            hints: crate::hints::Hints::default(),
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
            pending_windows: Default::default(),
            edit_font: HFONT::default(),
            font_size: 0,
            edit_pos: RECT::default(),
            video: false,
            next_tick: 0,
            pending_save: None,
            servo_failed: Default::default(),
            #[cfg(debug_assertions)]
            probe: None,
        })
    }
    pub fn archive_field(&self) -> Area {
        let width = (self.w - 80).min(728);
        bx((self.w - width) / 2, HEADER + 82, width - 112, 39)
    }
    fn find_imported(&mut self, filter: usize) {
        let Some(query) = edit::submitted_text(self.edit) else {
            return;
        };
        self.archive.search(filter, &query);
        self.scroll = 0;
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
        } else if self.game.docked() {
            if self.resting() || !self.panel.shows_page() {
                44
            } else {
                82
            }
        } else if self.player.is_some() {
            60
        } else if self.in_servo() && !self.splitting() && self.panel.shows_page() {
            TOP
        } else {
            HEADER
        }
    }
    pub fn notice(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now() + Duration::from_secs(4)));
    }
    pub fn refresh(&self) {
        if let Some(pop) = self
            .popup
            .as_ref()
            .filter(|_| self.panel.floating() || self.peek_rail)
        {
            pop.refresh();
        }
        self.refresh_chrome();
    }
    fn refresh_chrome(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    pub(crate) fn save_prefs(&mut self) {
        if let Some(w) = &self.settings {
            w.refresh();
        }
        if self.private {
            return;
        }
        if !self.settings_readable {
            self.notice(
                "Settings file unreadable. Original preserved. Changes last for this window.",
            );
            return;
        }
        if let Err(e) = write_atomic(
            &self.base.join("Preferences.json"),
            &serde_json::to_vec_pretty(&self.prefs).unwrap(),
        ) {
            self.notice(format!("Settings not saved. {e}"));
        }
    }
    pub fn address_rect(&self) -> Area {
        if self.game.docked() {
            return bx(39, 43, (self.w - 81).max(75), 33);
        }
        if self.player.is_some() && (!self.home() || self.top_edit) {
            return self.play_address();
        }
        if self.home() && (self.top_edit || self.splitting()) {
            return bx(167, TOP + 4, self.w - 260, 39);
        }
        self.search_rect()
    }
    pub(crate) fn play_usage_width(&self) -> i32 {
        if self.prefs.tool_names && self.w >= 830 {
            132
        } else {
            40
        }
    }
    pub(crate) fn play_address(&self) -> Area {
        bx(227, 10, self.w - 404 - self.play_usage_width(), 40)
    }
    pub fn search_rect(&self) -> Area {
        if self.home() {
            let w = (self.w - self.rail_width() - 70).min(646);
            let c = self.home_y();
            bx((self.w + self.rail_width() - w) / 2, c + 39, w, 56)
        } else {
            bx(167, TOP + 4, self.w - 300, 39)
        }
    }
    pub fn home_y(&self) -> i32 {
        HEADER + ((self.h - HEADER) * 42 / 100).max(146)
    }
    pub fn update_address(&self) {
        edit::set(
            self.edit,
            &self.current().url,
            if self.home() {
                "Search the web or type an address"
            } else {
                "Search or type an address"
            },
        );
    }
    fn focus_edit(&self) {
        unsafe {
            let _ = SetFocus(Some(self.edit));
            edit::select_all(self.edit);
        }
    }
    fn focus_web(&self) {
        if let Some(page) = self
            .current()
            .page
            .as_ref()
            .filter(|_| !self.resting() && self.panel == Panel::Page)
        {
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
        r.left = (self.rail_width() as f32 * self.scale).round() as i32;
        r.top = (self.header() as f32 * self.scale).round() as i32;
        if self.fullscreen.as_ref().is_some_and(|s| s.borderless) {
            let edge = screen::grip(self.scale);
            r.left = edge;
            r.top = edge;
            r.right -= edge;
            r.bottom -= edge;
        }
        r
    }
    pub fn layout(&mut self) {
        unsafe {
            let mut r = RECT::default();
            if GetClientRect(self.hwnd, &mut r).is_err() {
                return;
            }
            self.minimized =
                self.game.hidden() || IsIconic(self.hwnd).as_bool() || r.right < 1 || r.bottom < 1;
            if r.right > 0 && r.bottom > 0 && !IsIconic(self.hwnd).as_bool() {
                self.scale = (GetDpiForWindow(self.hwnd) as f32 / 96.).max(1.);
                self.w = (r.right as f32 / self.scale).round() as i32;
                self.h = (r.bottom as f32 / self.scale).round() as i32;
            }
            if self.minimized {
                self.cancel_rail_drag();
            }
            self.update_playback(Instant::now());
            self.apply_game_budget();
            self.trim_splits();
            let split = self.split_plan();
            let show = !self.minimized && self.panel.shows_page() && !self.resting();
            let groups = self.panel.uses_edit();
            let cover_home =
                self.panel.floating() && self.home() && !self.top_edit && !self.splitting();
            let need_edit = (show
                && !cover_home
                && self.fullscreen.is_none()
                && (!self.in_servo() || self.splitting()))
                || (groups && !self.minimized);
            if need_edit {
                let center = self.home()
                    && !groups
                    && !self.top_edit
                    && !self.splitting()
                    && !self.game.docked();
                let base = if center { 18. } else { 16. };
                let size = ((base + if self.prefs.large_text { 1. } else { 0. }) * self.scale)
                    .round() as i32;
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
                    edit::colors(self.edit, self.prefs.oled);
                }
                let a = if self.panel == Panel::Archive {
                    self.archive_field()
                } else if self.panel.site_form() {
                    self.site_field()
                } else {
                    self.address_rect()
                };
                let pad = if groups {
                    14
                } else if center {
                    51
                } else {
                    39
                };
                let pos = bx(
                    a.x + pad,
                    a.cy() - 11,
                    a.w - pad - if center { 55 } else { 15 },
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
                let rect = split.as_ref().and_then(|layout| layout.content(t.id));
                let visible = show
                    && if split.is_some() {
                        rect.is_some()
                    } else {
                        index == self.sel
                    };
                let bounds = rect.map_or(bounds, |area| area.pixels(self.scale));
                if visible {
                    t.hidden = None
                } else if t.live() && t.hidden.is_none() {
                    t.hidden = Some(Instant::now());
                }
                if let Some(p) = t.page.as_mut() {
                    if let Some(player) = self
                        .player
                        .as_ref()
                        .filter(|_| self.isolated || index == self.sel)
                    {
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
                    } else if let Some(mode) = t.parked {
                        if mode != Profile::Pause {
                            p.resume();
                        }
                        if mode == Profile::Focus && !p.mute(false) {
                            failed_mute = true;
                        }
                        p.position(bounds, false, mode == Profile::Afk);
                        if mode == Profile::Pause
                            && !t.loading
                            && !p.suspend(self.hwnd, t.ticket, true)
                        {
                            t.parked = Some(Profile::Afk);
                            p.position(bounds, false, true);
                        }
                    } else {
                        p.position(bounds, visible, self.prefs.saver);
                    }
                }
                if let Some(s) = t.servo.as_mut() {
                    s.position(bounds, visible);
                }
            }
            self.update_display_request();
            self.place_game(split.as_ref(), show);
            self.position_popup();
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
        edit::colors(self.edit, self.prefs.oled);
    }
    pub(crate) fn set_panel(&mut self, p: Panel) {
        self.hints.hide();
        self.cancel_rail_drag();
        if matches!(self.panel, Panel::AfkTimer(_)) {
            self.timer_voice.stop_preview();
        }
        if p != Panel::Vault {
            self.extension_selected = None;
            self.vault = None;
            self.vault_ticket = 0;
        }
        if !matches!(
            p,
            Panel::Extensions
                | Panel::Addons
                | Panel::Vault
                | Panel::Bitwarden
                | Panel::DownloadBitwarden
                | Panel::Install(_)
                | Panel::RemoveExt(_)
        ) && !self.adding_bitwarden
        {
            self.host_ticket = 0;
            self.extension_host = None;
        }
        if !matches!(
            p,
            Panel::Extensions | Panel::Addons | Panel::RemoveExt(_) | Panel::Install(_)
        ) {
            self.extensions.clear();
        }
        if self.fullscreen.is_some()
            && p != Panel::Page
            && !(self.player.is_some()
                && matches!(p, Panel::Profiles | Panel::AfkTimer(_) | Panel::GameUsage))
        {
            self.set_full(false);
        }
        if p != Panel::Sync {
            self.pairing = None;
        }
        if let Panel::Library(tabs) = p {
            self.was_tabs = tabs;
        }
        let was_group = self.panel.uses_edit();
        if p != Panel::Sources && p != Panel::Reading && p != Panel::Preview {
            self.sources.clear();
        }
        if !matches!(p, Panel::Archive | Panel::Preview | Panel::ClearArchive) {
            self.archive = Default::default();
        }
        if p != Panel::Page {
            self.peek_rail = false;
        }
        if !p.organizer() {
            self.organizing_tab = None;
        } else if self.organizing_tab.is_none() {
            self.organizing_tab = Some(self.current().id);
        }
        if let Panel::EditGroup(name) = &p {
            self.pending_color = name
                .as_ref()
                .map_or_else(|| self.next_group_color(), |n| self.group_style(n).color);
        }
        if let Panel::EditSpace(id) = &p {
            self.pending_color = self
                .spaces
                .iter()
                .find(|s| Some(s.id) == *id)
                .map(|s| s.color)
                .unwrap_or(self.spaces.len() as u8 % session::PALETTE_SIZE);
        }
        if self.panel == Panel::FindTabs || p == Panel::FindTabs {
            self.finder = Default::default();
        }
        self.panel = p;
        self.scroll = 0;
        if self.panel == Panel::FindTabs {
            self.rebuild_finder(false);
        }
        self.hover = None;
        self.toast = None;
        if self.panel == Panel::Archive {
            edit::set(
                self.edit,
                &self.archive.query,
                "Search titles, folders or addresses",
            );
        } else if let Panel::SiteAddress(index) = self.panel {
            let start = index
                .and_then(|i| self.prefs.sites.get(i))
                .map(|s| s.url.as_str())
                .unwrap_or_else(|| {
                    if self.home() {
                        ""
                    } else {
                        self.current().url.as_str()
                    }
                });
            edit::set(self.edit, start, "example.com");
        } else if let Panel::SiteName(_, ref site) = self.panel {
            edit::set(self.edit, &site.title, "Website name");
        } else if was_group {
            self.update_address();
        }
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
        self.layout();
        if matches!(
            self.panel,
            Panel::Extensions | Panel::Addons | Panel::Vault | Panel::Bitwarden
        ) {
            self.query_extensions();
        }
        if self.panel.site_form() {
            self.focus_edit();
        } else if self.panel.has_name_field() {
            self.prepare_name_field();
        }
    }
    pub fn begin_review(&mut self, input: transfer::Input) {
        if self.review.is_some() {
            self.notice("The previous preview is finishing. Try again shortly.");
            return;
        }
        let library = self.library.lock().unwrap().data.clone();
        match input.review(self.base.clone(), library) {
            Ok(job) => {
                self.review = Some(job);
                self.set_panel(Panel::Reading);
            }
            Err(_) => self.notice("Could not start the preview. Try again."),
        }
    }
    fn review_back(&mut self) {
        self.set_panel(if self.sources.is_empty() {
            Panel::Import
        } else {
            Panel::Sources
        });
    }
    fn update_full_exit(&mut self) {
        if self.fullscreen.is_none() {
            return;
        }
        let show = !self.minimized && self.panel == Panel::Page;
        let mode = self.player.as_ref().map(|p| p.mode);
        if let Some(screen) = self.fullscreen.as_mut() {
            screen.update(self.hwnd, show, self.w, self.scale, mode, &self.prefs);
        }
    }
    fn enter_screen(&mut self, borderless: bool) {
        if self.game.docked()
            || self.minimized
            || (self.resting() && !borderless)
            || !self.current().live()
            || self.fullscreen.is_some()
        {
            return;
        }
        if let Some(p) = &mut self.player {
            p.pending_full = false;
        }
        match screen::Screen::enter(self.hwnd, &self.current().url, borderless) {
            Ok(screen) => self.fullscreen = Some(screen),
            Err(_) => self.notice("Could not change the window mode."),
        }
        self.layout();
    }
    fn set_full(&mut self, full: bool) {
        if full == self.fullscreen.is_some() {
            return;
        }
        if let Some(p) = &mut self.player {
            p.pending_full = false;
        }
        if full {
            self.enter_screen(false);
            return;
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
    fn add(&mut self, kind: &str) {
        if !web(&self.current().url) {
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
    pub fn do_action(&mut self, a: Action) {
        if self.tab_drag.is_some() && !matches!(a, Action::ScrollRail(_)) {
            self.cancel_rail_drag();
            if a == Action::ExitPanel {
                return;
            }
        }
        if self.private && !a.in_private() {
            self.notice("This feature is available in a regular window.");
            self.refresh();
            return;
        }
        if a == Action::Incognito {
            if self.private {
                self.new_tab();
            } else if let Err(e) = private::launch() {
                self.notice(format!("Could not open Incognito. {e}"));
            }
            return;
        }
        if self.isolated && self.game.docked() {
            match &a {
                Action::PopOut => {
                    self.pop_out();
                    return;
                }
                Action::Full | Action::Borderless => {
                    if !self.pop_out()
                        || (a == Action::Borderless
                            && self.fullscreen.as_ref().is_some_and(|s| s.borderless))
                    {
                        return;
                    }
                }
                _ => {}
            }
        }
        if self.player.is_some() {
            match &a {
                Action::Show(Panel::FindTabs) | Action::Find(_) if !self.isolated => {}
                Action::Scroll(_) if matches!(self.panel, Panel::FindTabs | Panel::GameUsage) => {}
                Action::Reopen if !self.isolated => {}
                Action::Play if !self.isolated => {
                    self.back_to_browser(false);
                    return;
                }
                Action::New | Action::Home if !self.isolated => {
                    self.back_to_browser(true);
                    return;
                }
                Action::Cycle(_) if !self.isolated && self.resting() => {
                    self.back_to_browser(false);
                    return;
                }
                Action::CloseCurrent if self.isolated && self.sel != 0 => {
                    self.close_tab(self.sel);
                    return;
                }
                Action::CloseCurrent if !self.isolated && self.home() => {
                    self.player = None;
                    self.close_tab(self.sel);
                    return;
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
            Action::Incognito => unreachable!(),
            Action::DefaultBrowser => {
                self.set_panel(Panel::Page);
                match default_browser::open_settings(self.hwnd) {
                    Ok(()) => self.notice("Choose Sable for HTTP and HTTPS in Windows Settings."),
                    Err(error) => self.notice(error),
                }
            }
            Action::Sound(c) => self.sound(c),
            Action::EndPrivate => {
                if self.private {
                    unsafe {
                        let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
            Action::GameWindow | Action::PlayLeft => self.start_game(a == Action::PlayLeft),
            Action::PopOut => {}
            Action::Play => self.enter_play(false),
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
            Action::Timer(command) => self.timer_command(command),
            Action::AfkSound
            | Action::AfkTrigger
            | Action::AutoFull
            | Action::KeepScreenOn
            | Action::GameCpu => {
                if a == Action::GameCpu && self.game_job.is_none() {
                    self.notice("Windows CPU control is unavailable for this window.");
                    self.refresh();
                    return;
                }
                if let Some(p) = self.player.as_mut() {
                    match a.change_play_option(p, &self.base) {
                        Ok(()) if self.isolated => self.notify_options_changed(),
                        Err(e) => self.notice(e),
                        _ => {}
                    }
                    self.layout();
                }
            }
            Action::Import => self.set_panel(Panel::Import),
            Action::FindSources if self.panel == Panel::Import => {
                self.sources = transfer::local::find(&self.source_root);
                self.set_panel(Panel::Sources);
            }
            Action::UseSource(i) if self.panel == Panel::Sources => {
                if let Some(source) = self.sources.get(i).cloned() {
                    self.begin_review(transfer::Input::Browser(source));
                }
            }
            Action::Guide | Action::TransferFolder if self.panel == Panel::Import => {
                if let Err(e) = transfer::open_help(a == Action::Guide) {
                    self.notice(e);
                }
            }
            Action::Guide | Action::TransferFolder | Action::FindSources | Action::UseSource(_) => {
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
            Action::ChooseFile => {
                if self.panel == Panel::Import {
                    if let Some(file) = transfer::choose(self.hwnd) {
                        self.begin_review(transfer::Input::File(file));
                    }
                }
            }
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
            Action::Configure(section) => {
                self.set_panel(Panel::Page);
                if let Err(e) = self.show_settings(section) {
                    self.notice(e);
                }
            }
            Action::TogglePeek => {
                self.prefs.hover_tabs = !self.prefs.hover_tabs;
                self.peek_rail = false;
                self.layout();
                self.save_prefs();
            }
            Action::Bind(_) | Action::DefaultKey(_) | Action::Captured(_) => {}
            Action::Pin(tool) => {
                if self.panel.tool_menu() {
                    self.toggle_pin(tool);
                }
            }
            Action::OpenExtensionLink(url) => {
                if self.panel == Panel::Vault
                    && self.vault.as_ref().and_then(|v| v.external_link.as_ref()) == Some(&url)
                    && model::web(&url)
                    && url.starts_with("https://")
                {
                    self.new_tab();
                    self.load(url);
                }
            }
            Action::OpenExtension(id) => {
                if self.prefs.mode == Mode::Lite {
                    self.set_panel(Panel::Engines);
                    self.notice("Extensions require Chromium.");
                } else if self.prefs.extension_actions.contains_key(&id) {
                    if self.panel == Panel::Vault && self.extension_selected.as_deref() == Some(&id)
                    {
                        self.do_action(Action::ExitPanel);
                    } else {
                        self.vault = None;
                        self.vault_ticket = 0;
                        self.extension_selected = Some(id);
                        self.set_panel(Panel::Vault);
                    }
                }
            }
            Action::Bitwarden => {
                if self.panel == Panel::Vault && self.extension_selected.is_some() {
                    self.vault = None;
                    self.vault_ticket = 0;
                    self.bitwarden();
                } else if matches!(
                    self.panel,
                    Panel::Bitwarden | Panel::Vault | Panel::DownloadBitwarden
                ) {
                    self.do_action(Action::ExitPanel);
                } else {
                    self.bitwarden();
                }
            }
            Action::ChooseExtension => {
                if let Some(dir) = chromium::choose_extension(self.hwnd) {
                    if std::path::Path::new(&dir).join("manifest.json").is_file() {
                        self.set_panel(Panel::Install(dir));
                    } else {
                        self.notice("Select a folder containing manifest.json.");
                    }
                }
            }
            Action::ChangeExt(id) => {
                if let Some(ext) = self.extensions.iter().find(|e| e.id == id) {
                    if let Err(e) = ext.change(self.hwnd, false) {
                        self.notice(e.to_string());
                    }
                }
            }
            Action::New => self.new_tab(),
            Action::ToggleRail => {
                if self.w < 820 && self.prefs.compact_tabs {
                    self.notice("Widen the window to expand the tab list.");
                }
                self.prefs.compact_tabs = !self.prefs.compact_tabs;
                self.save_prefs();
                self.layout();
            }
            Action::ScrollRail(delta) => {
                self.manual_scroll = true;
                self.first = self
                    .first
                    .saturating_add_signed(delta as isize)
                    .min(self.rail().rows.len().saturating_sub(self.rail_slots()));
            }
            Action::SetSearch(engine) => {
                self.prefs.search = engine;
                self.save_prefs();
                self.set_panel(Panel::Page);
                self.notice(format!("Search with {}", engine.label()));
            }
            Action::EditSite(index) => self.set_panel(Panel::SiteAddress(index)),
            Action::MoveSite(index, by) => self.move_site(index, by),
            Action::SitePage(direction) => {
                self.site_page = self.site_page.saturating_add_signed(direction as isize);
            }
            Action::Submit if self.panel.site_form() => self.save_site_form(),
            Action::Organize(op) => self.organize(op),
            Action::Find(cmd) => self.find_tabs(cmd),
            Action::Split(cmd) => self.split_command(cmd),
            Action::NewGroup => self.create_group(),
            Action::SaveGroup => self.save_group(),
            Action::MoveGroup(group) => {
                if group == session::DEFAULT || self.groups().contains(&group) {
                    self.move_group(group);
                }
            }
            Action::OpenGroup(i) => self.open_saved_group(i),
            Action::Select(id) => {
                if let Some(i) = self.rail_index(id) {
                    self.select(i);
                }
            }
            Action::Close(id) => {
                if let Some(i) = self.rail_index(id) {
                    self.user_close_tab(i);
                }
            }
            Action::CloseCurrent => self.user_close_tab(self.sel),
            Action::Reopen => self.reopen_closed(),
            Action::Cycle(forward) => self.cycle_tab(forward),
            Action::Go(url) => {
                if matches!(self.panel, Panel::Library(_) | Panel::Archive) && !self.home() {
                    self.new_tab();
                }
                self.load(url);
            }
            Action::Focus | Action::PlaceEdit(_) => {
                if self.in_servo() && !self.splitting() {
                    self.new_tab();
                }
                let select_all = a == Action::Focus;
                self.top_edit = self.home() && (select_all || a == Action::PlaceEdit(true));
                self.set_full(false);
                if self.panel != Panel::Page {
                    self.set_panel(Panel::Page);
                } else {
                    self.layout();
                }
                if select_all {
                    self.focus_edit();
                } else {
                    unsafe {
                        let _ = SetFocus(Some(self.edit));
                    }
                }
            }
            Action::Submit if self.panel == Panel::Archive => {
                self.find_imported(self.archive.filter)
            }
            Action::Submit => {
                let Some(input) = edit::submitted_text(self.edit) else {
                    return;
                };
                match self.prefs.search.address(&input) {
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
                    if self.isolated && self.sel != 0 && !p.can_go_back() {
                        self.close_tab(self.sel);
                    } else {
                        p.back();
                    }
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
            Action::ToggleTextSize | Action::ToggleToolNames => {
                if a == Action::ToggleTextSize {
                    self.prefs.large_text = !self.prefs.large_text;
                } else {
                    self.prefs.tool_names = !self.prefs.tool_names;
                }
                self.save_prefs();
                if !self.isolated && !self.private {
                    self.notify_options_changed();
                }
                self.layout();
            }
            Action::ToggleSaver => {
                self.prefs.saver = !self.prefs.saver;
                self.layout();
                self.save_prefs();
            }
            Action::TryEngine => {
                if let Panel::ConfirmTab(id, url, choice) = self.panel.clone() {
                    // Open only a regular URL. Leave the original document and
                    // its opener, forms and authentication state intact.
                    if self.current().id == id
                        && self.current().url == url
                        && web(&url)
                        && !sensitive(&url)
                    {
                        self.new_tab();
                        self.tabs[self.sel].engine_choice = choice;
                        self.load(url);
                    } else {
                        self.set_panel(Panel::Engines);
                        self.notice("The page has changed. Review its address first.");
                    }
                }
            }
            Action::Mode(mode) => {
                let will_close = self.tabs.iter().enumerate().any(|(i, t)| {
                    t.ticket != 0
                        && (mode != Mode::Auto || i == self.sel)
                        && t.engine != Some(self.decision_for(t, &t.url, mode).engine)
                });
                if will_close {
                    self.set_panel(Panel::Confirm(mode));
                } else {
                    self.route_change(mode, None);
                }
            }
            Action::TabEngine(engine) => self.choose_tab_engine(engine, false),
            Action::Site(engine) => {
                if !self.home() {
                    self.set_panel(Panel::ConfirmSite(host(&self.current().url), engine));
                }
            }
            Action::Show(panel) => {
                if self.panel == panel {
                    self.set_panel(Panel::Page)
                } else {
                    self.set_panel(panel);
                }
            }
            Action::ExitPanel
                if matches!(
                    self.panel,
                    Panel::SiteName(..) | Panel::SiteAddress(Some(_)) | Panel::RemoveSite(_)
                ) =>
            {
                self.set_panel(Panel::Sites)
            }
            Action::ExitPanel
                if matches!(
                    self.panel,
                    Panel::ConfirmTab(..)
                        | Panel::EngineDefaults
                        | Panel::SiteRules
                        | Panel::ConfirmSite(..)
                ) =>
            {
                self.set_panel(Panel::Engines)
            }
            Action::ExitPanel
                if matches!(self.panel, Panel::EditSpace(_) | Panel::RemoveSpace(_)) =>
            {
                self.set_panel(Panel::Spaces)
            }
            Action::ExitPanel if matches!(self.panel, Panel::DeleteSaved(_)) => {
                self.set_panel(Panel::Groups(true))
            }
            Action::ExitPanel if matches!(self.panel, Panel::CloseGroup(_)) => {
                self.set_panel(Panel::Groups(false))
            }
            Action::ExitPanel if self.panel == Panel::Sources => self.set_panel(Panel::Import),
            Action::ExitPanel if matches!(self.panel, Panel::Preview | Panel::Reading) => {
                self.review_back()
            }
            Action::ExitPanel if self.panel == Panel::ClearArchive => {
                self.set_panel(Panel::Archive);
            }
            Action::ExitPanel => {
                let preserve = self.panel.floating() && edit::modified(self.edit);
                if !matches!(
                    self.panel,
                    Panel::Profiles | Panel::AfkTimer(_) | Panel::GameUsage
                ) {
                    self.set_full(false);
                }
                self.set_panel(Panel::Page);
                if preserve {
                    unsafe {
                        let _ = SetFocus(Some(self.edit));
                    }
                } else {
                    self.update_address();
                    self.focus_web();
                }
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
            Action::Full | Action::Borderless => {
                let borderless = a == Action::Borderless;
                self.set_panel(Panel::Page);
                if self.current().live() {
                    let enter = self
                        .fullscreen
                        .as_ref()
                        .is_none_or(|f| f.borderless != borderless);
                    self.set_full(false);
                    if enter {
                        self.enter_screen(borderless);
                    }
                    self.focus_web();
                } else {
                    self.notice("Open a page first.");
                }
            }
            #[cfg(debug_assertions)]
            Action::CloseApp => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            Action::Scroll(change) if self.panel == Panel::FindTabs => self.scroll_finder(change),
            Action::Scroll(change) if self.panel == Panel::GameUsage => {
                self.scroll = self
                    .scroll
                    .saturating_add_signed(change as isize)
                    .min(self.usage.rows.len().saturating_sub(self.usage_rows()));
            }
            Action::Scroll(change) if self.panel.tool_menu() => {
                self.scroll = self
                    .scroll
                    .saturating_add_signed(change as isize)
                    .min(self.menu_tools().len().saturating_sub(self.menu_rows()));
            }
            Action::Scroll(change) => {
                let n = match self.panel {
                    Panel::Archive => self.archive.visible.len(),
                    Panel::Sources => self.sources.len(),
                    Panel::Extensions => self.extensions.len(),
                    Panel::Sites => self.prefs.sites.len(),
                    Panel::Split => self.split_candidates().len(),
                    Panel::Spaces => self.spaces.len(),
                    Panel::Groups(true) => self.saved().len(),
                    Panel::Groups(false) | Panel::TabGroups => self.group_choices().len(),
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
            Action::Unload => self.set_panel(Panel::Discard),
            Action::Apply => self.confirm_panel(),
        }
        self.refresh();
    }
    pub fn rows(&self) -> usize {
        if self.panel == Panel::Split {
            return self.split_rows();
        }
        if self.panel.organizer() {
            return self.organizer_rows();
        }
        ((self.h
            - HEADER
            - if self.panel == Panel::Archive {
                225
            } else {
                155
            })
            / 60)
            .max(1) as usize
    }

    fn tick(&mut self) {
        let now = Instant::now();
        self.update_rail_drag(now);
        self.poll_game(now);
        if self.music.playing() {
            if let Err(e) = self.music.tick() {
                self.notice(e);
            }
            if self.panel == Panel::Music {
                if let Some(pop) = &self.popup {
                    pop.refresh();
                }
            } else if self.panel.tool_menu() {
                self.refresh();
            }
        }
        for t in &mut self.tabs {
            if t.retry_volume.is_some_and(|at| now >= at) {
                // The first AudioContext is briefly suspended even on eligible pages.
                // An odd id marks the one allowed retry, a second failure is final.
                t.retry_volume = None;
                if let Some(page) = t.page.as_ref() {
                    if page
                        .volume(self.hwnd, t.ticket, t.boost_id, t.volume.level)
                        .is_err()
                    {
                        t.volume.level = t.applied;
                    }
                }
            }
        }
        if (self.panel != Panel::DownloadBitwarden || self.host_ticket == 0)
            && self
                .bitwarden_job
                .as_ref()
                .is_some_and(|job| job.is_finished())
        {
            self.bitwarden_ready();
        }
        if self.review.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self
                .review
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Unable to prepare a preview.".into()));
            // Leaving the preview before the read completes discards its result.
            if self.panel == Panel::Reading {
                match result {
                    Ok(archive) => {
                        self.archive = archive;
                        self.set_panel(Panel::Preview);
                    }
                    Err(e) => {
                        self.review_back();
                        self.notice(e);
                    }
                }
            }
        }
        self.update_full_exit();
        if self.pending_save.is_some_and(|until| now >= until) {
            self.store_tabs();
        }
        if self.toast.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.toast = None;
            self.refresh();
        }
        if self.timer_badge_until.is_some_and(|end| now >= end) {
            self.timer_badge_until = None;
            self.refresh();
        }
        if self.timer_voice.collect() {
            if let Some(w) = &self.settings {
                w.refresh();
            }
            self.refresh();
        }
        let mut relayout = self.update_playback(now);
        let mut retry = Vec::new();
        let opener = self.current().opener;
        let visible_split = if self.splitting() {
            self.splits.get(&self.current().space)
        } else {
            None
        };
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let Some(s) = &mut t.servo {
                match s.poll(self.hwnd) {
                    Ok(true) => {
                        t.loading = false;
                        relayout = true;
                    }
                    Err(e) => {
                        if !s.attached()
                            && self.prefs.mode != Mode::Lite
                            && (i == self.sel
                                || visible_split
                                    .is_some_and(|tree| tree.contains(split::Pane::Tab(t.id))))
                        {
                            retry.push((i, t.url.clone()));
                        }
                        if t.engine_choice == Some(Engine::Servo) {
                            t.servo_fallback = true;
                        } else {
                            self.servo_failed.insert(host(&t.url));
                        }
                        t.fail(e);
                        relayout = true;
                    }
                    _ => {}
                }
            }
            if self.prefs.saver
                && opener != Some(t.ticket)
                && t.parked.is_none()
                && (i != self.sel || self.player.is_none())
                && t.hidden.is_some_and(|at| now.duration_since(at) >= DELAY)
            {
                if let Some(p) = t.page.as_mut() {
                    let _ = p.suspend(self.hwnd, t.ticket, false);
                }
            }
        }
        for (i, url) in retry {
            self.tabs[i].why = "Servo could not start. Using Chromium.";
            self.start_view(i, url, Engine::Chromium);
            self.notice("Servo could not start. Using Chromium.");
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
        if let Some(ms) = self.game.poll_delay() {
            want(ms);
        }
        let now = Instant::now();
        if let Some(ms) = self.usage_schedule(now) {
            want(ms);
        }
        if let Some(ms) = self.scroll_delay(now) {
            want(ms);
        }
        if let Some(timer) = self.player.as_ref().and_then(|p| p.countdown) {
            want(timer.wake_ms(now, !self.minimized && self.panel == Panel::Page));
        }
        if let Some(end) = self.timer_badge_until {
            want(end.saturating_duration_since(now).as_millis().max(1) as u32);
        }
        if self.timer_voice.active() {
            want(250);
        }
        if self.player.as_ref().is_some_and(|p| p.needs_clock()) {
            want(1000);
        }
        if self.music.playing() {
            want(if self.panel == Panel::Music { 300 } else { 500 });
        }
        if self.tabs.iter().any(|t| t.retry_volume.is_some()) {
            want(250);
        }
        if self.bitwarden_job.is_some() {
            want(250);
        }
        if self.review.is_some() {
            want(60);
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
        for (i, t) in self.tabs.iter().enumerate() {
            if let Some(timer) = t.parked_timer {
                want(timer.wake_ms(now, false));
            }
            if let Some(s) = &t.servo {
                want(if s.attached() { 2500 } else { 60 });
            }
            if self.prefs.saver
                && self.current().opener != Some(t.ticket)
                && t.parked.is_none()
                && (i != self.sel || self.player.is_none())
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
        let persist = event.affects_session(self.player.is_some() && !self.isolated);
        let refresh_finder = self.panel == Panel::FindTabs
            && (persist
                || matches!(
                    &event,
                    Event::Created(..)
                        | Event::Layout
                        | Event::Location(..)
                        | Event::ServoLocation
                        | Event::External(_)
                ));
        match event {
            #[cfg(debug_assertions)]
            Event::GameSample(phase) if self.game.test && self.isolated && self.probe.is_none() => {
                probe::game::sample(self, phase)
            }
            #[cfg(debug_assertions)]
            Event::GameSample(_) => {}
            Event::Game(signal, other) => self.game_signal(signal, other),
            Event::PlayUsage(from, value) => self.receive_play_usage(from, value),
            Event::Renderers(id, result) => self.receive_renderers(id, result),
            Event::SplitChanged => {}
            Event::Preference(action) => self.setting_action(action),
            Event::RailPeek(_) if self.tab_drag.is_some() => {}
            Event::RailPeek(open) => {
                let open = open
                    && self.prefs.hover_tabs
                    && self.panel == Panel::Page
                    && self.rail_width() == 56
                    && !self.minimized;
                if self.peek_rail != open {
                    self.peek_rail = open;
                    self.position_popup();
                }
            }
            Event::BrowserFocus => self.activate_game(false),
            Event::FindQuery => {
                self.read_finder();
            }
            Event::PageFocus(ticket) => {
                self.game_focus(ticket);
                self.focus_pane(ticket);
                // A renderer is a separate child window. Pointer messages over
                // its surface never reach the browser's own WM_LBUTTONDOWN.
                if self.current().ticket == ticket
                    && (self.panel.engine_menu()
                        || self.panel.organizer()
                        || self.panel == Panel::Split)
                {
                    self.set_panel(Panel::Page);
                    self.focus_web();
                }
            }
            Event::ExtensionAction(id, entry) => {
                self.extension_query = None;
                if !self.private
                    && !self.isolated
                    && entry.url(&id).is_some()
                    && self.prefs.bitwarden_id.as_ref() != Some(&id)
                {
                    self.prefs.extension_actions.insert(id, entry);
                    self.save_prefs();
                }
            }
            Event::BitwardenAdded(result) => {
                self.adding_bitwarden = false;
                match result {
                    Ok((id, action)) => {
                        self.prefs.extension_actions.insert(id.clone(), action);
                        self.prefs.bitwarden_id = Some(id);
                        self.prefs.has_extensions = true;
                        self.save_prefs();
                        if self.panel == Panel::DownloadBitwarden {
                            self.bitwarden();
                        } else {
                            self.query_extensions();
                            self.notice("Bitwarden installed. Open it from Extensions.");
                        }
                    }
                    Err(e) => {
                        if self.panel == Panel::DownloadBitwarden {
                            self.set_panel(Panel::Extensions);
                        }
                        self.notice(e);
                    }
                }
                self.refresh();
            }
            Event::VaultReady(id, result) => {
                if self.panel == Panel::Vault && id == self.vault_ticket {
                    match result {
                        Ok(v) => {
                            self.vault = Some(v);
                            self.layout();
                            if self.active {
                                if let Some(v) = self.vault.as_ref() {
                                    v.focus();
                                }
                            }
                        }
                        Err(e) => {
                            self.set_panel(Panel::Extensions);
                            self.notice(e);
                        }
                    }
                    self.refresh();
                }
            }
            Event::VaultClosed(id, failed)
                if id == self.vault_ticket && self.panel == Panel::Vault =>
            {
                if failed {
                    self.set_panel(Panel::Extensions);
                    self.notice("WebView2 could not open this extension page.");
                    self.refresh();
                } else {
                    self.do_action(Action::ExitPanel);
                }
            }
            Event::VaultClosed(..) => {}
            Event::Extensions(request, result) => self.receive_extensions(request, result),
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
            Event::Restore => {
                self.select(self.sel);
                if self.home() {
                    self.game_loaded(true);
                }
            }
            Event::External(url) => {
                if !self.private && !self.isolated && navigable(&url) {
                    if self.player.is_some() {
                        self.back_to_browser(true);
                    } else if !self.home() || edit::modified(self.edit) {
                        self.new_tab();
                    }
                    self.load(url);
                    self.store_tabs();
                }
            }
            Event::Action(a) => self.do_action(a),
            Event::Activate(yes) => {
                self.active = yes;
                self.activate_game(yes);
                if !yes {
                    self.cancel_rail_drag();
                }
                if !yes && self.peek_rail {
                    self.peek_rail = false;
                    self.position_popup();
                }
                self.update_full_exit();
                if self.player.is_some() {
                    self.layout();
                } else {
                    self.refresh();
                }
            }
            Event::WindowVisibility => self.update_display_request(),
            Event::SystemSleep(sleeping) => {
                self.display.suspend(sleeping);
                if !sleeping {
                    self.update_display_request();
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
                        if self.host_ticket != 0 {
                            self.init_edge(self.host_ticket);
                        }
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
                        if self.host_ticket != 0 {
                            self.extension_host_error(e.clone());
                        }
                        for t in &mut self.tabs {
                            if t.engine == Some(Engine::Chromium) && t.loading {
                                t.fail(format!("WebView2 unavailable. {e}"));
                            }
                        }
                        self.game_loaded(false);
                    }
                }
                self.layout();
            }
            Event::Created(id, res) => {
                if let Ok(p) = &res {
                    if !self.isolated && self.host_ticket != id {
                        p.watch_icons(self.hwnd, id);
                    }
                    if !self.chromium_pids.contains(&p.pid) {
                        self.chromium_pids.push(p.pid);
                    }
                }
                if let Some((source, request)) = self.pending_windows.remove(&id) {
                    self.finish_window(id, source, request, res);
                    self.schedule();
                    return;
                }
                if id == self.host_ticket && id != 0 {
                    self.host_ticket = 0;
                    match res {
                        Ok(page) => {
                            self.extension_host = Some(page);
                            self.query_extensions();
                            self.refresh();
                        }
                        Err(e) => self.extension_host_error(e),
                    }
                    return;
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
                        // An externally hosted runtime must never receive an
                        // unrelated process limit or a misleading status label.
                        if self
                            .game_job
                            .as_ref()
                            .is_some_and(|job| !job.contains(page.pid))
                        {
                            self.game_job = None;
                        }
                        let result = page.open(&t.url);
                        if let Err(e) = result {
                            t.fail(e.to_string());
                        } else {
                            t.page = Some(page);
                        }
                    }
                    Err(e) => t.fail(format!("Unable to open Chromium. {e}")),
                }
                if self.isolated && i == self.sel && self.tabs[i].error.is_some() {
                    self.game_loaded(false);
                }
                self.layout();
                if !self.isolated
                    && !self.private
                    && self.tabs[i].page.is_some()
                    && self.tabs.iter().filter(|t| t.page.is_some()).count() == 1
                {
                    self.query_extensions();
                }
                if self.sel == i
                    && self.panel == Panel::Page
                    && self.active
                    && !edit::modified(self.edit)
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
            Event::IconChanged(id) => {
                if let Some(i) = self.tab_index(id) {
                    if !self.tabs[i].loading {
                        if let Some(page) = &self.tabs[i].page {
                            page.request_icon(self.hwnd, id);
                        }
                    }
                }
            }
            Event::SiteIcon(id, version, image) => {
                if let Some(i) = self.tab_index(id) {
                    if self.tabs[i]
                        .page
                        .as_mut()
                        .is_some_and(|p| p.icon.accept(version, image))
                        && (self.panel == Panel::FindTabs
                            || self.tabs[i].space == self.current().space && self.rail_width() > 0)
                    {
                        self.refresh();
                    }
                }
            }
            Event::Title(id, title) => {
                if let Some(i) = self.tab_index(id) {
                    let title = clean_title(&title);
                    if !title.is_empty() && title != self.tabs[i].title {
                        let old_title = std::mem::replace(&mut self.tabs[i].title, title);
                        // Coalesce frequent title updates on streaming and messaging sites.
                        self.pending_save
                            .get_or_insert_with(|| Instant::now() + Duration::from_secs(2));
                        if self.panel == Panel::FindTabs {
                            self.finder_title_changed(i, &old_title);
                        }
                        // Active Play has no title in its header. Usage rows get
                        // a fresh title on the next sample, never at frame rate.
                        if !self.minimized
                            && self.tabs[i].space == self.current().space
                            && ((self.player.is_none() && self.fullscreen.is_none())
                                || self.resting())
                        {
                            self.refresh_chrome();
                            if self.peek_rail {
                                if let Some(pop) = &self.popup {
                                    pop.refresh();
                                }
                            }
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
                        self.pending_save
                            .get_or_insert_with(|| Instant::now() + Duration::from_millis(600));
                    }
                    if i == self.sel
                        && !self.panel.uses_edit()
                        && !edit::modified(self.edit)
                        && unsafe { GetFocus() } != self.edit
                    {
                        self.update_address();
                    }
                    self.refresh();
                }
            }
            Event::Loading(id, navigation) => {
                self.game.source_navigated(id);
                self.cancel_windows(id);
                if let Some(i) = self.tab_index(id) {
                    self.tabs[i].begin_navigation(navigation);
                    self.refresh();
                }
            }
            Event::Loaded(id, navigation, ok) => {
                if let Some(i) = self.tab_index(id) {
                    if !self.tabs[i].finish_navigation(navigation) {
                        return;
                    }
                    if ok && !self.isolated {
                        if let Some(page) = &self.tabs[i].page {
                            page.request_icon(self.hwnd, id);
                        }
                    }
                    if let Some(p) = self.player.as_mut().filter(|_| i == self.sel) {
                        let launch = std::mem::take(&mut p.pending_full);
                        if launch && ok && i == self.sel && self.active && self.panel == Panel::Page
                        {
                            self.set_full(true);
                        }
                        self.layout();
                    }
                    if self.isolated && i == self.sel {
                        self.game_loaded(ok);
                    }
                    if !ok && i == self.sel {
                        self.notice("Page could not finish loading. Check your connection.");
                    }
                    self.refresh();
                }
            }
            Event::Volume(ticket, token, result) => {
                if let Some(i) = self.tab_index(ticket) {
                    let t = &mut self.tabs[i];
                    if t.boost_id != token {
                        return;
                    }
                    if result == 1 {
                        t.applied = t.volume.level;
                    } else if result == -2 && token & 1 == 0 {
                        t.boost_id |= 1;
                        t.retry_volume = Some(Instant::now() + Duration::from_millis(250));
                    } else {
                        t.volume.level = t.applied;
                        t.volume.boost |= t.applied > 100;
                        if i == self.sel && self.panel == Panel::Volume {
                            self.notice(match result {
                                -2 => "Click Play on the video, then try again.",
                                -1 => "Protected or cross-site audio cannot be adjusted.",
                                _ => "Play audio or video on this page first.",
                            });
                        }
                    }
                    self.refresh();
                }
            }
            Event::Suspended(id, ok) => {
                if let Some(i) = self.tab_index(id) {
                    if let Some(p) = &mut self.tabs[i].page {
                        p.pending = false;
                        p.suspended = ok;
                        if !ok {
                            // Do not immediately issue another TrySuspend if the
                            // runtime has just declined to pause a parked page.
                            if self.tabs[i].parked == Some(Profile::Pause) {
                                self.tabs[i].parked = Some(Profile::Afk);
                                self.notice(
                                    "The original tab is hidden. Windows could not pause it.",
                                );
                            } else if (self.isolated || i == self.sel)
                                && self
                                    .player
                                    .as_ref()
                                    .is_some_and(|v| v.mode == Profile::Pause)
                            {
                                self.player.as_mut().unwrap().manual(Profile::Afk);
                                self.notice("Pause unavailable. Using AFK instead.");
                            }
                        }
                        self.layout();
                    }
                    self.refresh();
                }
            }
            Event::NewWindow(id, request) => self.request_window(id, request),
            Event::WindowClosed(id) => self.window_closed(id),
            Event::ExtensionLink(id, url) => {
                if self.panel == Panel::Vault {
                    // Extensions may start welcome links during setup. Keep these
                    // separate from website requests and require a native click.
                    if let Some(v) = self.vault.as_mut().filter(|_| id == self.vault_ticket) {
                        v.external_link = Some(url);
                        self.refresh();
                    }
                }
            }
            Event::Video(id, full) => {
                if self.tab_index(id) == Some(self.sel)
                    && self.panel == Panel::Page
                    && !self.resting()
                {
                    if full {
                        if self.game.docked() && !self.pop_out() {
                            return;
                        }
                        if self.fullscreen.as_ref().is_some_and(|s| s.borderless) {
                            self.set_full(false);
                        }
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
                self.cancel_windows(id);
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
        if refresh_finder && self.panel == Panel::FindTabs {
            self.rebuild_finder(true);
        }
        if persist {
            self.store_tabs();
        }
        self.schedule();
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.notify_game_close();
        self.sync_servo();
        self.store_tabs();
        self.pending_windows.clear();
        self.tabs.clear();
        self.pairing = None;
        if !self.edit_font.is_invalid() {
            unsafe {
                let _ = DeleteObject(self.edit_font.into());
            }
        }
    }
}
