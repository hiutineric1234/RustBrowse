//! The normal Chromium controller routes input before dispatch. A separate
//! Servo process and older WebView2 controllers do not. Cover just those
//! inactive surfaces with an input child, never the selected page or toolbar.
use super::*;
use windows::Win32::System::SystemServices::{SS_BLACKRECT, SS_NOTIFY};

struct Guard {
    hwnd: HWND,
    owner: HWND,
}

impl Guard {
    fn new(owner: HWND) -> Option<Self> {
        unsafe {
            let style = WS_CHILD | WS_CLIPSIBLINGS | WINDOW_STYLE(SS_BLACKRECT.0 | SS_NOTIFY.0);
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_NOPARENTNOTIFY | WS_EX_LAYERED,
                w!("STATIC"),
                w!(""),
                style,
                0,
                0,
                0,
                0,
                Some(owner),
                None,
                None,
                None,
            )
            .ok()?;
            let guard = Self { hwnd, owner };
            // Zero-alpha pixels pass input to the window underneath.
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA).ok()?;
            Some(guard)
        }
    }
    fn place(&self, rect: RECT) -> bool {
        unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOP),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
            .is_ok()
        }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            if IsChild(self.owner, self.hwnd).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Guards(Vec<Guard>);
impl Tab {
    pub(in crate::state) fn needs_canvas_guard(&self) -> bool {
        self.page
            .as_ref()
            .is_some_and(|p| p.visible && !p.host_input)
            || self.servo.as_ref().is_some_and(|s| s.attached())
    }
}
impl App {
    pub(in crate::state) fn place_canvas_guards(&mut self, rects: &[RECT]) {
        let guards = &mut self.canvas.guards.0;
        let mut used = 0;
        let width = (self.w as f32 * self.scale).round() as i32;
        for &rect in rects {
            let bounds = RECT {
                left: rect.left.max(0),
                right: rect.right.min(width),
                ..rect
            };
            if bounds.left >= bounds.right || bounds.top >= bounds.bottom {
                continue;
            }
            if used == guards.len() {
                let Some(g) = Guard::new(self.hwnd) else {
                    continue;
                };
                guards.push(g);
            }
            if guards[used].place(bounds) {
                used += 1;
            }
        }
        guards.truncate(used);
    }
}
