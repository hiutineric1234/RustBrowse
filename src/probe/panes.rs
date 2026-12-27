//! Check each live controller. A painted pane without a real WebView does not count.
use super::*;
use crate::split::{Axis, Command as C, Pane};
impl Probe {
    pub(super) fn visible_panes(a: &App, n: usize) -> bool {
        let Some(plan) = a.split_plan() else {
            return false;
        };
        plan.panes.len() == n
            && plan.panes.iter().all(|&(slot, _)| match slot {
                Pane::Tab(id) => a.tabs.iter().find(|t| t.id == id).is_some_and(|t| {
                    let area = plan.content(id).unwrap().pixels(a.scale);
                    !t.loading
                        && t.hidden.is_none()
                        && t.page.as_ref().is_some_and(|p| {
                            p.check_bounds(area) && p.check_profile(true, false, false, false)
                        })
                }),
                Pane::Play => false,
            })
    }
    pub(super) fn drag_bar(a: &App, key: u8, delta: i32) {
        let plan = a.split_plan().unwrap();
        let bar = plan.dividers.iter().find(|d| d.key == key).unwrap();
        let x = bar.area.mid();
        let y = bar.area.cy();
        let (dx, dy) = if bar.axis == Axis::Across {
            (delta, 0)
        } else {
            (0, delta)
        };
        Self::point(a.hwnd, WM_LBUTTONDOWN, x, y, a.scale);
        Self::point(a.hwnd, WM_MOUSEMOVE, x + dx, y + dy, a.scale);
        Self::point(a.hwnd, WM_LBUTTONUP, x + dx, y + dy, a.scale);
    }
    pub(super) fn pane_probe(&mut self, a: &App) {
        let event = |action| post(a.hwnd, Event::Action(action));
        let cmd = Action::Split;
        let tile = |i: usize| a.split_plan().unwrap().content(a.tabs[i].id).unwrap();
        match self.phase {
            325 if Self::visible_panes(a, 4) => {
                let snapshot = fs::read(a.base.join("pane-layout.json")).unwrap();
                let expected: split::Layouts = serde_json::from_slice(&snapshot).unwrap();
                let view = expected.get(&0).unwrap().plan(paint::bx(
                    a.rail_width(),
                    a.header(),
                    a.w - a.rail_width(),
                    a.h - a.header(),
                ));
                let mut tickets = std::collections::HashSet::new();
                if a.sel != 3
                    || a.tabs.len() != 4
                    || a.tabs.iter().enumerate().any(|(i, t)| {
                        t.error.is_some()
                            || t.ticket == 0
                            || !tickets.insert(t.ticket)
                            || t.url != format!("{}pane-{}", self.server, i + 1)
                            || view.content(i as u64) != Some(tile(i))
                    })
                {
                    self.end(a, "FAIL restored split geometry, active tab or addresses");
                    return;
                }
                self.advance(326,"Four live controllers, last selected address and exact split dimensions restored");
            }
            326 if Self::visible_panes(a, 4)
                && edit::submitted_text(a.edit) == Some(a.current().url.clone()) =>
            {
                self.ticket = a.current().ticket;
                self.baseline = a.tabs[1].ticket;
                event(Action::Show(Panel::FindTabs));
                self.advance(327, "Search for another visible pane");
            }
            327 if a.panel == Panel::FindTabs && Self::visible_panes(a, 4) => {
                self.advance(328, "Activate the second pane with Enter");
                self.type_name(a, "Project notebook");
            }
            328 if a.current().ticket == self.baseline && Self::visible_panes(a, 4) => {
                event(Action::CloseCurrent);
                self.advance(329, "Close one of the four visible tabs");
            }
            329 if Self::visible_panes(a, 3) && a.can_reopen() => {
                event(Action::Reopen);
                self.advance(324, "Restore its exact pane with a fresh controller");
            }
            324 if Self::visible_panes(a, 4)
                && a.sel == 1
                && a.tabs.len() == 4
                && a.tabs[3].ticket == self.ticket
                && a.current().ticket != self.baseline =>
            {
                let expected: split::Layouts =
                    serde_json::from_slice(&fs::read(a.base.join("pane-layout.json")).unwrap())
                        .unwrap();
                let view = expected[&0].plan(paint::bx(
                    a.rail_width(),
                    a.header(),
                    a.w - a.rail_width(),
                    a.h - a.header(),
                ));
                if (0..4).any(|i| view.content(i as u64) != Some(tile(i))) {
                    self.end(a, "FAIL reopened split geometry");
                } else {
                    self.end(a, "PASS");
                }
            }
            320 => {
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(321, "Open first fixture");
            }
            321 if a.current().live() && !a.current().loading => {
                event(Action::New);
                event(Action::Go(format!("{}pane-2", self.server)));
                self.advance(322, "Open second fixture");
            }
            322 if a.tabs.len() == 2 && a.current().live() && !a.current().loading => {
                self.ticket = a.current().ticket;
                event(Action::New);
                event(Action::Go(format!("{}pane-3", self.server)));
                self.advance(323, "Open third fixture");
            }
            323 if a.tabs.len() == 3 && a.current().live() && !a.current().loading => {
                event(Action::Select(a.tabs[1].id));
                self.advance(290, "Select the second tab");
            }
            290 if a.sel == 1 => {
                if self.click_main(a, Action::Show(Panel::Split)) {
                    self.advance(291, "Open Split beside New tab");
                }
            }
            291 if a.panel == Panel::Split => {
                self.snap(a, "split-popup");
                if self.click_popup(a, cmd(C::Add(Some(a.tabs[0].id)))) {
                    self.advance(292, "Add an existing tab to the right");
                }
            }
            292 if Self::visible_panes(a, 2) => {
                self.snap(a, "split-two");
                if a.sel != 0 || tile(1).x >= tile(0).x || a.tabs[1].ticket != self.ticket {
                    self.end(a, "FAIL split changed tab identity or order");
                    return;
                }
                event(Action::Show(Panel::Split));
                self.advance(293, "Two original controllers are both visible");
            }
            293 if a.panel == Panel::Split => {
                if self.click_popup(a, cmd(C::Direction(Axis::Down))) {
                    self.advance(294, "Choose below");
                }
            }
            294 if a.split_axis == Axis::Down => {
                if self.click_popup(a, cmd(C::Add(Some(a.tabs[2].id)))) {
                    self.advance(295, "Stack a third tab under the right pane");
                }
            }
            295 if Self::visible_panes(a, 3) => {
                if tile(0).y >= tile(2).y || tile(1).h <= tile(0).h {
                    self.end(a, "FAIL wrong three-pane geometry");
                    return;
                }
                a.tabs[1].page.as_ref().unwrap().focus();
                self.advance(
                    296,
                    "Move focus through the WebView2 controller to the left page",
                );
            }
            296 if a.sel == 1 && a.current().ticket == self.ticket => {
                if edit::submitted_text(a.edit) != Some(a.current().url.clone()) {
                    self.end(a, "FAIL split focus kept stale address");
                    return;
                }
                event(Action::Show(Panel::Split));
                event(cmd(C::Direction(Axis::Down)));
                self.advance(297, "The address follows the focused controller");
            }
            297 if a.panel == Panel::Split && a.split_axis == Axis::Down => {
                if self.click_popup(a, cmd(C::Add(None))) {
                    self.advance(298, "Add a blank fourth pane");
                }
            }
            298 if a.home() && a.splitting() && a.tabs.len() == 4 => {
                if !unsafe { IsWindowVisible(a.edit).as_bool() } {
                    self.end(a, "FAIL no split address bar");
                    return;
                }
                Self::enter_text(a, &format!("{}pane-4", self.server));
                self.advance(299, "Navigate the blank pane through Rich Edit");
            }
            299 if Self::visible_panes(a, 4) => {
                self.snap(a, "split-four");
                self.normal = tile(0).pixels(a.scale);
                self.baseline = tile(1).h as _;
                Self::drag_bar(a, 2, -58);
                self.advance(300, "Drag the left divider using mouse down, move, up");
            }
            300 if a.drag.is_none() && Self::visible_panes(a, 4) => {
                if self.normal != tile(0).pixels(a.scale)
                    || (tile(1).h - (self.baseline as i32 - 58)).abs() > 1
                {
                    self.end(
                        a,
                        "FAIL left drag also changed right pages or missed the requested size",
                    );
                    return;
                }
                Self::drag_bar(a, 1, 87);
                self.advance(
                    301,
                    "The other column stayed fixed. Drag the central divider",
                );
            }
            301 if a.drag.is_none() && Self::visible_panes(a, 4) => {
                if self.normal == tile(0).pixels(a.scale) {
                    self.end(a, "FAIL central divider did not move");
                    return;
                }
                for (i, t) in a.tabs.iter().enumerate() {
                    if t.page
                        .as_ref()
                        .unwrap()
                        .test_preview(&a.base.join(format!("view-{i}.png")))
                        .is_err()
                    {
                        self.end(a, "FAIL cannot start page preview");
                        return;
                    }
                }
                self.advance(
                    324,
                    "Capture real WebView2 surfaces after both divider drags",
                );
            }
            324 if Self::visible_panes(a, 4) => {
                let mut views = vec![];
                let mut sizes = vec![];
                for i in 0..4 {
                    let path = a.base.join(format!("view-{i}.png"));
                    let Ok(png) = fs::read(&path) else { return };
                    if png.len() < 40
                        || !png.starts_with(b"\x89PNG")
                        || !png.windows(4).any(|s| s == b"IEND")
                    {
                        return;
                    }
                    let width = i32::from_be_bytes(png[16..20].try_into().unwrap());
                    let height = i32::from_be_bytes(png[20..24].try_into().unwrap());
                    let bounds = tile(i).pixels(a.scale);
                    if (width - (bounds.right - bounds.left)).abs() > 1
                        || (height - (bounds.bottom - bounds.top)).abs() > 1
                    {
                        self.end(
                            a,
                            &format!(
                                "FAIL preview size {width}x{height} does not match {bounds:?}"
                            ),
                        );
                        return;
                    }
                    sizes.push((width, height));
                    views.push((bounds, path));
                }
                let _ = writeln!(self.log, "Four real WebView2 image sizes {sizes:?}");
                unsafe {
                    capture_surfaces(a.hwnd, &self.folder.join("split-resized.bmp"), &views);
                }

                let saved = session::Session::read(&a.base.join("Session.json")).unwrap();
                let Some(stored) = saved.layouts.get(&0) else {
                    self.end(a, "FAIL split layout missing from session");
                    return;
                };
                let view = stored.plan(paint::bx(
                    a.rail_width(),
                    a.header(),
                    a.w - a.rail_width(),
                    a.h - a.header(),
                ));
                if view.content(1) != Some(tile(1)) || view.content(0) != Some(tile(0)) {
                    self.end(a, "FAIL split layout round trip");
                    return;
                }
                if std::env::args().any(|arg| arg == "--save-panes") {
                    fs::write(
                        a.base.join("pane-layout.json"),
                        serde_json::to_vec(&saved.layouts).unwrap(),
                    )
                    .unwrap();
                    self.end(a, "PASS");
                    return;
                }
                event(cmd(C::Add(None)));
                event(Action::Show(Panel::Split));
                self.advance(302, "Persisted the resized panes and reject a fifth");
            }
            302 if a.panel == Panel::Split && a.tabs.len() == 4 && Self::visible_panes(a, 4) => {
                self.snap(a, "split-limit");
                if a.popup
                    .as_ref()
                    .unwrap()
                    .target(&cmd(C::Add(None)))
                    .is_some()
                {
                    self.end(a, "FAIL fifth pane offered");
                    return;
                }
                if self.click_popup(a, cmd(C::Grid)) {
                    self.advance(303, "Switch to the four-tile grid");
                }
            }
            303 if a.panel == Panel::Page && Self::visible_panes(a, 4) => {
                event(cmd(C::Swap));
                event(cmd(C::Rotate));
                event(cmd(C::Balance));
                self.advance(304, "Swap, rotate and balance the layout");
            }
            304 if Self::visible_panes(a, 4) => {
                event(Action::Unload);
                event(Action::Apply);
                self.advance(305, "Unload only genuinely hidden tabs");
            }
            305 if Self::visible_panes(a, 4) => {
                Self::key(a, VK_F10.0);
                self.advance(306, "F10 expands the selected pane");
            }
            306 if a.fullscreen.is_some()
                && a.tabs
                    .iter()
                    .filter(|t| t.page.as_ref().is_some_and(|p| p.visible))
                    .count()
                    == 1 =>
            {
                Self::key(a, VK_F10.0);
                self.advance(307, "F10 returns to the original split");
            }
            307 if Self::visible_panes(a, 4) => {
                let id = a.current().id;
                if self.click_main(a, cmd(C::Remove(Pane::Tab(id)))) {
                    self.advance(308, "Remove one pane without closing its tab");
                }
            }
            308 if a.tabs.len() == 4 && Self::visible_panes(a, 3) => {
                event(Action::CloseCurrent);
                self.advance(309, "Close a tab and collapse just its branch");
            }
            309 if a.tabs.len() == 3 && Self::visible_panes(a, 2) => {
                event(Action::Show(Panel::Split));
                self.advance(310, "Exit split mode");
            }
            310 if a.panel == Panel::Split => {
                if self.click_popup(a, cmd(C::Exit)) {
                    self.advance(311, "Restore one page at full browser width");
                }
            }
            311 if !a.splitting()
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.check_bounds(a.bounds()) && p.visible) =>
            {
                if a.tabs.len() != 3 || a.tabs.iter().any(|t| !t.live()) {
                    self.end(a, "FAIL split lost tabs");
                    return;
                }
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
