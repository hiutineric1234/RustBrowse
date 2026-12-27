//! Exercise the real top-level window and the existing page across chrome changes.
use super::*;

impl Probe {
    pub(super) fn click_control(&mut self, a: &App, action: Action) -> bool {
        let Some(screen) = a.fullscreen.as_ref() else {
            self.end(a, "FAIL missing frameless window");
            return false;
        };
        let control = screen.exit_control();
        let Some(area) = screen.button(action) else {
            self.end(a, "FAIL missing button");
            return false;
        };
        if !unsafe { IsWindowVisible(control) }.as_bool() {
            self.end(a, "FAIL game controls not visible");
            return false;
        }
        Self::click_area(control, area, a.scale);
        true
    }
    pub(super) fn click_area(hwnd: HWND, area: paint::Area, scale: f32) {
        let x = (area.mid() as f32 * scale) as isize;
        let y = (area.cy() as f32 * scale) as isize;
        unsafe {
            for m in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
                let _ = PostMessageW(Some(hwnd), m, WPARAM(0), LPARAM((y << 16) | x));
            }
        }
    }

    pub(super) fn verify_budget(&mut self, a: &App, expected: Option<u32>) -> bool {
        let Some(job) = a.game_job.as_ref() else {
            self.end(
                a,
                "FAIL game job was not created or not inherited by Chromium",
            );
            return false;
        };
        let ids = a
            .current()
            .page
            .as_ref()
            .unwrap()
            .test_process_ids()
            .unwrap_or_default();
        let members = ids.iter().filter(|&&id| job.contains(id)).count();
        let actual = job.read_limit().ok();
        let _ = writeln!(
            self.log,
            "CPU budget {actual:?}, {members}/{} game processes in job",
            ids.len()
        );
        if members < 3 || members != ids.len() || actual != Some(expected) {
            self.end(a, "FAIL unexpected CPU budget or game process membership");
            return false;
        }
        true
    }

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
                // A secondary launch sends WM_COPYDATA from another thread.
                let hwnd = a.hwnd.0 as usize;
                let url = format!("{}another", self.server);
                std::thread::spawn(move || {
                    default_browser::send(HWND(hwnd as _), &url);
                });
                self.advance(239, "Forward a shell link while Sable is already running");
            }
            239 if a.current().title == "Second local page"
                && a.tabs.len() == 2
                && a.tabs[0].ticket == self.ticket =>
            {
                self.advance(
                    240,
                    "External link opened a new tab and retained the old page",
                );
            }
            240 => self.end(a, "PASS"),
            _ => {}
        }
    }
}
