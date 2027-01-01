//! Exercise the real top-level window and the existing page across chrome changes.
use super::*;

impl Probe {
    pub(super) fn click_popup(&mut self, a: &App, action: Action) -> bool {
        let Some(pop) = a.popup.as_ref().filter(|p| p.in_front(a.hwnd)) else {
            self.end(a, "FAIL floating control not visible above the page");
            return false;
        };
        let Some(area) = pop.target(&action) else {
            self.end(a, &format!("FAIL popup action unavailable: {action:?}"));
            return false;
        };
        Self::click_area(pop.hwnd, area, a.scale);
        true
    }
    pub(super) fn measure_frame(&mut self, a: &App) {
        use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
        let mut visible = RECT::default();
        let mut client = RECT::default();
        unsafe {
            let _ = DwmGetWindowAttribute(
                a.hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&mut visible as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            );
            let _ = GetClientRect(a.hwnd, &mut client);
        }
        let _ = writeln!(
            self.log,
            "{}: outer {:?}, DWM {:?}, client {:?}, web {:?}",
            self.phase,
            Self::window(a),
            visible,
            client,
            a.bounds()
        );
    }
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
        self.normal = screen::visible_bounds(a.hwnd).unwrap();
        if self.normal.right - self.normal.left == width
            || self.normal.bottom - self.normal.top == height
        {
            self.end(a, "FAIL test could not change both dimensions");
            return false;
        }
        true
    }

    fn kept_bounds(&mut self, a: &App) -> bool {
        let actual = screen::visible_bounds(a.hwnd).unwrap();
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
                    self.advance(2280, "Move and resize the F10 window");
                }
            }
            2280 if borderless => {
                self.measure_frame(a);
                Self::key(a, VK_F10.0);
                self.advance(231, "Exit with F10");
            }
            231 if a.fullscreen.is_none() && self.kept_bounds(a) => {
                self.measure_frame(a);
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
                post(a.hwnd, Event::Action(Action::Go(self.server.clone())));
                self.advance(2380, "Load a persistent URL before the external link");
            }
            2380 if a.current().title == "Sable local page" && !a.current().loading => {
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
            240 => {
                post(a.hwnd, Event::Action(Action::Show(Panel::Engines)));
                self.advance(
                    241,
                    "Choose an engine for the second of two tabs on one host",
                );
            }
            241 if a.panel == Panel::Engines => {
                self.snap(a, "tab-engine");
                if !a.current().page.as_ref().is_some_and(|p| p.visible) {
                    self.end(a, "FAIL engine panel hid the open page");
                    return;
                }
                if !self.click_popup(a, Action::TabEngine(Some(Engine::Servo))) {
                    return;
                }
                self.advance(242, "Clicked Servo in the current tab section");
            }
            242 if matches!(a.panel, Panel::ConfirmTab(..)) => {
                self.snap(a, "tab-confirm");
                if self.click_popup(a, Action::Apply) {
                    self.advance(243, "Confirm reload of this tab only");
                }
            }
            243 if a.in_servo() && a.current().title == "Second local page" => {
                let stored = session::Session::read(&a.base.join("Session.json")).unwrap();
                if stored.open.len() != 2
                    || stored.open[0].engine_choice.is_some()
                    || stored.open[1].engine_choice != Some(Engine::Servo)
                    || a.tabs[0].ticket != self.ticket
                    || a.tabs[0].page.is_none()
                    || a.prefs.mode != Mode::Auto
                    || !a.prefs.rules.is_empty()
                {
                    self.end(
                        a,
                        "FAIL Servo changed the first tab, site rules or browser default",
                    );
                    return;
                }
                post(a.hwnd, Event::Action(Action::Select(a.tabs[0].id)));
                self.advance(
                    244,
                    "Same host in Chromium and Servo, only second tab saved a choice",
                );
            }
            244 if a.current().ticket == self.ticket && a.tabs[1].live() => {
                post(a.hwnd, Event::Action(Action::Select(a.tabs[1].id)));
                post(a.hwnd, Event::Action(Action::Show(Panel::Engines)));
                self.advance(246, "Open the engine popup over the Servo view");
            }
            246 if a.panel == Panel::Engines => {
                if self.click_popup(a, Action::TabEngine(None)) {
                    self.advance(247, "Choose default from the Servo tab");
                }
            }
            247 if matches!(a.panel, Panel::ConfirmTab(..)) => {
                if !self.click_popup(a, Action::Apply) {
                    return;
                }
                self.advance(
                    245,
                    "Reset the tab override without disturbing its neighbor",
                );
            }
            245 if a.current().page.is_some()
                && !a.current().loading
                && a.current().engine_choice.is_none()
                && a.tabs[0].ticket == self.ticket =>
            {
                post(
                    a.hwnd,
                    Event::Action(Action::TabEngine(Some(Engine::Servo))),
                );
                self.advance(248, "Offer another tab for a temporary Servo session");
            }
            248 if matches!(a.panel, Panel::ConfirmTab(..)) => {
                if self.click_popup(a, Action::TryEngine) {
                    self.advance(
                        249,
                        "Keep the signed-in page and try the address separately",
                    );
                }
            }
            249 if a.in_servo() && a.current().title == "Second local page" => {
                if a.tabs.len() != 3
                    || a.tabs[0].ticket != self.ticket
                    || a.tabs[1].page.is_none()
                    || a.tabs[1].engine_choice.is_some()
                {
                    self.end(a, "FAIL preview did not retain the source page");
                    return;
                }
                self.baseline = a.tabs[1].ticket;
                post(
                    a.hwnd,
                    Event::Action(Action::Split(split::Command::Add(Some(a.tabs[1].id)))),
                );
                self.advance(2490, "Split the same address in Servo and Chromium");
            }
            2490 | 2491 if a.splitting() && a.sel == 1 && a.tabs[1].ticket == self.baseline => {
                let plan = a.split_plan().unwrap();
                let servo = plan.content(a.tabs[2].id).unwrap().pixels(a.scale);
                let chromium = plan.content(a.tabs[1].id).unwrap().pixels(a.scale);
                let hwnd = a.tabs[2].servo.as_ref().unwrap().view;
                let mut measured = RECT::default();
                let mut origin = POINT::default();
                let visible = unsafe {
                    IsWindowVisible(hwnd).as_bool()
                        && GetWindowRect(hwnd, &mut measured).is_ok()
                        && ClientToScreen(a.hwnd, &mut origin).as_bool()
                };
                if !visible
                    || measured.left - origin.x != servo.left
                    || measured.top - origin.y != servo.top
                    || measured.right - origin.x != servo.right
                    || measured.bottom - origin.y != servo.bottom
                    || !a.tabs[1]
                        .page
                        .as_ref()
                        .is_some_and(|page| page.visible && page.check_bounds(chromium))
                {
                    return;
                }
                if self.phase == 2490 {
                    self.normal = servo;
                    Self::drag_bar(a, 1, -64);
                    self.advance(2491, "Resize the mixed-engine split");
                } else if self.normal != servo {
                    post(
                        a.hwnd,
                        Event::Action(Action::Split(split::Command::Focus(a.tabs[2].id))),
                    );
                    self.advance(2492, "Select Servo by its pane header");
                }
            }
            2492 if a.in_servo()
                && a.sel == 2
                && a.tabs[1].ticket == self.baseline
                && a.current().url == a.tabs[1].url
                && edit::submitted_text(a.edit) == Some(a.current().url.clone()) =>
            {
                post(
                    a.hwnd,
                    Event::Action(Action::Split(split::Command::Main(true))),
                );
                self.advance(2494, "Enable Main + sides in a mixed-engine split");
            }
            2494 if a
                .split_plan()
                .is_some_and(|p| p.main == Some(split::Pane::Tab(a.tabs[2].id))) =>
            {
                self.ticket = a.tabs[2].ticket;
                a.tabs[1].page.as_ref().unwrap().focus();
                self.advance(
                    2495,
                    "Bring Chromium to the main slot by focusing its controller",
                );
            }
            2495 if a.sel == 1
                && a.split_plan()
                    .is_some_and(|p| p.main == Some(split::Pane::Tab(a.tabs[1].id))) =>
            {
                // Deliver the native parent's child-click notification at the
                // center of the measured Servo surface on the private desktop.
                let r = a
                    .split_plan()
                    .unwrap()
                    .content(a.tabs[2].id)
                    .unwrap()
                    .pixels(a.scale);
                let x = (r.left + r.right) / 2;
                let y = (r.top + r.bottom) / 2;
                let pos = LPARAM(((y << 16) | x) as isize);
                if a.servo_pane_at(pos) != Some(self.ticket) {
                    self.end(a, "FAIL incorrect mixed-engine hit test");
                    return;
                }
                // WM_PARENTNOTIFY is synchronous only. Deliver from another
                // thread like the real child, after the app yields to Win32.
                let owner = a.hwnd.0 as usize;
                std::thread::spawn(move || unsafe {
                    let _ = SendMessageTimeoutW(
                        HWND(owner as _),
                        WM_PARENTNOTIFY,
                        WPARAM(WM_LBUTTONDOWN as usize),
                        pos,
                        SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                        3000,
                        None,
                    );
                });
                self.advance(
                    2496,
                    "Route a parent mouse notification to the visible Servo page",
                );
            }
            2496 if a.sel == 2
                && a.in_servo()
                && a.tabs[1].ticket == self.baseline
                && a.tabs[2].ticket == self.ticket
                && a.split_plan()
                    .is_some_and(|p| p.main == Some(split::Pane::Tab(a.tabs[2].id))) =>
            {
                post(a.hwnd, Event::Action(Action::Split(split::Command::Exit)));
                self.advance(2493, "Exit split with both engines still alive");
            }
            2493 if !a.splitting() && a.in_servo() && a.tabs[1].ticket == self.baseline => {
                post(a.hwnd, Event::Action(Action::CloseCurrent));
                self.advance(260, "Test compact tab hover and spaces")
            }
            _ => {}
        }
    }
}
