//! Borderless full screen on the window's own monitor. An owned, non-activating
//! child provides a way out even when an embedded page owns keyboard focus.
use crate::{
    paint::{bx, Canvas},
    *,
};
use std::time::{Duration, Instant};

pub struct Screen {
    previous: WINDOWPLACEMENT,
    style: isize,
    exit: HWND,
    shown: bool,
    foreground: bool,
    until: Instant,
    bounds: RECT,
    pub origin: String,
}

pub fn origin(address: &str) -> String {
    url::Url::parse(address)
        .ok()
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default()
}

impl Screen {
    pub fn enter(hwnd: HWND, address: &str) -> windows::core::Result<Self> {
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let rect = info.rcMonitor;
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
                lpfnWndProc: Some(exit_proc),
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
            let result = Self {
                previous,
                style,
                exit,
                shown: false,
                foreground: false,
                bounds: RECT::default(),
                origin,
                until: Instant::now() + Duration::from_millis(2800),
            };
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                (style & !((WS_OVERLAPPEDWINDOW | WS_MAXIMIZE).0 as isize)) | WS_POPUP.0 as isize,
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
                result.leave(hwnd);
                return Err(e);
            }
            Ok(result)
        }
    }
    pub fn leave(self, hwnd: HWND) {
        unsafe {
            let _ = DestroyWindow(self.exit);
            SetWindowLongPtrW(hwnd, GWL_STYLE, self.style);
            let _ = SetWindowPlacement(hwnd, &self.previous);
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
    pub fn update(&mut self, hwnd: HWND, visible: bool, width: i32, scale: f32) {
        unsafe {
            // Only sample a foreground full screen window. Never resize the page
            // or repaint it to animate the exit control.
            let now = Instant::now();
            let foreground = visible && GetForegroundWindow() == hwnd;
            if foreground && !self.foreground {
                self.until = now + Duration::from_millis(2800);
            }
            self.foreground = foreground;
            let area = bx((width - 460) / 2, 12, 460, 44).pixels(scale);
            if foreground {
                let mut pos = POINT::default();
                if GetCursorPos(&mut pos).is_ok()
                    && ScreenToClient(hwnd, &mut pos).as_bool()
                    && pos.x >= area.left
                    && pos.x < area.right
                    && pos.y >= 0
                    && (pos.y < (4.0 * scale) as i32 || (self.shown && pos.y < area.bottom))
                {
                    self.until = self.until.max(now + Duration::from_millis(1150));
                }
            }
            let show = visible && now < self.until;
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
            } else if !show && self.shown {
                let _ = ShowWindow(self.exit, SW_HIDE);
                self.shown = false;
            }
        }
    }
    #[cfg(debug_assertions)]
    pub fn exit_control(&self) -> HWND {
        self.exit
    }
}

unsafe extern "system" fn exit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONUP => {
            if let Ok(parent) = GetParent(hwnd) {
                post(parent, Event::Action(Action::ExitPanel));
            }
            return LRESULT(0);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            if GetClientRect(hwnd, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
                let mut title = [0u16; 512];
                let n = GetWindowTextW(hwnd, &mut title) as usize;
                let site = String::from_utf16_lossy(&title[..n]);
                let scale = GetDpiForWindow(hwnd) as f32 / 96.;
                let mut p = Canvas::new(dc, r.right, r.bottom, scale);
                p.fill(bx(0, 0, 461, 45), 0x101b1d);
                p.fill(bx(0, 43, 461, 1), 0x3a5a51);
                p.logo(24, 22, 9, 0x101b1d, 0x9fe6c7);
                p.text(bx(45, 0, 218, 44), &site, 13, false, 0xd1dfdc, false);
                p.glass(bx(270, 6, 183, 32), 9, 0x203c34);
                p.text(
                    bx(270, 6, 183, 32),
                    "Exit full screen    ·    Esc",
                    13,
                    true,
                    0xadf1d1,
                    true,
                );
            }
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
