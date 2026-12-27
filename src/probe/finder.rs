//! Native popup and RichEdit test with live WebViews in two Spaces.
use super::*;
use crate::state::{finder::Command as F, Organize as O};

const VIDEO: &str = "影片";
fn find() -> Action {
    Action::Show(Panel::FindTabs)
}
fn search_key(a: &App, input: &str, key: Option<u16>) {
    let entry = a.popup.as_ref().and_then(|p| p.entry).unwrap();
    unsafe {
        if !input.is_empty() {
            edit::select_all(entry);
            for c in input.encode_utf16() {
                let _ = PostMessageW(Some(entry), WM_CHAR, WPARAM(c as usize), LPARAM(1));
            }
        }
        if let Some(k) = key {
            let _ = PostMessageW(Some(entry), WM_KEYDOWN, WPARAM(k as usize), LPARAM(1));
        }
    }
}

impl Probe {
    // TrackMouseEvent may immediately post WM_MOUSELEAVE for a synthetic
    // move on an inactive desktop. Check the real control during dispatch.
    pub(crate) fn check_space_hint(&mut self, hints: &crate::hints::Hints) {
        if self.phase == 665 {
            self.saw_space_hint |= hints.registered("Previous space  ·  Research");
            let _ = writeln!(
                self.log,
                "Destination registered during hover: {}",
                self.saw_space_hint
            );
        }
    }

    pub(super) fn finder_probe(&mut self, a: &App) {
        let event = |cmd| post(a.hwnd, Event::Action(cmd));
        let loaded =
            |name: &str| a.current().title == name && a.current().live() && !a.current().loading;
        let finding = a.panel == Panel::FindTabs;
        match self.phase {
            620 => {
                if a.rail_width() == 56 {
                    event(Action::ToggleRail);
                }
                if a.hits.iter().any(|(_, action)| {
                    matches!(action, Action::Organize(O::PreviousSpace | O::NextSpace))
                }) {
                    self.end(a, "FAIL one Space must have disabled arrows");
                    return;
                }
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(621, "Start two local pages in Personal");
            }
            621 if loaded("Weekend reading") => {
                event(Action::Show(Panel::Groups(false)));
                self.advance(622, "Group the current page");
            }
            622 if a.panel == Panel::Groups(false) => {
                self.advance(623, "Use a CJK group name");
                self.type_name(a, VIDEO);
            }
            623 if a.current().group == VIDEO => {
                event(Action::Organize(O::NewTabIn(VIDEO.into())));
                event(Action::Go(format!("{}pane-2", self.server)));
                self.advance(624, "Add a live tab to the group");
            }
            624 if loaded("Project notebook") && a.tabs.len() == 2 => {
                self.ticket = a.current().ticket;
                event(Action::Organize(O::ToggleGroup(VIDEO.into())));
                event(Action::Show(Panel::EditSpace(None)));
                self.advance(625, "Collapse this group and create a separate space");
            }
            625 if a.panel == Panel::EditSpace(None) && a.group_style(VIDEO).collapsed => {
                self.advance(626, "Create Research");
                self.type_name(a, "Research");
            }
            626 if a.current_space().name == "Research" => {
                event(Action::Go(format!("{}pane-3", self.server)));
                self.advance(627, "Open another local WebView");
            }
            627 if loaded("City walks") => {
                self.baseline = a.current().ticket;
                event(Action::New);
                event(Action::Go(format!("{}pane-4", self.server)));
                self.advance(628, "Load a fourth page");
            }
            628 if loaded("Material studies") && a.tabs.len() == 4 => {
                if a.tabs
                    .iter()
                    .any(|t| t.page.as_ref().is_none_or(|p| p.icon.image.is_none()))
                {
                    if self.since.elapsed() > Duration::from_secs(5) {
                        self.end(a, "FAIL missing browser-provided favicon");
                    }
                    return;
                }
                self.snap(a, "workspace-tabs");
                if self.click_main(a, find()) {
                    self.advance(629, "Click the tab count in the toolbar");
                }
            }
            629 if finding && a.finder.ids.len() == 4 => {
                if a.popup.as_ref().and_then(|p| p.entry) != Some(unsafe { GetFocus() }) {
                    self.end(a, "FAIL search field did not receive keyboard focus");
                    return;
                }
                self.snap(a, "search-tabs");
                search_key(a, "PeRsOnAl 影片 project", None);
                self.advance(630, "Combine group, space and title without pressing Enter");
            }
            630 if finding && a.finder.ids == [a.tabs[1].id] && loaded("Material studies") => {
                self.snap(a, "search-mixed");
                search_key(a, "", Some(VK_RETURN.0));
                self.advance(
                    631,
                    "Switch to a live tab in a collapsed group without reloading",
                );
            }
            631 if !finding
                && a.current().ticket == self.ticket
                && loaded("Project notebook")
                && !a.group_style(VIDEO).collapsed =>
            {
                if a.prefs.key_action(keys::with_shift(0x46)) != Some(find()) {
                    self.end(a, "FAIL tab search keyboard binding");
                    return;
                }
                event(find());
                self.advance(632, "Retry with an empty result");
            }
            632 if finding && !a.finder.typed() => {
                search_key(a, "no-matching-local-tabs", Some(VK_RETURN.0));
                self.advance(633, "Enter without matches must keep the active page");
            }
            633 if finding && a.finder.ids.is_empty() && loaded("Project notebook") => {
                if self.click_popup(a, Action::Find(F::Clear)) {
                    self.advance(634, "Clear filter by mouse");
                }
            }
            634 if finding && a.finder.ids.len() == 4 => {
                search_key(a, "", Some(VK_DOWN.0));
                self.advance(635, "Move selection with Down");
            }
            635 if finding && a.finder.cursor == 1 => {
                search_key(a, "", Some(VK_ESCAPE.0));
                self.advance(636, "Cancel without switching");
            }
            636 if a.panel == Panel::Page && a.current().ticket == self.ticket => {
                event(Action::Show(Panel::CloseGroup(VIDEO.into())));
                self.advance(637, "Confirm close of both grouped tabs");
            }
            637 if matches!(a.panel, Panel::CloseGroup(_)) => {
                if self.click_popup(a, Action::Apply) {
                    self.advance(638, "Close both tabs in a single action");
                }
            }
            638 if a.home() && a.can_reopen() && a.tabs.len() == 3 => {
                event(find());
                self.advance(639, "Check one-click group recovery in the search footer");
            }
            639 if finding && a.finder.ids.len() == 3 => {
                self.snap(a, "search-undo");
                if self.click_popup(a, Action::Reopen) {
                    self.advance(
                        640,
                        "Recover the original order and load only the selected page",
                    );
                }
            }
            640 if loaded("Project notebook")
                && a.current().ticket != self.ticket
                && a.tabs.len() == 4
                && !a.can_reopen() =>
            {
                let members: Vec<_> = a.tabs.iter().filter(|t| t.group == VIDEO).collect();
                if members.len() != 2
                    || members[0].ticket != 0
                    || members[0].title != "Weekend reading"
                    || members[1].id != a.current().id
                {
                    self.end(a, "FAIL restored order, selection or lazy loading");
                    return;
                }
                self.ticket = a.current().id;
                event(find());
                self.advance(641, "Search for an unloaded page by title");
            }
            641 if finding => {
                search_key(a, "Weekend", None);
                self.advance(642, "Search must leave the renderer unloaded");
            }
            642 if finding && a.finder.ids.len() == 1 => {
                if !a
                    .tabs
                    .iter()
                    .any(|t| t.id == a.finder.ids[0] && t.ticket == 0)
                {
                    self.end(a, "FAIL search woke an inactive renderer");
                    return;
                }
                search_key(a, "Research walks", None);
                self.advance(643, "Pick a result by mouse across Spaces");
            }
            643 if finding
                && a.finder.ids.len() == 1
                && a.tabs
                    .iter()
                    .any(|t| t.id == a.finder.ids[0] && t.ticket == self.baseline) =>
            {
                if self.click_popup(a, Action::Find(F::Pick(a.finder.ids[0]))) {
                    self.advance(644, "Check the other WebView retained its original ticket");
                }
            }
            644 if loaded("City walks") && a.current().ticket == self.baseline => {
                event(Action::CloseCurrent);
                self.advance(645, "Close one result");
            }
            645 if a.can_reopen() && a.tabs.len() == 3 => {
                let action = a.prefs.key_action(keys::with_shift(0x54));
                if action != Some(Action::Reopen) {
                    self.end(a, "FAIL recovery keyboard binding");
                    return;
                }
                event(action.unwrap());
                self.advance(646, "Reopen via the default Ctrl+Shift+T command");
            }
            646 if loaded("City walks")
                && a.current().ticket != self.baseline
                && !a.can_reopen()
                && a.tabs.len() == 4
                && a.tabs.iter().any(|t| t.id == self.ticket) =>
            {
                self.baseline = a.current().ticket;
                if self.click_main(a, Action::Show(Panel::EditSpace(None))) {
                    self.advance(647, "Use plus in the Space switcher");
                }
            }
            647 if a.panel == Panel::EditSpace(None) => {
                self.advance(648, "Create a third Space");
                self.type_name(a, "Work");
            }
            648 if a.home() && a.current_space().name == "Work" => {
                self.snap(a, "spaces-arrows");
                if self.click_main(a, Action::Organize(O::PreviousSpace)) {
                    self.advance(649, "Left arrow returns to the last page in Research");
                }
            }
            649 if a.current().ticket == self.baseline && loaded("City walks") => {
                if self.click_main(a, Action::Organize(O::NextSpace)) {
                    self.advance(650, "Right arrow moves forward to Work");
                }
            }
            650 if a.current_space().name == "Work" => {
                if self.click_main(a, Action::Organize(O::NextSpace)) {
                    self.advance(651, "Wrap forward to Personal without reloading a page");
                }
            }
            651 if a.current().id == self.ticket && loaded("Project notebook") => {
                if self.click_main(a, Action::Organize(O::PreviousSpace)) {
                    self.advance(652, "Wrap backward from Personal to Work");
                }
            }
            652 if a.current_space().name == "Work" && a.tabs.len() == 5 => {
                event(Action::ToggleRail);
                self.advance(653, "Keep the arrows available on the compact rail");
            }
            653 if a.rail_width() == 56 => {
                self.snap(a, "spaces-compact");
                if let Some(r) = self.target_main(a, Action::Organize(O::PreviousSpace)) {
                    Self::point(a.hwnd, WM_MOUSEMOVE, r.mid(), r.cy(), a.scale);
                    self.advance(
                        665,
                        "Move the pointer to the compact arrow before clicking it",
                    );
                }
            }
            665 => {
                if a.peek_rail || !self.saw_space_hint {
                    self.end(
                        a,
                        "FAIL hover moved the arrow or did not name its destination",
                    );
                    return;
                }
                if self.click_main(a, Action::Organize(O::PreviousSpace)) {
                    self.advance(654, "Use the compact left arrow");
                }
            }
            654 if a.current().ticket == self.baseline
                && loaded("City walks")
                && a.tabs.len() == 5 =>
            {
                event(Action::ToggleRail);
                event(Action::Show(Panel::Category(commands::Menu::Tabs)));
                self.advance(655, "Check tab tools in the organized menu");
            }
            655 if a.panel == Panel::Category(commands::Menu::Tabs) => {
                self.snap(a, "tabs-menu");
                if self.click_popup(a, find()) {
                    self.advance(656, "Open Search from the category");
                }
            }
            656 if finding && a.finder.ids.len() == 5 => {
                event(Action::ExitPanel);
                event(Action::Organize(O::NextSpace));
                self.advance(662, "Open the empty workspace before resizing");
            }
            662 if a.home() && a.current_space().name == "Work" && a.panel == Panel::Page => {
                self.normal = Self::window(a);
                if unsafe {
                    SetWindowPos(
                        a.hwnd,
                        None,
                        0,
                        0,
                        (742. * a.scale) as i32,
                        (600. * a.scale) as i32,
                        SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                }
                .is_err()
                {
                    self.end(a, "FAIL resizing test browser");
                    return;
                }
                self.advance(657, "Fit the toolbar into a narrow browser");
            }
            657 if a.panel == Panel::Page && a.w < 820 => {
                self.snap(a, "workspace-narrow");
                for cmd in [
                    find(),
                    Action::Organize(O::PreviousSpace),
                    Action::Organize(O::NextSpace),
                ] {
                    if !a.hits.iter().any(|(area, action)| {
                        *action == cmd && area.x >= 0 && area.x + area.w <= a.w && area.w >= 22
                    }) {
                        self.end(a, &format!("FAIL narrow button missing {cmd:?}"));
                        return;
                    }
                }
                if self.click_main(a, Action::Show(Panel::Tools)) {
                    self.advance(658, "Click the narrow toolbar menu");
                }
            }
            658 if a.panel == Panel::Tools => {
                self.snap(a, "menu-narrow");
                if self.click_popup(a, Action::Show(Panel::Category(commands::Menu::Tabs))) {
                    self.advance(659, "Check access to tab commands on a short screen");
                }
            }
            659 if a.panel == Panel::Category(commands::Menu::Tabs) => {
                self.snap(a, "tabs-menu-narrow");
                if self.click_popup(a, Action::ExitPanel) {
                    self.advance(663, "Close the submenu with its X button");
                }
            }
            663 if a.panel == Panel::Page && a.home() => {
                if self.click_main(a, Action::Organize(O::PreviousSpace)) {
                    self.advance(664, "Switch at narrow width");
                }
            }
            664 if a.current().ticket == self.baseline => {
                let r = self.normal;
                if unsafe {
                    SetWindowPos(
                        a.hwnd,
                        None,
                        0,
                        0,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                }
                .is_err()
                {
                    self.end(a, "FAIL restoring window size");
                    return;
                }
                self.advance(660, "Restore the browser without changing the active page");
            }
            660 if a.panel == Panel::Page
                && a.current().ticket == self.baseline
                && a.tabs.len() == 5 =>
            {
                if self.click_main(a, Action::Show(Panel::Spaces)) {
                    self.advance(666, "Open the list from the space name between the arrows");
                }
            }
            666 if a.panel == Panel::Spaces => {
                self.snap(a, "spaces-switcher");
                let personal = a.spaces[0].id;
                if self.click_popup(a, Action::Organize(O::Switch(personal))) {
                    self.advance(667, "Click a name in the space list");
                }
            }
            667 if a.current().id == self.ticket
                && a.tabs.len() == 5
                && loaded("Project notebook") =>
            {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
