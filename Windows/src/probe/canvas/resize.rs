//! Debug probes only. Use the private desktop's actual child window under
//! each fixture point, never the current mouse position or global input.
use super::*;
use sable_core::canvas::Strip;

impl Probe {
    // On the inactive desktop Windows may deliver WM_MOUSELEAVE as soon as
    // tracking starts. Check the native tooltip and highlight during the move.
    pub(crate) fn check_grip_hint(&mut self, hints: &crate::hints::Hints, hot: bool) {
        if self.phase == 1364 {
            let registered = hints.registered("Double-click to reset");
            self.saw_grip_hint |= registered && hot;
            let _ = writeln!(self.log, "divider highlight={hot} native_hint={registered}");
        }
    }

    pub(in crate::probe) fn surface_press(&mut self, a: &App, x: i32, y: i32) -> bool {
        let mut p = POINT {
            x: (x as f32 * a.scale).round() as i32,
            y: (y as f32 * a.scale).round() as i32,
        };
        let mut target = a.hwnd;
        unsafe {
            for _ in 0..10 {
                let child = ChildWindowFromPointEx(
                    target,
                    p,
                    CWP_SKIPDISABLED | CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT,
                );
                if child.0.is_null() || child == target {
                    break;
                }
                MapWindowPoints(Some(target), Some(child), std::slice::from_mut(&mut p));
                target = child;
            }
            if target == a.hwnd || !IsChild(a.hwnd, target).as_bool() || target == a.edit {
                self.end(a, "FAIL no native child at live page hit");
                return false;
            }
            let same =
                GetWindowThreadProcessId(target, None) == GetWindowThreadProcessId(a.hwnd, None);
            let _ = writeln!(
                self.log,
                "native content point {x},{y} routed on host thread={same}"
            );
            let point = LPARAM((p.y as isize) << 16 | (p.x as isize & 0xffff));
            for (msg, wp) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
                if PostMessageW(Some(target), msg, WPARAM(wp), point).is_err() {
                    self.end(a, "FAIL failed to post local pointer");
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn canvas_resize_probe(&mut self, a: &mut App) {
        let s = a.canvas.strip;
        let seam = s.first + s.left() + s.gap / 2;
        let y = a.h / 2;
        let point = |msg, x| Self::point(a.hwnd, msg, x, y, a.scale);
        let after = |ms| self.since.elapsed().as_millis() >= ms;
        let steady = !a.canvas.moving() && Self::visible_panes(a, 4);
        let address = || edit::submitted_text(a.edit).as_ref() == Some(&a.current().url);
        let unequal = s.left() - s.card == 106;
        if a.tabs
            .iter()
            .map(|t| t.ticket)
            .ne(self.panes.tickets.iter().copied())
        {
            self.end(a, "FAIL controller replaced by resize or click");
            return;
        }
        match self.phase {
            1351 if steady => {
                point(WM_MOUSEMOVE, seam);
                self.advance(1364, "Check the resize and reset hint on the centre grip");
            }
            1364 if steady && after(180) => {
                if !self.saw_grip_hint {
                    self.end(a, "FAIL divider cursor target or reset hint");
                    return;
                }
                point(WM_LBUTTONDOWN, seam);
                Self::drag_to(a.hwnd, seam + 106, y, a.scale);
                self.advance(1352, "Drag between two live page bodies without releasing");
            }
            1352 if a.canvas.resizing() && unequal && Self::visible_panes(a, 4) && after(340) => {
                self.request_views(a, "canvas-resizing", 1353);
            }
            1353 if after(300) => {
                if self.capture_views(a, "canvas-resizing") {
                    point(WM_LBUTTONUP, seam);
                    self.advance(1354, "Commit an unequal split and check controller bounds");
                }
            }
            1354 if steady && unequal && after(300) => {
                if a.sel != 4 || unsafe { GetCapture() == a.hwnd } {
                    self.end(a, "FAIL resize changed selection or left capture");
                    return;
                }
                self.request_views(a, "canvas-resized", 1355);
            }
            1355 if after(320) => {
                if self.capture_views(a, "canvas-resized") && self.surface_press(a, seam + 70, y) {
                    self.advance(
                        1356,
                        "Click into the full right page through its native input window",
                    );
                }
            }
            1356 if steady && after(520) => {
                let received = a.tabs[5].title.starts_with("Pressed ");
                let focused = a.tabs[5].page.as_ref().is_some_and(|p| p.owns_focus());
                let _ = writeln!(self.log,"right body active={} correct_address={} page_received_press={received} keyboard_focus={focused}",a.sel+1,address());
                if a.sel != 5
                    || !address()
                    || a.canvas.anchor != 4
                    || !unequal
                    || received
                    || !focused
                {
                    self.end(
                        a,
                        "FAIL inactive page received the first click or did not gain focus in place",
                    );
                    return;
                }
                if self.surface_press(a, seam + 70, y) {
                    self.advance(1365, "Click the same spot again on the now active page");
                }
            }
            1365 if steady && after(380) && a.tabs[5].title.starts_with("Pressed ") => {
                let _ = writeln!(self.log, "active page received second click=true");
                if self.surface_press(a, a.w - 23, y) {
                    self.advance(
                        1357,
                        "Click a cropped right preview without clicking through its page",
                    );
                }
            }
            1357 if steady && after(530) => {
                if a.sel != 6
                    || !address()
                    || a.canvas.anchor != 5
                    || !unequal
                    || a.tabs[6].title.starts_with("Pressed ")
                {
                    self.end(
                        a,
                        &format!(
                            "FAIL preview active={} anchor={} received={}",
                            a.sel + 1,
                            a.canvas.anchor,
                            a.tabs[6].title.starts_with("Pressed ")
                        ),
                    );
                    return;
                }
                if self.surface_press(a, 25, y) {
                    self.advance(1358, "Click the opposite cropped live preview");
                }
            }
            1358 if steady && after(450) => {
                if a.sel != 4
                    || !address()
                    || a.canvas.anchor != 4
                    || !unequal
                    || a.tabs[4].title.starts_with("Pressed ")
                {
                    self.end(a, "FAIL returning to left preview");
                    return;
                }
                point(WM_LBUTTONDOWN, seam);
                Self::drag_to(a.hwnd, seam - 134, y, a.scale);
                Self::key(a, VK_ESCAPE.0);
                self.advance(1359, "Cancel a second resize with Escape");
            }
            1359 if steady && after(220) => {
                if !unequal || unsafe { GetCapture() == a.hwnd } {
                    self.end(a, "FAIL Escape resize rollback");
                    return;
                }
                point(WM_LBUTTONDOWN, seam);
                Self::drag_to(a.hwnd, seam + 92, y, a.scale);
                point(WM_CANCELMODE, 0);
                self.advance(1360, "Cancel on lost pointer capture");
            }
            1360 if steady && after(210) => {
                if !unequal || unsafe { GetCapture() == a.hwnd } {
                    self.end(a, "FAIL capture cancel rollback");
                    return;
                }
                for _ in 0..2 {
                    point(WM_LBUTTONDOWN, seam);
                    point(WM_LBUTTONUP, seam);
                }
                self.advance(1361, "Double-click the divider to restore parity");
            }
            1361 if steady && after(220) => {
                if s != Strip::new(a.w, 8, true) {
                    self.end(a, "FAIL centre reset");
                    return;
                }
                let x = s.first - s.gap / 2;
                point(WM_LBUTTONDOWN, x);
                Self::drag_to(a.hwnd, x + 30, y, a.scale);
                point(WM_LBUTTONUP, x + 30);
                self.advance(1362, "Drag left preview edge, preserving centre split");
            }
            1362 if steady && after(260) => {
                if s.first - Strip::new(a.w, 8, true).first != 30 || s.left() != s.card {
                    self.end(a, "FAIL preview sizing");
                    return;
                }
                let x = s.first - s.gap / 2;
                for _ in 0..2 {
                    point(WM_LBUTTONDOWN, x);
                    point(WM_LBUTTONUP, x);
                }
                self.advance(
                    1363,
                    "Reset preview, check original geometry before keyboard wrap",
                );
            }
            1363 if steady && after(230) => {
                if s != Strip::new(a.w, 8, true) || a.sel != 4 {
                    self.end(a, "FAIL preview reset");
                    return;
                }
                Self::key(a, VK_F6.0);
                self.advance(FIRST + 14, "Focus the right page without panning");
            }
            _ => {}
        }
    }
}
