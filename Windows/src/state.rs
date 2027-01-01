//! Window-scoped application state. Each feature implements its commands on
//! this owner. Windows resources stay on the UI thread for their whole lifetime.
use crate::player::{Player, Profile};
#[cfg(debug_assertions)]
use crate::probe;
use crate::session::{self, Link, Session, Snapshot};
use crate::{
    appearance, bitwarden, chromium, default_browser, edit,
    model::{self, Engine, Mode, *},
    music,
    paint::{self, bx, Area},
    pair::{self, Shared},
    player, popup, private, router,
    runtime::post,
    screen, servo, settings, tools, transfer,
};
use sable_core::split;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

mod actions;
mod audio;
pub(crate) mod bar;
pub(crate) mod canvas;
mod child;
mod closed;
mod confirmation;
mod document;
pub(crate) mod drag;
mod events;
mod extensions;
pub(crate) mod finder;
pub mod game;
mod groups;
mod home;
mod imports;
pub(crate) mod indicator;
mod layout;
mod library;
mod messages;
mod navigation;
mod organize;
mod panels;
mod renderer;
mod scheduler;
pub(crate) mod suggest;
mod tab;
mod window_modes;
pub use organize::Organize;
mod panes;
mod persistence;
mod playback;
pub(crate) mod rail;
pub(crate) mod shine;
pub(crate) mod usage;

/// The regular browser has a single strip. Play and full screen own their geometry.
pub const HEADER: i32 = 54;
pub(crate) const MAX_RAIL_WIDTH: i32 = 260;
const DELAY: Duration = Duration::from_secs(45);
pub use messages::{Action, Event, Panel};
pub use tab::Tab;

pub struct App {
    shine: shine::Shine,
    selection: indicator::Selection,
    pub(crate) canvas: canvas::Ribbon,
    pub(crate) canvas_default: bool,
    canvas_views: session::CanvasViews,
    pub(crate) stacks: canvas::Stacks,
    pub(crate) glass: crate::paint::GlassCache,
    pub(crate) colors: appearance::Palette,
    pub(crate) windual: appearance::Source,
    pub hwnd: HWND,
    pub edit: HWND,
    pub top_edit: bool,
    pub scale: f32,
    pub w: i32,
    pub h: i32,
    pub base: PathBuf,
    pub(crate) imports: imports::ImportState,
    pub player: Option<Player>,
    /// Only the current Play settings popup can be pinned. Never persist an overlay.
    pub(crate) profiles_pinned: bool,
    pub isolated: bool,
    pub game_job: Option<player::GameJob>,
    pub game: game::Bridge,
    pub private: bool,
    pub music: music::Music,
    pub display: player::Display,
    pub timer_voice: player::Voice,
    timer_display: Option<u32>,
    pub prefs: Prefs,
    settings_readable: bool,
    pub library: Shared,
    pub pairing: Option<pair::Pair>,
    pub panel: Panel,
    pub scroll: usize,
    pub was_tabs: bool,
    pub pair_status: Option<String>,
    pub(crate) extensions: extensions::ExtensionState,
    pub popup: Option<popup::Popup>,
    pub peek_rail: bool,
    pub settings: Option<settings::Window>,
    store: persistence::Store,
    closed: closed::History,
    pub finder: finder::Finder,
    pub(crate) suggestions: suggest::Suggestions,
    pub usage: usage::Monitor,
    pub spaces: Vec<session::Space>,
    pub group_styles: Vec<session::GroupStyle>,
    pub splits: split::Layouts,
    background_splits: Vec<(u32, split::Node)>,
    pub split_axis: split::Axis,
    pending_main_split: Option<u32>,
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
    pub active: bool,
    pub fullscreen: Option<screen::Screen>,
    pub minimized: bool,
    pub(crate) renderer: renderer::RendererState,
    edit_font: HFONT,
    font_size: i32,
    edit_pos: RECT,
    pub video: bool,
    pub next_tick: u32,
    pending_save: Option<Instant>,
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
        windual: appearance::Source,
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
        let (splits, background_splits) = if play || private {
            Default::default()
        } else {
            panes::restore_sets(&previous, &tabs)
        };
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
            shine: Default::default(),
            selection: Default::default(),
            canvas: Default::default(),
            canvas_default: false,
            canvas_views: canvas::restore_views(&previous, &tabs),
            stacks: canvas::Stacks::restore(&previous.stacks, &tabs),
            glass: Default::default(),
            colors: appearance::Palette::default(),
            windual,
            hwnd,
            edit,
            top_edit: false,
            w: 1100,
            h: 720,
            scale: 1.,
            prefs,
            settings_readable,
            imports: imports::ImportState::new(&base)?,
            suggestions: suggest::Suggestions::new(&base, !private && !play),
            base,
            player,
            profiles_pinned: false,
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
            library: Arc::new(Mutex::new(library)),
            pairing: None,
            panel: Panel::Page,
            scroll: 0,
            was_tabs: false,
            pair_status: None,
            extensions: Default::default(),
            popup: None,
            peek_rail: false,
            settings: None,
            spaces: previous.spaces.clone(),
            group_styles: previous.group_styles.clone(),
            splits,
            background_splits,
            split_axis: Default::default(),
            pending_main_split: None,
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
            active: true,
            fullscreen: None,
            minimized: false,
            renderer: Default::default(),
            edit_font: HFONT::default(),
            font_size: 0,
            edit_pos: RECT::default(),
            video: false,
            next_tick: 0,
            pending_save: None,
            #[cfg(debug_assertions)]
            probe: None,
        })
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
    pub fn notice(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now() + Duration::from_secs(4)));
        if self.live_notice() {
            // The editor and a live page share one floating surface. Give
            // a new notice its dismiss target and preserve the user's draft.
            self.suggestions.close();
            self.position_popup();
        }
    }
    pub fn refresh(&self) {
        if let Some(pop) = self.popup.as_ref().filter(|_| {
            self.panel.floating()
                || self.peek_rail
                || self.live_notice()
                || self.suggestions.visible()
        }) {
            pop.refresh();
        }
        self.refresh_chrome();
    }
    fn refresh_chrome(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| id != 0 && t.ticket == id)
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.notify_game_close();
        self.sync_servo();
        let _ = self.suggestions.flush();
        self.store_tabs();
        self.renderer.pending_windows.clear();
        self.tabs.clear();
        self.pairing = None;
        if !self.edit_font.is_invalid() {
            unsafe {
                let _ = DeleteObject(self.edit_font.into());
            }
        }
    }
}
