//! Exercise the real top-level window and the existing page across chrome changes.
use super::*;

impl Probe {
    fn change_bounds(&mut self, a: &App) -> bool {
        let r = Self::window(a);
        let width = r.right - r.left;
        let height = r.bottom - r.top;
        if unsafe {
            SetWindowPos(
                a.hwnd,
                None,
                r.left + width / 18,
                r.top + height / 18,
                width - width / 9,
                height - height / 9,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .is_err()
        {
            self.end(a, "FAIL resizing test window");
            return false;
        }
        self.normal = Self::window(a);
        if self.normal.right - self.normal.left == width
            || self.normal.bottom - self.normal.top == height
        {
            self.end(a, "FAIL test could not change both dimensions");
            return false;
        }
        true
    }

    fn kept_bounds(&mut self, a: &App) -> bool {
        let actual = Self::window(a);
        let ok = actual == self.normal
            && a.current().ticket == self.ticket
            && a.current()
                .page
                .as_ref()
                .is_some_and(|p| p.check_bounds(a.bounds()));
        if !ok {
            self.end(
                a,
                &format!(
                    "FAIL lost window or view bounds. Expected {:?}, got {:?}",
                    self.normal, actual
                ),
            );
        }
        ok
    }

    pub(super) fn window_modes(&mut self, a: &App) {
        let borderless = a.fullscreen.as_ref().is_some_and(|s| s.borderless);
        let maximized = unsafe { IsZoomed(a.hwnd) }.as_bool();
        let phase = self.phase;
        match phase {
            230 if borderless => {
                if self.change_bounds(a) {
                    Self::key(a, VK_F10.0);
                    self.advance(231, "Moved and resized, exiting with F10");
                }
            }
            231 if a.fullscreen.is_none() && self.kept_bounds(a) => {
                unsafe {
                    let _ = ShowWindow(a.hwnd, SW_MAXIMIZE);
                }
                self.advance(232, "Kept the resized rectangle, maximize before F10");
            }
            232 if maximized => {
                Self::key(a, VK_F10.0);
                self.advance(233, "F10 from maximized");
            }
            233 if borderless => {
                Self::key(a, VK_ESCAPE.0);
                self.advance(234, "Esc without moving");
            }
            234 if a.fullscreen.is_none() && maximized => {
                Self::key(a, VK_F10.0);
                self.advance(235, "Preserved maximized state, re-enter borderless");
            }
            235 if borderless => {
                if self.change_bounds(a) {
                    Self::key(a, VK_F11.0);
                    self.advance(236, "Resize from maximized, switch to F11");
                }
            }
            236 if Self::covers_screen(a) => {
                Self::key(a, VK_F10.0);
                self.advance(237, "Return to borderless");
            }
            237 if borderless && self.kept_bounds(a) => {
                Self::key(a, VK_ESCAPE.0);
                self.advance(238, "Exit the resized window with Esc");
            }
            238 if a.fullscreen.is_none() && self.kept_bounds(a) => {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
