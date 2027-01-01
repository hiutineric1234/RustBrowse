//! Borderless full screen on the window's own monitor. An owned, non-activating
//! child provides a way out even when an embedded page owns keyboard focus.
use crate::paint::ToPixels;
use crate::{
    model,
    paint::{bx, Canvas},
    player,
    runtime::{post, try_with_app_mut, WM_MOUSELEAVE},
    Action, Event, Panel,
};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
mod strip;

#[derive(Clone, Copy)]
pub(crate) struct PlayControls {
    pub mode: player::Profile,
    pub afk: bool,
}

pub struct Screen {
    previous: WINDOWPLACEMENT,
    initial_bounds: RECT,
    style: isize,
    exit: HWND,
    strip: strip::Strip,
    shown: bool,
    foreground: bool,
    until: Instant,
    bounds: RECT,
    pub origin: String,
    pub borderless: bool,
}

/// GetWindowRect includes invisible resize borders on a framed window.
/// Sable is per-monitor DPI aware, so both rectangles are in physical pixels.
pub fn visible_bounds(hwnd: HWND) -> windows::core::Result<RECT> {
    let mut frame = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut frame as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
            || frame.right <= frame.left
            || frame.bottom <= frame.top
        {
            GetWindowRect(hwnd, &mut frame)?;
        }
    }
    Ok(frame)
}

fn fit_visible_bounds(hwnd: HWND, target: RECT) {
    unsafe {
        let mut outer = RECT::default();
        let Ok(frame) = visible_bounds(hwnd) else {
            return;
        };
        if frame == target || GetWindowRect(hwnd, &mut outer).is_err() {
            return;
        }
        let left = target.left + (outer.left - frame.left);
        let top = target.top + (outer.top - frame.top);
        let right = target.right + (outer.right - frame.right);
        let bottom = target.bottom + (outer.bottom - frame.bottom);
        let _ = SetWindowPos(
            hwnd,
            None,
            left,
            top,
            right - left,
            bottom - top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn grip(scale: f32) -> i32 {
    (4. * scale).round() as i32
}
pub unsafe fn is_frameless(hwnd: HWND) -> bool {
    let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
    style & WS_POPUP.0 != 0 && style & WS_THICKFRAME.0 != 0
}
pub unsafe fn resize_hit(hwnd: HWND, lp: LPARAM) -> Option<LRESULT> {
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r).ok()?;
    let d = grip(GetDpiForWindow(hwnd) as f32 / 96.);
    let x = lp.0 as i16 as i32;
    let y = (lp.0 >> 16) as i16 as i32;
    let hit = match (
        x < r.left + d,
        x >= r.right - d,
        y < r.top + d,
        y >= r.bottom - d,
    ) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => return None,
    };
    Some(LRESULT(hit as isize))
}

pub fn origin(address: &str) -> String {
    url::Url::parse(address)
        .ok()
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default()
}

impl Screen {
    pub fn enter(hwnd: HWND, address: &str, borderless: bool) -> windows::core::Result<Self> {
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let mut rect = info.rcMonitor;
            let mut previous = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            GetWindowPlacement(hwnd, &mut previous)?;
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = w!("Sable.ExitFullScreen");
            let wc = WNDCLASSW {
                hInstance: instance,
                lpfnWndProc: Some(strip::procedure),
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
                ..Default::default()
            };
            // The class stays registered across multiple full screen sessions.
            RegisterClassW(&wc);
            let origin = origin(address);
            let exit = CreateWindowExW(
                WS_EX_NOACTIVATE,
                class,
                &HSTRING::from(origin.as_str()),
                WS_CHILD | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                Some(hwnd),
                None,
                Some(instance),
                None,
            )?;
            let mut result = Self {
                borderless,
                initial_bounds: RECT::default(),
                previous,
                style,
                exit,
                strip: strip::Strip::default(),
                shown: false,
                foreground: false,
                bounds: RECT::default(),
                origin,
                until: Instant::now() + Duration::from_millis(2800),
            };
            if borderless {
                if IsZoomed(hwnd).as_bool() {
                    // A maximized frame extends outside the work area. Keep the
                    // whole usable screen while allowing the user to resize it.
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    rect = info.rcWork;
                } else {
                    match visible_bounds(hwnd) {
                        Ok(visible) => rect = visible,
                        Err(err) => {
                            result.restore(hwnd, false);
                            return Err(err);
                        }
                    }
                }
            }
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                (style & !((WS_OVERLAPPEDWINDOW | WS_MAXIMIZE).0 as isize))
                    | WS_POPUP.0 as isize
                    | if borderless {
                        WS_THICKFRAME.0 as isize
                    } else {
                        0
                    },
            );
            if let Err(e) = SetWindowPos(
                hwnd,
                None,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE,
            ) {
                result.restore(hwnd, false);
                return Err(e);
            }
            if borderless {
                fit_visible_bounds(hwnd, rect);
            }
            result.initial_bounds = rect;
            let _ = GetWindowRect(hwnd, &mut result.initial_bounds);
            Ok(result)
        }
    }
    pub fn hide_controls(&mut self) {
        self.until = Instant::now();
        self.strip.hot = None;
        self.strip.down = None;
        self.shown = false;
        unsafe {
            let _ = ShowWindow(self.exit, SW_HIDE);
        }
    }
    pub fn leave(self, hwnd: HWND) {
        // F10 is a normal resizable window. Applying the old WINDOWPLACEMENT
        // would undo every move and resize the user made while the frame was off.
        // Restore a previous maximize only if that rectangle was left alone.
        let mut current = RECT::default();
        let changed = self.borderless
            && unsafe { GetWindowRect(hwnd, &mut current) }.is_ok()
            && current != self.initial_bounds;
        let shown = changed && !unsafe { IsIconic(hwnd) }.as_bool();
        let target = shown.then(|| visible_bounds(hwnd).unwrap_or(current));
        self.restore(hwnd, changed);
        if let Some(target) = target {
            fit_visible_bounds(hwnd, target);
        }
    }
    fn restore(self, hwnd: HWND, keep_bounds: bool) {
        unsafe {
            let _ = DestroyWindow(self.exit);
            if keep_bounds {
                let show_state = (WS_MAXIMIZE | WS_MINIMIZE).0 as isize;
                let live = GetWindowLongPtrW(hwnd, GWL_STYLE);
                let style = (self.style & !show_state) | (live & show_state);
                SetWindowLongPtrW(hwnd, GWL_STYLE, style);
            } else {
                SetWindowLongPtrW(hwnd, GWL_STYLE, self.style);
                let _ = SetWindowPlacement(hwnd, &self.previous);
            }
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    pub fn update(
        &mut self,
        hwnd: HWND,
        visible: bool,
        width: i32,
        scale: f32,
        mode: Option<PlayControls>,
        prefs: &model::Prefs,
    ) {
        unsafe {
            // Only sample a foreground full screen window. Never resize the page
            // or repaint it to animate the exit control.
            let now = Instant::now();
            let foreground = visible && GetForegroundWindow() == hwnd;
            let changed = self.strip.configure(width, mode, prefs);
            if changed || foreground && !self.foreground {
                self.until = now + Duration::from_millis(if mode.is_some() { 4000 } else { 2800 });
            }
            self.foreground = foreground;
            let w = self.strip.width();
            let area = bx((width - w) / 2, 12, w, strip::HEIGHT).pixels(scale);
            if foreground {
                let mut pos = POINT::default();
                if GetCursorPos(&mut pos).is_ok()
                    && ScreenToClient(hwnd, &mut pos).as_bool()
                    && pos.x >= area.left
                    && pos.x < area.right
                    && pos.y >= 0
                    && (pos.y < (if self.borderless { 10. } else { 4. } * scale) as i32
                        || (self.shown && pos.y < area.bottom))
                {
                    self.until = self.until.max(now + Duration::from_millis(1150));
                }
            }
            let resting = mode.is_some_and(|p| p.mode != player::Profile::Focus);
            let show = visible && (now < self.until || self.strip.down.is_some() || resting);
            if show && (!self.shown || self.bounds != area) {
                self.shown = SetWindowPos(
                    self.exit,
                    Some(HWND_TOP),
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                )
                .is_ok();
                self.bounds = area;
                let radius = (26. * scale).round() as i32;
                let region = CreateRoundRectRgn(
                    0,
                    0,
                    area.right - area.left + 1,
                    area.bottom - area.top + 1,
                    radius,
                    radius,
                );
                if !region.is_invalid() && SetWindowRgn(self.exit, Some(region), true) == 0 {
                    let _ = DeleteObject(region.into());
                }
            } else if !show && self.shown {
                self.strip.hot = None;
                self.strip.down = None;
                let _ = ShowWindow(self.exit, SW_HIDE);
                self.shown = false;
            }
            if show && changed {
                let _ = InvalidateRect(Some(self.exit), None, false);
            }
        }
    }
    pub fn exit_control(&self) -> HWND {
        self.exit
    }
    #[cfg(debug_assertions)]
    pub fn button(&self, action: Action) -> Option<crate::paint::Area> {
        use strip::Button;
        let button = match action {
            Action::ExitPanel => Button::Exit,
            Action::Show(Panel::GameUsage) => Button::Usage,
            Action::Bitwarden => Button::Bitwarden,
            Action::Show(Panel::Profiles) => Button::Settings,
            Action::Timer(crate::player::TimerCommand::Open) => Button::Timer,
            Action::SetProfile(p) => Button::Mode(p),
            Action::Full => Button::Full,
            _ => return None,
        };
        self.strip.region(self.borderless, button)
    }
}
