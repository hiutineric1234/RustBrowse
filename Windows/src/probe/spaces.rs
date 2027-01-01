//! Native input and renderer bounds on a throwaway desktop/profile.
use super::*;
use crate::state::Organize as O;
impl Probe {
    pub(super) fn point(hwnd: HWND, message: u32, x: i32, y: i32, scale: f32) {
        Self::pointer(hwnd, message, message == WM_LBUTTONDOWN, x, y, scale);
    }
    pub(super) fn drag_to(hwnd: HWND, x: i32, y: i32, scale: f32) {
        Self::pointer(hwnd, WM_MOUSEMOVE, true, x, y, scale);
    }
    fn pointer(hwnd: HWND, message: u32, held: bool, x: i32, y: i32, scale: f32) {
        use windows::Win32::System::SystemServices::MK_LBUTTON;
        let px = (x as f32 * scale).round() as isize;
        let py = (y as f32 * scale).round() as isize;
        unsafe {
            let _ = PostMessageW(
                Some(hwnd),
                message,
                WPARAM(if held { MK_LBUTTON.0 as usize } else { 0 }),
                LPARAM((py << 16) | (px & 0xffff)),
            );
        }
    }
    pub(super) fn target_main(&mut self, a: &App, action: Action) -> Option<paint::Area> {
        let found = a
            .hits
            .iter()
            .find_map(|(r, cmd)| (*cmd == action).then_some(*r));
        if found.is_none() {
            self.end(a, &format!("FAIL toolbar action unavailable {action:?}"));
        }
        found
    }
    pub(super) fn click_main(&mut self, a: &App, action: Action) -> bool {
        if let Some(area) = self.target_main(a, action) {
            Self::click_area(a.hwnd, area, a.scale);
            true
        } else {
            false
        }
    }
    pub(super) fn type_name(&mut self, a: &App, name: &str) {
        let Some(entry) = a
            .popup
            .as_ref()
            .and_then(|p| p.entry)
            .filter(|h| unsafe { IsWindowVisible(*h).as_bool() })
        else {
            self.end(a, "FAIL name field missing");
            return;
        };
        unsafe {
            let _ = SetFocus(Some(entry));
            edit::select_all(entry);
            for ch in name.encode_utf16() {
                let _ = PostMessageW(Some(entry), WM_CHAR, WPARAM(ch as usize), LPARAM(1));
            }
            let _ = PostMessageW(
                Some(entry),
                WM_KEYDOWN,
                WPARAM(VK_RETURN.0 as usize),
                LPARAM(1),
            );
        }
    }
    pub(super) fn space_probe(&mut self, a: &App) {
        let event = |cmd| post(a.hwnd, Event::Action(cmd));
        let same = || {
            a.current()
                .page
                .as_ref()
                .is_some_and(|p| p.visible && p.check_bounds(a.bounds()))
        };
        match self.phase {
            260 if a.tabs.len() == 2 && a.sel == 1 && same() => {
                if a.rail_width() != 56 {
                    event(Action::ToggleRail);
                }
                self.advance(261, "Collapse tabs to the compact rail");
            }
            261 if a.rail_width() == 56 && same() => {
                self.normal = a.bounds();
                self.ticket = a.current().ticket;
                Self::point(a.hwnd, WM_MOUSEMOVE, 23, a.header() + 115, a.scale);
                self.advance(262, "Move over the compact rail");
            }
            262 if a.peek_rail => {
                self.snap(a, "tabs-hover");
                if !a.popup.as_ref().is_some_and(|p| {
                    p.in_front(a.hwnd)
                        && p.target(&Action::Select(a.tabs[0].id)).is_some()
                        && p.target(&Action::Close(a.current().id)).is_some()
                        && p.target(&Action::Close(a.tabs[0].id)).is_none()
                }) || self.normal != a.bounds()
                    || !same()
                {
                    self.end(
                        a,
                        "FAIL compact hover resized the renderer or did not expose tabs",
                    );
                    return;
                }
                Self::point(a.popup.as_ref().unwrap().hwnd, WM_MOUSELEAVE, 0, 0, a.scale);
                self.advance(263, "Leave the expanded rail");
            }
            263 if !a.peek_rail && same() && self.normal == a.bounds() => {
                if !self.click_main(a, Action::ToggleRail) {
                    return;
                }
                self.advance(264, "No renderer movement entering or leaving hover");
            }
            264 if a.rail_width() > 56 && same() => {
                let Some(row) = self.target_main(a, Action::Select(a.tabs[0].id)) else {
                    return;
                };
                Self::point(a.hwnd, WM_RBUTTONUP, row.mid(), row.cy(), a.scale);
                self.advance(265, "Right-click the inactive tab");
            }
            265 if a.panel == Panel::TabGroups && a.subject_index() == Some(0) => {
                self.snap(a, "groups-popup");
                if !same() || a.current().ticket != self.ticket {
                    self.end(a, "FAIL grouping changed the active view");
                    return;
                }
                self.advance(266, "Enter a Unicode group name in the floating Rich Edit");
                self.type_name(a, "閱讀");
            }
            266 if a.panel == Panel::Page && a.tabs[0].group == "閱讀" => {
                if a.tabs.len() != 2
                    || a.current().ticket != self.ticket
                    || !same()
                    || edit::submitted_text(a.edit) != Some(a.current().url.clone())
                {
                    self.end(a, "FAIL grouping replaced the active tab or address");
                    return;
                }
                if self.click_main(a, Action::Show(Panel::Groups(false))) {
                    self.advance(267, "No extra tab or address edit. Open the group switcher");
                }
            }
            267 if a.panel == Panel::Groups(false) => {
                self.snap(a, "group-switch");
                if self.click_popup(a, Action::Organize(O::SelectGroup("閱讀".into()))) {
                    self.advance(268, "Open another group in the same space");
                }
            }
            268 if a.sel == 0 && same() => {
                event(Action::SaveGroup);
                self.advance(269, "Save the active group");
            }
            269 if a.panel == Panel::Groups(true)
                && a.saved().first().is_some_and(|s| s.tabs.len() == 1) =>
            {
                self.snap(a, "groups-saved");
                if self.click_popup(a, Action::Show(Panel::Spaces)) {
                    self.advance(270, "Open Spaces from Groups");
                }
            }
            270 if a.panel == Panel::Spaces => {
                if self.click_popup(a, Action::Show(Panel::EditSpace(None))) {
                    self.advance(271, "Create another space");
                }
            }
            271 if a.panel == Panel::EditSpace(None) => {
                self.snap(a, "space-new");
                if self.click_popup(a, Action::Organize(O::Color(3))) {
                    self.advance(272, "Choose a space color");
                }
            }
            272 if a.pending_color == 3 => {
                self.advance(273, "Confirm a Unicode space name");
                self.type_name(a, "工作");
            }
            273 if a.home() && a.current_space().name == "工作" => {
                if a.groups() != ["Main"] || a.current_space().color != 3 || a.tabs.len() != 3 {
                    self.end(a, "FAIL new space inherited old tabs or wrong color");
                    return;
                }
                event(Action::Go(format!("{}another", self.server)));
                self.advance(274, "Navigate in the new space");
            }
            274 if a.current().title == "Second local page" && same() => {
                event(Action::Show(Panel::Groups(true)));
                self.advance(275, "Reopen a saved group in the new space");
            }
            275 if a.panel == Panel::Groups(true) => {
                if self.click_popup(a, Action::OpenGroup(0)) {
                    self.advance(276, "Saved group copied into the current space");
                }
            }
            276 if a.current().group == "閱讀" && a.current().space == 1 && same() => {
                event(Action::Organize(O::Tab(a.current().id)));
                self.advance(277, "Pin this tab");
            }
            277 if a.panel == Panel::TabGroups => {
                if self.click_popup(a, Action::Organize(O::Pin)) {
                    self.advance(278, "Pin without touching the other space");
                }
            }
            278 if a.current().pinned && !a.tabs[0].pinned && same() => {
                if self.click_main(a, Action::Show(Panel::Spaces)) {
                    self.advance(279, "Click the Spaces switcher in the rail");
                }
            }
            279 if a.panel == Panel::Spaces => {
                self.snap(a, "spaces");
                if self.click_popup(a, Action::Organize(O::Switch(0))) {
                    self.advance(280, "Return to Personal");
                }
            }
            280 if a.sel == 0 && same() => {
                let stored = session::Session::read(&a.base.join("Session.json")).unwrap();
                if stored.spaces != a.spaces
                    || stored.open.len() != 4
                    || stored.open.iter().filter(|t| t.last_in_space).count() != 2
                    || !stored.open[3].pinned
                    || stored.active != 0
                {
                    self.end(
                        a,
                        "FAIL local session did not preserve spaces, pins or selection",
                    );
                    return;
                }
                event(Action::Organize(O::NextSpace));
                self.advance(281, "Both last-active tabs and pin saved to disk");
            }
            281 if a.sel == 3 && a.current().pinned => {
                event(Action::Show(Panel::CloseGroup("閱讀".into())));
                self.advance(282, "Confirm closing a local group");
            }
            282 if matches!(a.panel, Panel::CloseGroup(_)) => {
                if self.click_popup(a, Action::Apply) {
                    self.advance(283, "Only close tabs in this space");
                }
            }
            283 if a.sel == 2 && a.tabs.len() == 3 && a.tabs[0].group == "閱讀" && same() => {
                event(Action::Show(Panel::EditSpace(Some(1))));
                self.advance(284, "Edit an existing space");
            }
            284 if a.panel == Panel::EditSpace(Some(1)) => {
                self.advance(285, "Rename without losing its tabs");
                self.type_name(a, "Projects");
            }
            285 if a.panel == Panel::Spaces && a.current_space().name == "Projects" => {
                if self.click_popup(a, Action::Organize(O::Move(0))) {
                    self.advance(286, "Move this tab out of a space");
                }
            }
            286 if a.home() && a.tabs[2].space == 0 && a.current().space == 1 => {
                event(Action::Show(Panel::RemoveSpace(1)));
                self.advance(287, "Remove a space without closing tabs");
            }
            287 if a.panel == Panel::RemoveSpace(1) => {
                if self.click_popup(a, Action::Apply) {
                    self.advance(288, "Move all remaining tabs to Personal");
                }
            }
            288 if a.spaces.len() == 1
                && a.tabs.len() == 4
                && a.tabs.iter().all(|t| t.space == 0) =>
            {
                event(Action::CloseCurrent);
                event(Action::Select(a.tabs[1].id));
                self.advance(289, "The old group and both original pages survived");
            }
            289 if a.current().ticket == self.ticket && same() => {
                self.advance(290, "Add a split to the current space")
            }
            _ => {}
        }
    }
}
