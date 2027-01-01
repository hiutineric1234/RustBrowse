//! Owned settings window. It never takes over a browser tab. Key capture,
//! scrolling, hover state and hit targets belong to this window alone.
mod shortcuts;
use crate::{
    appearance, default_browser,
    paint::Area,
    player,
    runtime::{paint_with_app, post, try_with_app, try_with_app_mut, WM_MOUSELEAVE},
    tools::Tool,
    Action, App, Event,
};
pub use shortcuts::{key_event, Filter, KeyNav};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Section {
    General,
    Appearance,
    TabFont,
    Performance,
    Play,
    AfkTimer,
    Toolbar,
    Shortcuts,
    Data,
    Reset,
}
impl Section {
    pub const ALL: [Self; 7] = [
        Self::General,
        Self::Appearance,
        Self::Performance,
        Self::Play,
        Self::Toolbar,
        Self::Shortcuts,
        Self::Data,
    ];
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::General => ("General", "globe"),
            Self::Appearance => ("Appearance", "moon"),
            Self::TabFont => ("Tab font", "rail"),
            Self::Performance => ("Performance", "leaf"),
            Self::Play => ("Play window", "game"),
            Self::AfkTimer => ("AFK timer", "timer"),
            Self::Toolbar => ("Toolbar", "pin"),
            Self::Shortcuts => ("Shortcuts", "keyboard"),
            Self::Data => ("Data and sync", "sync"),
            Self::Reset => ("Restore shortcuts", "keyboard"),
        }
    }
}

pub struct Window {
    pub hwnd: HWND,
    pub section: Section,
    pub scroll: usize,
    pub capture: Option<usize>,
    pub filter: Filter,
    pub focused: Option<usize>,
    pub message: Option<String>,
    pub play: player::Options,
    pub hits: Vec<(Area, Action)>,
    pub hover: Option<Action>,
    pressed: Option<Action>,
}
impl Window {
    fn new(parent: HWND, section: Section) -> windows::core::Result<Self> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = w!("Sable.Preferences");
            let window = WNDCLASSW {
                hInstance: instance,
                lpszClassName: class,
                lpfnWndProc: Some(procedure),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: LoadIconW(Some(instance), PCWSTR(101 as _)).unwrap_or_default(),
                ..Default::default()
            };
            if RegisterClassW(&window) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(windows::core::Error::from_thread());
            }
            let mut parent_bounds = RECT::default();
            GetWindowRect(parent, &mut parent_bounds)?;
            let dpi = GetDpiForWindow(parent) as f32 / 96.;
            let monitor = MonitorFromWindow(parent, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let r = info.rcWork;
            let width = ((830. * dpi) as i32).min(r.right - r.left);
            let height = ((604. * dpi) as i32).min(r.bottom - r.top);
            let x = ((parent_bounds.left + parent_bounds.right - width) / 2)
                .clamp(r.left, r.right - width);
            let y = ((parent_bounds.top + parent_bounds.bottom - height) / 2)
                .clamp(r.top, r.bottom - height);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                w!("Sable Settings"),
                WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_CLIPCHILDREN,
                x,
                y,
                width,
                height,
                Some(parent),
                None,
                Some(instance),
                None,
            )?;
            Ok(Self {
                hwnd,
                section,
                scroll: 0,
                capture: None,
                filter: Filter::default(),
                focused: None,
                message: None,
                play: player::Options::default(),
                hits: vec![],
                hover: None,
                pressed: None,
            })
        }
    }
    pub fn scale(&self) -> f32 {
        (unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96.).max(1.)
    }
    pub fn refresh(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    pub(crate) fn refresh_play(&mut self, base: &std::path::Path) {
        if self.section == Section::Play {
            self.play = player::Player::new(&base.join("Play")).options;
            self.refresh();
        }
    }
    fn navigate(&mut self, section: Section) {
        self.section = section;
        self.capture = None;
        self.filter = Filter::default();
        self.focused = None;
        self.scroll = 0;
        self.message = None;
        self.hover = None;
        self.pressed = None;
        self.hits.clear();
    }
    fn input(&mut self, owner: HWND, msg: u32, lp: LPARAM) {
        let scale = self.scale();
        let x = (lp.0 as i16 as f32 / scale) as i32;
        let y = ((lp.0 >> 16) as i16 as f32 / scale) as i32;
        let a = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| msg != WM_MOUSELEAVE && r.has(x, y))
            .map(|(_, a)| a.clone());
        if msg == WM_MOUSEMOVE {
            unsafe {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut track);
                if a.is_some() {
                    SetCursor(LoadCursorW(None, IDC_HAND).ok());
                }
            }
        }
        if self.hover != a {
            self.hover = a.clone();
            self.refresh();
        }
        match msg {
            WM_LBUTTONDOWN => self.pressed = a,
            WM_LBUTTONUP if self.pressed.take() == a => {
                if let Some(a) = a {
                    post(owner, Event::Preference(a));
                }
            }
            WM_MOUSELEAVE => self.pressed = None,
            _ => {}
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl App {
    pub fn show_settings(&mut self, section: Section) -> Result<(), String> {
        if self.private || self.isolated {
            return Err("Open Settings from the regular window.".into());
        }
        self.sync_appearance(appearance::Trigger::Refresh);
        let hwnd = if let Some(w) = &mut self.settings {
            w.navigate(section);
            w.refresh();
            w.hwnd
        } else {
            let w = Window::new(self.hwnd, section).map_err(|e| e.to_string())?;
            let hwnd = w.hwnd;
            w.refresh();
            self.settings = Some(w);
            hwnd
        };
        if let Some(w) = &mut self.settings {
            w.refresh_play(&self.base);
        }
        appearance::caption(hwnd, self.colors, 0x10191c);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        Ok(())
    }
    pub fn toggle_pin(&mut self, tool: Tool) {
        if !self.private && !self.isolated && tool.pinnable(self) {
            if self.prefs.pinned.contains(&tool) {
                self.prefs.pinned.retain(|t| *t != tool);
            } else {
                self.prefs.pinned.push(tool);
            }
            self.save_prefs();
            // Toolbar pins share a row with the native address field.
            self.layout();
        }
    }
    pub fn setting_action(&mut self, a: Action) {
        let Some(mut w) = self.settings.take() else {
            return;
        };
        w.message = None;
        let binding = w.section == Section::Shortcuts;
        if w.section == Section::AfkTimer
            && !matches!(
                a,
                Action::Timer(
                    player::TimerCommand::Preview
                        | player::TimerCommand::Preset(_)
                        | player::TimerCommand::Step(..)
                )
            )
        {
            self.timer_voice.stop_preview();
        }
        match a {
            Action::Configure(section) => {
                w.navigate(section);
                w.refresh_play(&self.base);
            }
            Action::AfkSound
            | Action::AfkTrigger
            | Action::AutoFull
            | Action::KeepScreenOn
            | Action::GameCpu
                if w.section == Section::Play =>
            {
                let base = self.base.join("Play");
                let mut game = player::Player::new(&base);
                match a.change_play_option(&mut game, &base) {
                    Ok(()) => {
                        w.play = game.options;
                        self.notify_options_changed();
                    }
                    Err(e) => w.message = Some(e),
                }
            }
            Action::Timer(player::TimerCommand::Open) if w.section == Section::Play => {
                w.refresh_play(&self.base);
                w.navigate(Section::AfkTimer);
            }
            Action::Timer(command) if w.section == Section::AfkTimer => {
                use player::TimerCommand as C;
                match command {
                    C::Preview => {
                        if let Err(e) = self.timer_voice.preview(w.play.timer.alarm, self.game.test)
                        {
                            w.message = Some(e.into());
                        }
                    }
                    C::Save if w.play.timer.seconds != 0 => {
                        let base = self.base.join("Play");
                        let mut game = player::Player::new(&base);
                        match game.change_options(&base, |o| o.timer = w.play.timer) {
                            Ok(()) => {
                                w.play = game.options;
                                w.navigate(Section::Play);
                                w.message =
                                    Some("Timer defaults saved. Start a timer in Play.".into());
                                self.notify_options_changed();
                            }
                            Err(e) => w.message = Some(e),
                        }
                    }
                    _ => w.play.timer.edit(command),
                }
            }
            Action::ExitPanel => {
                self.glass.forget(crate::paint::Art::Settings);
                return;
            }
            Action::SetSearch(search) => {
                self.prefs.search = search;
                self.save_prefs();
            }
            Action::Suggest(crate::state::suggest::Command::Toggle)
                if w.section == Section::Data =>
            {
                if let Err(e) = self.toggle_suggestions() {
                    w.message = Some(e)
                }
            }
            Action::Suggest(crate::state::suggest::Command::TogglePopular)
                if w.section == Section::Data =>
            {
                if let Err(e) = self.toggle_popular() {
                    w.message = Some(e)
                }
            }
            Action::ToggleWindual => {
                if self.windual.toggle().is_err() {
                    w.message = Some("Could not save the appearance preference.".into());
                } else {
                    self.sync_appearance(appearance::Trigger::Refresh);
                    appearance::caption(w.hwnd, self.colors, 0x10191c);
                }
            }
            Action::ToggleOled => {
                self.do_action(a);
                appearance::caption(w.hwnd, self.colors, 0x10191c);
            }
            Action::ToggleTextSize
            | Action::SetTabFont(_)
            | Action::ToggleToolNames
            | Action::ToggleSaver
            | Action::ToggleRail
            | Action::TogglePeek => self.do_action(a),
            Action::Pin(tool) => self.toggle_pin(tool),
            Action::Scroll(delta) => {
                w.capture = None;
                w.focused = None;
                w.scroll = w.scroll.saturating_add_signed(delta as isize);
            }
            Action::Bind(_)
            | Action::Captured(_)
            | Action::DefaultKey(_)
            | Action::BrowseKeys(_)
                if binding =>
            {
                self.edit_shortcuts(&mut w, a)
            }
            Action::Apply if w.section == Section::Reset => {
                self.prefs.keys.clear();
                self.save_bindings();
                w.navigate(Section::Shortcuts);
            }
            Action::DefaultBrowser => {
                w.message = Some(match default_browser::open_settings(w.hwnd) {
                    Ok(()) => "Choose Sable Canvas for HTTP and HTTPS in Windows Settings.".into(),
                    Err(e) => e,
                });
            }
            Action::Show(_)
            | Action::Unload
            | Action::Import
            | Action::Archive(_)
            | Action::Sync => {
                drop(w);
                self.glass.forget(crate::paint::Art::Settings);
                self.do_action(a);
                return;
            }
            _ => {}
        }
        w.refresh();
        self.settings = Some(w);
        self.refresh();
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETMINMAXINFO => {
            let d = GetDpiForWindow(hwnd) as f32 / 96.;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: (720. * d) as i32,
                y: (494. * d) as i32,
            };
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return LRESULT(0);
        }
        WM_ACTIVATE if wp.0 & 0xffff != 0 => {
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                post(owner, Event::Appearance(appearance::Trigger::Refresh));
            }
        }
        WM_SIZE => {
            let _ = InvalidateRect(Some(hwnd), None, false);
            return LRESULT(0);
        }
        WM_CLOSE | WM_MOUSEWHEEL => {
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                let a = if msg == WM_CLOSE {
                    Action::ExitPanel
                } else {
                    Action::Scroll(if (wp.0 >> 16) as i16 > 0 { -3 } else { 3 })
                };
                post(owner, Event::Preference(a));
            }
            return LRESULT(0);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            paint_with_app(hwnd, |app| {
                if let Some(mut w) = app.settings.take() {
                    if w.hwnd == hwnd {
                        app.preferences_ui(&mut w, dc);
                    }
                    app.settings = Some(w);
                }
            });
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_MOUSELEAVE => {
            try_with_app_mut(|app| {
                if let Some(w) = app.settings.as_mut().filter(|w| w.hwnd == hwnd) {
                    w.input(app.hwnd, msg, lp);
                }
            });
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
