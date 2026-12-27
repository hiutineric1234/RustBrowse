//! Borderless full screen on the window's own monitor. An owned, non-activating
//! child provides a way out even when an embedded page owns keyboard focus.
use crate::{
    paint::{bx, Canvas},
    *,
};
use std::time::{Duration, Instant};
mod strip;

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
                } else if let Err(err) = GetWindowRect(hwnd, &mut rect) {
                    result.restore(hwnd, false);
                    return Err(err);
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
        let keep_bounds = self.borderless
            && (self.style & WS_MAXIMIZE.0 as isize == 0
                || (unsafe { GetWindowRect(hwnd, &mut current) }.is_ok()
                    && current != self.initial_bounds));
        self.restore(hwnd, keep_bounds);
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
        mode: Option<player::Profile>,
    ) {
        unsafe {
            // Only sample a foreground full screen window. Never resize the page
            // or repaint it to animate the exit control.
            let now = Instant::now();
            let foreground = visible && GetForegroundWindow() == hwnd;
            let changed = self.strip.mode != mode;
            self.strip.mode = mode;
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
            let resting = mode.is_some_and(|p| p != player::Profile::Focus);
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
    #[cfg(debug_assertions)]
    pub fn exit_control(&self) -> HWND {
        self.exit
    }
    #[cfg(debug_assertions)]
    pub fn button(&self, action: Action) -> Option<paint::Area> {
        use strip::Button;
        let button = match action {
            Action::ExitPanel => Button::Exit,
            Action::Show(Panel::Profiles) => Button::Settings,
            Action::SetProfile(p) => Button::Mode(p),
            Action::Full => Button::Full,
            _ => return None,
        };
        self.strip.region(self.borderless, button)
    }
}
