//! Debug-only desktop scenarios. The coordinator owns timing, logging and
//! dispatch. Individual scenarios exercise native windows on a temporary profile.
use crate::paint::ToPixels;
use crate::{
    commands, default_browser, edit, keys,
    model::{self, Engine, Mode},
    music, paint, player,
    runtime::{post, WM_MOUSELEAVE},
    screen, session, settings, state, tools, transfer, Action, App, Event, Panel,
};
use sable_core::split;
use std::path::PathBuf;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
mod address;
mod appearance;
mod canvas;
mod capture;
mod customization;
mod desktop;
mod extension;
mod features;
mod finder;
mod fixtures;
pub mod game;
mod glass;
mod groups;
mod ime;
mod input;
mod launch;
mod main_split;
mod motion;
mod overlay;
mod panes;
mod play;
mod popups;
mod preferences;
mod private;
mod reopen;
mod spaces;
mod tabs;
mod timer;
mod usage;
mod window_modes;

pub use canvas::prepare_preview;
use capture::{capture, capture_surfaces, preview_size};
pub use fixtures::test_folder;
use play::Cpu;

fn renderer_matches(a: &App, visible: bool, low: bool, muted: bool, paused: bool) -> bool {
    a.current()
        .page
        .as_ref()
        .is_some_and(|p| p.check_profile(visible, low, muted, paused))
}

pub struct Probe {
    cpu: Cpu,
    baseline: u64,
    normal: RECT,
    play_exit: HWND,
    panes: main_split::Run,
    saw_space_hint: bool,
    saw_tab_hint: bool,
    saw_grip_hint: bool,
    appearance_reads: u64,
    ticket: u64,
    ime: Option<ime::Fixture>,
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
        let scenario = launch::Scenario::select(
            &if cfg!(feature = "canvas-preview") {
                vec!["--canvas-only".into()]
            } else {
                std::env::args().skip(1).collect::<Vec<_>>()
            },
            app.private,
            app.isolated,
            app.player.is_some(),
            resume,
        );
        if scenario.addon {
            fs::write(folder.join("extension-ready.json"), "pending").unwrap();
        }
        let log = File::create(folder.join(scenario.log)).unwrap();
        let server = fixtures::server(
            scenario
                .resume_path
                .map(|path| (app.current().url.as_str(), path)),
        );
        Self {
            cpu: Cpu::default(),
            baseline: 0,
            normal: RECT::default(),
            play_exit: HWND::default(),
            panes: Default::default(),
            saw_space_hint: false,
            saw_tab_hint: false,
            saw_grip_hint: false,
            appearance_reads: 0,
            ticket: 0,
            ime: None,
            phase: scenario.phase,
            since: Instant::now(),
            server,
            log,
            folder,
        }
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
            self.measure_frame(a);
            let _ = writeln!(
                self.log,
                "Full screen {:?}, visible editor {}, zoomed {}, current bounds valid {}",
                a.fullscreen.as_ref().map(|s| s.borderless),
                unsafe { IsWindowVisible(a.edit) }.as_bool(),
                unsafe { IsZoomed(a.hwnd) }.as_bool(),
                a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_bounds(a.bounds()))
            );
            self.end(
                a,
                &format!(
                    "FAIL timeout at tab {:?} error {:?} toast {:?} procs {:?} title {:?}",
                    a.current().engine,
                    a.current().error,
                    a.toast,
                    a.renderer.chromium_pids,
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
                    .installed
                    .iter()
                    .map(|e| (&e.name, e.enabled))
                    .collect::<Vec<_>>(),
                a.toast
            );
        }
        match self.phase {
            220..=229 | 250..=259 => self.popup_probe(a),
            230..=249 | 2280 | 2380 | 2490..=2496 => self.window_modes(a),
            260..=289 => self.space_probe(a),
            290..=329 => self.pane_probe(a),
            1000..=1099 => self.main_split_probe(a),
            1200..=1240 => self.motion_probe(a),
            1300..=1398 => self.canvas_probe(a),
            1400..=1499 => self.address_probe(a),
            1500..=1519 => self.overlay_probe(a),
            330..=399 | 1100..=1119 => self.game_probe(a),
            500..=529 | 600..=609 | 720..=739 => self.timer_probe(a),
            670..=719 => self.usage_probe(a),
            540..=599 | 610..=619 => self.group_probe(a),
            800..=849 => self.appearance_probe(a),
            850..=899 => self.glass_probe(a),
            900..=949 => self.tabs_probe(a),
            620..=669 => self.finder_probe(a),
            400..=414 | 416..=426 | 750..=753 => self.settings_probe(a),
            201..=213 => self.extension_probe(a, waited),
            90..=93 | 740..=742 => self.private_probe(a),
            70..=89 | 155..=156 | 530..=535 => self.features_probe(a, waited),
            94 | 141..=154 | 157..=167 | 415 | 1120..=1139 => self.customization_probe(a),
            40..=49 | 51..=58 => self.play_probe(a, waited),
            0..=2 | 61..=66 | 100..=112 | 120..=132 => self.input_probe(a),
            3..=16 | 21..=24 | 168 | 171 => self.desktop_probe(a),
            30..=38 => self.reopen_probe(a, waited),
            _ => self.end(a, "FAIL unknown desktop test phase"),
        }
    }
}
