//! Exercise the same pointer and text messages as a user on a fresh profile.
//! Keep the two live fixture pages, their tickets and split tree across moves.
use super::*;
use crate::{session::DEFAULT, state::Organize as O};

const VIDEO: &str = "Video";
const RENAMED: &str = "影片";
fn header(name: &str) -> Action {
    Action::Organize(O::ToggleGroup(name.into()))
}

impl Probe {
    fn group_target(&mut self, a: &App, action: Action) -> Option<paint::Area> {
        if a.peek_rail {
            let found = a.popup.as_ref().and_then(|p| p.target(&action));
            if found.is_none() {
                self.end(a, &format!("FAIL hover action unavailable {action:?}"));
            }
            found
        } else {
            self.target_main(a, action)
        }
    }
    fn group_drag(&mut self, a: &App, from: Action, to: Action, release: bool) -> bool {
        let Some(start) = self.group_target(a, from) else {
            return false;
        };
        let Some(end) = self.group_target(a, to) else {
            return false;
        };
        let owner = if a.peek_rail {
            a.popup.as_ref().unwrap().hwnd
        } else {
            a.hwnd
        };
        Self::point(owner, WM_LBUTTONDOWN, start.mid(), start.cy(), a.scale);
        Self::point(owner, WM_MOUSEMOVE, end.mid(), end.cy(), a.scale);
        if release {
            Self::point(owner, WM_LBUTTONUP, end.mid(), end.cy(), a.scale);
        }
        true
    }
    fn group_right(&mut self, a: &App, action: Action) -> bool {
        let Some(r) = self.target_main(a, action) else {
            return false;
        };
        Self::point(a.hwnd, WM_RBUTTONUP, r.mid(), r.cy(), a.scale);
        true
    }
    pub(super) fn group_probe(&mut self, a: &App) {
        let event = |cmd| post(a.hwnd, Event::Action(cmd));
        let live = || a.current().live() && !a.current().loading;
        let same =
            |ticket| live() && a.current().ticket == ticket && a.current().url.ends_with("/pane-2");
        let count = |name: &str| a.tabs.iter().filter(|t| t.group == name).count();
        match self.phase {
            540 => {
                if a.rail_width() == 56 {
                    event(Action::ToggleRail);
                }
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(541, "Open first real WebView");
            }
            541 if live() => {
                self.baseline = a.current().ticket;
                event(Action::New);
                event(Action::Go(format!("{}pane-2", self.server)));
                self.advance(542, "Open second real WebView");
            }
            542 if live() && a.tabs.len() == 2 => {
                self.ticket = a.current().ticket;
                if self.click_main(a, Action::Show(Panel::EditGroup(None))) {
                    self.advance(543, "Click New group");
                }
            }
            543 if a.panel == Panel::EditGroup(None) => {
                self.snap(a, "group-create");
                if self.click_popup(a, Action::Organize(O::Color(2))) {
                    self.advance(544, "Choose a group color");
                }
            }
            544 if a.pending_color == 2 => {
                self.advance(545, "Submit Video with Enter");
                self.type_name(a, VIDEO);
            }
            545 if a.tabs.len() == 3
                && a.home()
                && a.current().group == VIDEO
                && a.group_style(VIDEO).color == 2 =>
            {
                if self.click_main(a, Action::Select(a.tabs[1].id)) {
                    self.advance(546, "Click the second ungrouped page");
                }
            }
            546 if same(self.ticket) => {
                if self.group_drag(a, Action::Select(a.tabs[0].id), header(VIDEO), false) {
                    self.advance(547, "Drag a background page onto Video");
                }
            }
            547 if a.tab_drag.as_ref().is_some_and(|d| d.preview.is_some()) => {
                self.snap(a, "group-drag");
                let Some(r) = self.target_main(a, header(VIDEO)) else {
                    return;
                };
                Self::point(a.hwnd, WM_LBUTTONUP, r.mid(), r.cy(), a.scale);
                self.advance(548, "Release on the highlighted header");
            }
            548 if count(VIDEO) == 2 && same(self.ticket) && a.tabs[2].ticket == self.baseline => {
                if self.group_drag(a, Action::Select(a.tabs[a.sel].id), header(VIDEO), true) {
                    self.advance(549, "Drag active page onto same group");
                }
            }
            549 if count(VIDEO) == 3 && a.sel == 2 && same(self.ticket) => {
                self.snap(a, "group-video");
                if self.click_main(a, header(VIDEO)) {
                    self.advance(550, "Collapse active group");
                }
            }
            550 if a.rail().rows.len() == 1
                && same(self.ticket)
                && a.group_style(VIDEO).collapsed =>
            {
                if self.group_right(a, header(VIDEO)) {
                    self.advance(551, "Right-click collapsed group");
                }
            }
            551 if a.panel == Panel::EditGroup(Some(VIDEO.into())) => {
                self.snap(a, "group-edit");
                self.advance(552, "Rename to a Unicode title");
                self.type_name(a, RENAMED);
            }
            552 if count(RENAMED) == 3
                && a.group_style(RENAMED).collapsed
                && a.panel == Panel::Page =>
            {
                if self.click_main(a, header(RENAMED)) {
                    self.advance(553, "Expand renamed group");
                }
            }
            553 if a.rail().rows.len() == 4 && same(self.ticket) => {
                if self.group_right(a, Action::Select(a.tabs[1].id)) {
                    self.advance(554, "Right-click a grouped background page");
                }
            }
            554 if a.panel == Panel::TabGroups => {
                self.snap(a, "group-remove");
                if self.click_popup(a, Action::MoveGroup(DEFAULT.into())) {
                    self.advance(555, "Remove from group while no loose tab exists");
                }
            }
            555 if count(RENAMED) == 2
                && same(self.ticket)
                && a.tabs[2].ticket == self.baseline =>
            {
                if self.group_right(a, Action::Select(a.tabs[2].id)) {
                    self.advance(556, "Right-click an ungrouped page");
                }
            }
            556 if a.panel == Panel::TabGroups => {
                self.snap(a, "group-add");
                if self.click_popup(a, Action::MoveGroup(RENAMED.into())) {
                    self.advance(557, "Click the entire destination row");
                }
            }
            557 if count(RENAMED) == 3 && same(self.ticket) => {
                if self.group_drag(
                    a,
                    Action::Select(a.tabs[1].id),
                    Action::Select(a.tabs[2].id),
                    false,
                ) {
                    self.advance(558, "Begin reordering inside a group");
                }
            }
            558 if a.tab_drag.as_ref().is_some_and(|d| d.active()) => {
                Self::key(a, VK_ESCAPE.0);
                self.advance(559, "Escape cancels the drag");
            }
            559 if a.tab_drag.is_none() && same(self.ticket) && a.sel == 1 => {
                if self.group_drag(
                    a,
                    Action::Select(a.tabs[1].id),
                    Action::Select(a.tabs[2].id),
                    true,
                ) {
                    self.advance(560, "Drop below a group member");
                }
            }
            560 if a.sel == 2 && same(self.ticket) && a.tabs[1].ticket == self.baseline => {
                let Some(r) = self.target_main(a, Action::Select(a.tabs[1].id)) else {
                    return;
                };
                Self::point(a.hwnd, WM_LBUTTONDOWN, r.mid(), r.cy(), a.scale);
                Self::point(a.hwnd, WM_MOUSEMOVE, 65, a.header() + 67, a.scale);
                Self::point(a.hwnd, WM_LBUTTONUP, 65, a.header() + 67, a.scale);
                self.advance(561, "Drag out to the loose area");
            }
            561 if count(DEFAULT) == 1
                && a.tabs[2].ticket == self.baseline
                && same(self.ticket) =>
            {
                event(Action::ToggleRail);
                self.advance(562, "Enter compact mode");
            }
            562 if a.rail_width() == 56 => {
                self.normal = a.bounds();
                Self::point(a.hwnd, WM_MOUSEMOVE, 23, a.header() + 115, a.scale);
                self.advance(563, "Hover over narrow rail");
            }
            563 if a.peek_rail => {
                if self.group_drag(a, Action::Select(a.tabs[2].id), header(RENAMED), true) {
                    self.advance(564, "Drag from the hover rail");
                }
            }
            564 if a.peek_rail && count(RENAMED) == 3 && same(self.ticket) => {
                if self.normal != a.bounds() {
                    self.end(a, "FAIL hover drag resized the page");
                    return;
                }
                Self::point(a.popup.as_ref().unwrap().hwnd, WM_MOUSELEAVE, 0, 0, a.scale);
                event(Action::ToggleRail);
                event(Action::New);
                self.advance(565, "Open a new loose tab alongside the group");
            }
            565 if !a.peek_rail && a.tabs.len() == 4 && a.current().group == DEFAULT => {
                if self.group_drag(a, header(RENAMED), Action::Select(a.tabs[3].id), true) {
                    self.advance(566, "Drag the entire group after a loose tab");
                }
            }
            566 if a.sel == 0 && a.tabs[0].group == DEFAULT && a.tabs[2].ticket == self.ticket => {
                if self.click_main(a, Action::Select(a.tabs[3].id)) {
                    self.advance(567, "Select the first fixture");
                }
            }
            567 if a.current().ticket == self.baseline => {
                event(Action::Split(split::Command::Add(Some(a.tabs[2].id))));
                self.advance(568, "Show the second fixture in a split");
            }
            568 if Self::visible_panes(a, 2) && same(self.ticket) => {
                for i in [2, 3] {
                    let path = a.base.join(format!("group-pane-{i}.png"));
                    if a.tabs[i]
                        .page
                        .as_ref()
                        .unwrap()
                        .test_preview(&path)
                        .is_err()
                    {
                        self.end(a, "FAIL capture group pane");
                        return;
                    }
                }
                self.advance(574, "Capture both real web contents for the group view");
            }
            574 if Self::visible_panes(a, 2) && same(self.ticket) => {
                let mut views = vec![];
                for i in [2, 3] {
                    let path = a.base.join(format!("group-pane-{i}.png"));
                    let Ok(png) = fs::read(&path) else {
                        return;
                    };
                    if !png.starts_with(b"\x89PNG") || !png.windows(4).any(|s| s == b"IEND") {
                        return;
                    }
                    let bounds = a
                        .split_plan()
                        .unwrap()
                        .content(a.tabs[i].id)
                        .unwrap()
                        .pixels(a.scale);
                    views.push((bounds, path));
                }
                unsafe {
                    capture_surfaces(a.hwnd, &self.folder.join("group-split.bmp"), &views);
                }
                if self.group_drag(
                    a,
                    Action::Select(a.tabs[2].id),
                    Action::Select(a.tabs[3].id),
                    true,
                ) {
                    self.advance(569, "Reorder the live split participants");
                }
            }
            569 if a.sel == 3 && same(self.ticket) && Self::visible_panes(a, 2) => {
                if a.tabs[2].ticket != self.baseline {
                    self.end(a, "FAIL controller replaced while dragging");
                    return;
                }
                if self.click_main(a, Action::Organize(O::EditGroup(RENAMED.into()))) {
                    self.advance(570, "Open the group ellipsis");
                }
            }
            570 if a.panel == Panel::EditGroup(Some(RENAMED.into())) => {
                if self.click_popup(a, Action::SaveGroup) {
                    self.advance(571, "Save group without its blank tab");
                }
            }
            571 if a.panel == Panel::Groups(true) => {
                if !a
                    .saved()
                    .first()
                    .is_some_and(|s| s.tabs.len() == 2 && s.active == 1 && s.color == Some(2))
                {
                    self.end(a, "FAIL snapshot order, active tab or color");
                    return;
                }
                event(Action::ExitPanel);
                self.advance(572, "Close the saved list");
            }
            572 if a.panel == Panel::Page => {
                if self.click_main(a, header(RENAMED)) {
                    self.advance(573, "Store the split with a collapsed group");
                }
            }
            573 if a.group_style(RENAMED).collapsed
                && same(self.ticket)
                && Self::visible_panes(a, 2) =>
            {
                let disk = session::Session::read(&a.base.join("Session.json")).unwrap();
                if disk.active != 3
                    || disk.open.len() != 4
                    || !disk
                        .group_styles
                        .iter()
                        .any(|s| s.name == RENAMED && s.collapsed && s.color == 2)
                {
                    self.end(a, "FAIL persisted groups");
                    return;
                }
                self.end(a, "PASS");
            }
            590 if Self::visible_panes(a, 2) => {
                let style = a.group_style(RENAMED);
                if a.sel != 3
                    || !a.current().url.ends_with("/pane-2")
                    || !a.tabs[2].url.ends_with("/pane-1")
                    || !style.collapsed
                    || style.color != 2
                    || a.rail().rows.len() != 2
                    || count(RENAMED) != 3
                    || !a.saved().first().is_some_and(|s| s.color == Some(2))
                {
                    self.end(a, "FAIL restart did not preserve group and split");
                    return;
                }
                if self.group_right(a, header(RENAMED)) {
                    self.advance(
                        591,
                        "Restored group, order, color, selection and two live panes",
                    );
                }
            }
            591 if a.panel == Panel::EditGroup(Some(RENAMED.into())) => {
                if self.click_popup(a, Action::Organize(O::Ungroup(RENAMED.into()))) {
                    self.advance(592, "Ungroup every member");
                }
            }
            592 if count(DEFAULT) == 4
                && a.tabs.len() == 4
                && Self::visible_panes(a, 2)
                && a.group_styles.is_empty() =>
            {
                event(Action::OpenGroup(0));
                self.advance(593, "Reopen the colored snapshot");
            }
            593 if a.tabs.len() == 6
                && count(RENAMED) == 2
                && a.group_style(RENAMED).color == 2
                && live() =>
            {
                if self.click_main(a, Action::Organize(O::NewTabIn(RENAMED.into()))) {
                    self.advance(594, "Click the plus on the group heading");
                }
            }
            594 if a.home() && count(RENAMED) == 3 && a.current().group == RENAMED => {
                let old = a.tabs[0].id;
                self.ticket = a.current().id;
                event(Action::Close(old));
                event(Action::Close(old));
                event(Action::Select(old));
                self.advance(595, "Ignore a repeated click on a removed tab");
            }
            595 if a.tabs.len() == 6 && a.current().id == self.ticket => {
                for _ in 0..a.rail_slots() + 4 {
                    event(Action::New);
                }
                self.advance(596, "Overflow the sidebar");
            }
            596 if a.first > 0 && a.home() && a.current().group == DEFAULT => {
                self.baseline = a.current().id;
                let Some(r) = self.target_main(a, Action::Select(self.baseline)) else {
                    return;
                };
                Self::point(a.hwnd, WM_LBUTTONDOWN, r.mid(), r.cy(), a.scale);
                Self::point(
                    a.hwnd,
                    WM_MOUSEMOVE,
                    62,
                    a.header() + state::drag::FIRST + 4,
                    a.scale,
                );
                self.advance(597, "Hold over the top edge to scroll up automatically");
            }
            597 if a.first == 0 && a.tab_drag.as_ref().is_some_and(|d| d.active()) => {
                Self::point(a.hwnd, WM_CANCELMODE, 0, 0, a.scale);
                self.advance(598, "Cancel capture before releasing");
            }
            598 if a.tab_drag.is_none() && a.current().id == self.baseline && a.first == 0 => {
                let Some(r) = self.target_main(a, Action::Select(a.tabs[0].id)) else {
                    return;
                };
                Self::point(a.hwnd, WM_LBUTTONDOWN, r.mid(), r.cy(), a.scale);
                let edge =
                    a.header() + state::drag::FIRST + a.rail_slots() as i32 * state::drag::STEP - 9;
                Self::point(a.hwnd, WM_MOUSEMOVE, 50, edge, a.scale);
                self.advance(599, "Hold over the bottom edge to scroll down");
            }
            599 if a.first > 0 && a.tab_drag.as_ref().is_some_and(|d| d.active()) => {
                Self::point(
                    a.hwnd,
                    WM_LBUTTONUP,
                    a.rail_width() + 15,
                    a.header() + 105,
                    a.scale,
                );
                self.advance(610, "Release outside the rail");
            }
            610 if a.tab_drag.is_none()
                && a.current().id == self.baseline
                && a.tabs.last().unwrap().id == self.baseline
                && count(RENAMED) == 3 =>
            {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
