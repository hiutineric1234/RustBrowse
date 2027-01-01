//! End-to-end split tests. Controller identity, live bounds, typed popup
//! input and the session on disk are checked independently of the chrome.
use super::*;
use split::{Command as C, Pane};
use state::rail::SplitRow;

#[derive(Default)]
pub(super) struct Run {
    pub(super) tickets: Vec<u64>,
    pub(super) geometry: Vec<paint::Area>,
}

fn main_is(a: &App, i: usize) -> bool {
    a.tabs.get(i).is_some_and(|t| {
        a.split_plan()
            .is_some_and(|p| p.main == Some(Pane::Tab(t.id)))
    })
}
fn headings(a: &App) -> usize {
    a.rail()
        .rows
        .iter()
        .filter(|r| matches!(r.split, Some(SplitRow::Heading { .. })))
        .count()
}
fn geometry(a: &App) -> Vec<paint::Area> {
    a.split_plan()
        .unwrap()
        .panes
        .into_iter()
        .map(|(_, area)| area)
        .collect()
}
fn tickets(a: &App) -> Vec<u64> {
    a.tabs.iter().map(|t| t.ticket).collect()
}

impl Probe {
    pub(super) fn set_size(&mut self, a: &App, w: i32, h: i32) {
        if unsafe {
            SetWindowPos(
                a.hwnd,
                None,
                0,
                0,
                (w as f32 * a.scale) as i32,
                (h as f32 * a.scale) as i32,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE,
            )
        }
        .is_err()
        {
            self.end(a, "FAIL isolated test resize");
        }
    }
    pub(super) fn request_views(&mut self, a: &App, name: &str, next: u32) {
        for (i, t) in a
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.page.as_ref().is_some_and(|p| p.visible))
        {
            if t.page
                .as_ref()
                .unwrap()
                .test_preview(&a.base.join(format!("{name}-{i}.png")))
                .is_err()
            {
                self.end(a, "FAIL requesting a real pane preview");
                return;
            }
        }
        self.advance(
            next,
            "Compare live surfaces with their allocated rectangles",
        );
    }
    pub(super) fn capture_views(&mut self, a: &App, name: &str) -> bool {
        let plan = a.split_plan().unwrap();
        let mut views = vec![];
        for (i, t) in a.tabs.iter().enumerate() {
            let Some(cell) = plan.content(t.id) else {
                continue;
            };
            let bounds = cell.pixels(a.scale);
            let path = a.base.join(format!("{name}-{i}.png"));
            if self.ready_preview(a, &path, bounds).is_none() {
                return false;
            }
            views.push((bounds, path));
        }
        if views.len()
            != if a.on_canvas() {
                plan.panes.len()
            } else {
                split::MAX
            }
        {
            self.end(a, "FAIL missing split surface");
            return false;
        }
        unsafe {
            capture_surfaces(a.hwnd, &self.folder.join(format!("{name}.bmp")), &views);
        }
        true
    }
    pub(super) fn main_split_probe(&mut self, a: &App) {
        let event = |cmd| post(a.hwnd, Event::Action(cmd));
        let split = |cmd| event(Action::Split(cmd));
        let ready = || Self::visible_panes(a, split::MAX);
        let disk = || session::Session::read(&a.base.join("Session.json")).unwrap();
        let saved = || {
            a.saved().iter().any(|g| {
                g.name == "Studio desk"
                    && g.tabs.len() == 6
                    && g.layout.as_ref().is_some_and(|l| l.follows_focus())
            })
        };
        match self.phase {
            1000 => {
                self.set_size(a, 1420, 928);
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(1001, "Load first offline fixture");
            }
            1001..=1005
                if a.current().live()
                    && !a.current().loading
                    && !a.current().title.is_empty()
                    && a.tabs.len() == (self.phase - 1000) as usize =>
            {
                event(Action::New);
                event(Action::Go(format!(
                    "{}pane-{}",
                    self.server,
                    a.tabs.len() + 1
                )));
                self.advance(self.phase + 1, "Open another independent page");
            }
            1006 if a.tabs.len() == 6 && a.tabs.iter().all(|t| t.live() && !t.loading) => {
                self.panes.tickets = tickets(a);
                if a.can_cycle_panes() {
                    self.end(a, "FAIL split shortcut active in a single page");
                    return;
                }
                event(a.prefs.key_action(keys::ctrl(0x31)).unwrap());
                self.advance(
                    1027,
                    "Ctrl+1 returns to the first tab before opening a popup",
                );
            }
            1027 if a.sel == 0 && a.panel == Panel::Page && a.current().live() => {
                event(Action::Organize(state::Organize::Tab(a.tabs[1].id)));
                self.advance(1073, "Open the second tab's own menu without selecting it");
            }
            1073 if a.sel == 0 && a.panel == Panel::TabGroups && a.subject_index() == Some(1) => {
                self.snap(a, "tab-split-with-current");
                if self.click_popup(a, Action::Split(C::Add(Some(a.tabs[1].id)))) {
                    self.advance(
                        1074,
                        "Pair this tab with the active page directly from the tab menu",
                    );
                }
            }
            1074 if Self::visible_panes(a, 2) && a.sel == 1 && tickets(a) == self.panes.tickets => {
                event(Action::Organize(state::Organize::Tab(a.tabs[1].id)));
                self.advance(1075, "Find Remove from split on the selected member");
            }
            1075 if a.panel == Panel::TabGroups && a.subject_index() == Some(1) => {
                self.snap(a, "tab-remove-from-split");
                if self.click_popup(a, Action::Split(C::Remove(Pane::Tab(a.tabs[1].id)))) {
                    self.advance(1076, "Keep both tabs and return to the first page");
                }
            }
            1076 if !a.splitting()
                && a.sel == 0
                && a.panel == Panel::Page
                && a.current().live()
                && tickets(a) == self.panes.tickets =>
            {
                if self.click_main(a, Action::Show(Panel::Split)) {
                    self.advance(1007, "Choose Split on the first tab");
                }
            }
            1007 if a.panel == Panel::Split && a.sel == 0 => {
                if self.click_popup(a, Action::Split(C::Main(true))) {
                    self.advance(1008, "Select Main + sides before adding any views");
                }
            }
            1008 if a.main_split() && a.panel == Panel::Split => {
                if a.splitting()
                    || a.tabs
                        .iter()
                        .filter(|t| t.page.as_ref().is_some_and(|p| p.visible))
                        .count()
                        != 1
                {
                    self.end(a, "FAIL layout preset opened tabs without a request");
                    return;
                }
                self.snap(a, "split-main-menu");
                if self.click_popup(a, Action::Split(C::Fill)) {
                    self.advance(1009, "Add the five existing tabs with a single click");
                }
            }
            1009 if ready() && main_is(a, 0) && headings(a) == 1 => {
                self.panes.geometry = geometry(a);
                let (motion, changes, paints, running) = a.indicator_probe();
                if running || (motion && changes == 0) {
                    self.end(
                        a,
                        "FAIL focus indicator did not start and settle as expected",
                    );
                    return;
                }
                let _=writeln!(self.log,"Focus cue motion={motion} changes={changes} marker-only paints={paints} idle={}",!running);
                event(a.prefs.key_action(keys::ctrl(0x39)).unwrap());
                self.advance(1070, "Ctrl+9 jumps to the last tab in sidebar order");
            }
            1070 if ready() && a.sel == 5 && main_is(a, 5) && a.can_cycle_panes() => {
                event(a.prefs.key_action(keys::key(0x75)).unwrap());
                self.advance(
                    1071,
                    "F6 wraps inside this split after moving the main pane",
                );
            }
            1071 if ready() && a.sel == 0 && main_is(a, 0) => {
                event(
                    a.prefs
                        .key_action(keys::Chord {
                            shift: true,
                            ..keys::key(0x75)
                        })
                        .unwrap(),
                );
                self.advance(1072, "Shift+F6 returns to the same controller");
            }
            1072 if ready() && a.sel == 5 && main_is(a, 5) => {
                if tickets(a) != self.panes.tickets
                    || geometry(a) != self.panes.geometry
                    || disk().active != a.sel
                {
                    self.end(
                        a,
                        "FAIL keyboard switch changed controllers, sizes or stored selection",
                    );
                    return;
                }
                a.tabs[4].page.as_ref().unwrap().focus();
                self.advance(1010, "Focus a real side WebView, without a header command");
            }
            1010 if ready() && a.sel == 4 && main_is(a, 4) => {
                if tickets(a) != self.panes.tickets
                    || geometry(a) != self.panes.geometry
                    || edit::submitted_text(a.edit) != Some(a.current().url.clone())
                {
                    self.end(
                        a,
                        "FAIL focus replaced a view, resized the layout or left a stale URL",
                    );
                    return;
                }
                if self.click_main(a, Action::Split(C::Focus(a.tabs[5].id))) {
                    self.advance(1011, "Promote the sixth page using its header");
                }
            }
            1011 if ready() && main_is(a, 5) => {
                if self.click_main(a, Action::Select(a.tabs[1].id)) {
                    self.advance(1012, "Select a split member from the vertical tab list");
                }
            }
            1012 if ready() && main_is(a, 1) && a.sel == 1 => {
                Self::drag_bar(a, 1, -80);
                self.advance(1013, "Resize the main divider");
            }
            1013 if ready() && main_is(a, 1) && geometry(a) != self.panes.geometry => {
                self.panes.geometry = geometry(a);
                self.request_views(a, "split-main", 1014);
            }
            1014 if ready() => {
                if !self.capture_views(a, "split-main") {
                    return;
                }
                // Inactive test desktops can be 1024 × 768, so use the narrowest
                // supported width to retain a portrait client after frame insets.
                self.set_size(a, 730, 1016);
                self.advance(1015, "Rotate to a tall narrow client without reloading");
            }
            1015 if a.h > a.w && ready() && main_is(a, 1) => {
                let r = a
                    .split_plan()
                    .unwrap()
                    .cell(Pane::Tab(a.current().id))
                    .unwrap();
                if r.x != a.rail_width() || r.w != a.w - r.x || r.y != a.header() {
                    self.end(a, "FAIL main pane did not move to the top in portrait");
                    return;
                }
                if a.rail().compact_position(a.sel) != "2/6" {
                    self.end(a, "FAIL the compact counter includes a split heading");
                    return;
                }
                self.request_views(a, "split-main-portrait", 1016);
            }
            1016 if ready() => {
                if !self.capture_views(a, "split-main-portrait") {
                    return;
                }
                self.set_size(a, 1420, 928);
                self.advance(1017, "Return to landscape retaining every divider");
            }
            1017 if a.w > a.h && ready() && geometry(a) == self.panes.geometry => {
                if tickets(a) != self.panes.tickets {
                    self.end(a, "FAIL a pane was reloaded");
                    return;
                }
                split(C::Add(None));
                event(Action::Show(Panel::Split));
                self.advance(1018, "Reject a seventh pane before allocating a tab");
            }
            1018 if a.panel == Panel::Split && ready() && a.tabs.len() == 6 => {
                if a.popup
                    .as_ref()
                    .unwrap()
                    .target(&Action::Split(C::Add(None)))
                    .is_some()
                {
                    self.end(a, "FAIL seventh pane offered");
                    return;
                }
                self.snap(a, "split-limit");
                if self.click_popup(a, Action::Show(Panel::SaveSplit)) {
                    self.advance(1019, "Name the entire split");
                }
            }
            1019 if a.panel == Panel::SaveSplit => {
                self.snap(a, "split-save");
                self.advance(1020, "Submit a split name with Rich Edit");
                self.type_name(a, "Studio desk");
            }
            1020 if a.panel == Panel::Groups(true) && saved() => {
                if disk().saved != a.saved() {
                    self.end(a, "FAIL saved list not on disk");
                    return;
                }
                event(Action::ExitPanel);
                event(Action::Show(Panel::EditGroup(None)));
                self.advance(1021, "Create an ordinary named group beside the split");
            }
            1021 if a.panel == Panel::EditGroup(None) => {
                self.advance(
                    1022,
                    "Create a normal group without changing split membership",
                );
                self.type_name(a, "Reading");
            }
            1022 if !a.splitting()
                && a.current().group == "Reading"
                && headings(a) == 1
                && a.tabs.len() == 7 =>
            {
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(1028, "Open a regular page in Reading");
            }
            1028 if a.current().live()
                && !a.current().loading
                && a.current().group == "Reading" =>
            {
                event(Action::SaveGroup);
                self.advance(1029, "Save a regular group separately");
            }
            1029 if a.panel == Panel::Groups(true) && a.saved().len() == 2 && saved() => {
                if !a
                    .saved()
                    .iter()
                    .any(|s| s.name == "Reading" && s.layout.is_none())
                {
                    self.end(a, "FAIL ordinary group saved as split");
                    return;
                }
                event(Action::ExitPanel);
                self.advance(1030, "Return to Reading without disturbing the named split");
            }
            1030 if a.panel == Panel::Page && !a.splitting() && headings(a) == 1 => {
                if self.click_main(a, Action::Split(C::OpenSet(a.tabs[1].id))) {
                    self.advance(1023, "Reopen the first split from its dedicated section");
                }
            }
            1023 if ready() && geometry(a) == self.panes.geometry && main_is(a, 1) => {
                self.request_views(a, "split-and-group", 1024);
            }
            1024 if ready() => {
                if !self.capture_views(a, "split-and-group") {
                    return;
                }
                event(Action::Show(Panel::Groups(true)));
                self.advance(1025, "Open the saved list from a live split");
            }
            1025 if a.panel == Panel::Groups(true) => {
                self.snap(a, "split-saved");
                if self.click_popup(a, Action::OpenGroup(1)) {
                    self.advance(1026, "Open a second independent copy of the split");
                }
            }
            1026 if a.tabs.len() == 13 && ready() && headings(a) == 2 && main_is(a, 8) => {
                let session = disk();
                if a.groups().iter().any(|g| g.starts_with("Studio desk")) {
                    self.end(a, "FAIL split was duplicated as an ordinary tab group");
                    return;
                }
                if session.layouts.len() != 1
                    || session.background_layouts.len() != 1
                    || geometry(a) != self.panes.geometry
                    || self.panes.tickets != tickets(a)[..6]
                    || !a.current().url.ends_with("/pane-2")
                {
                    self.end(a,"FAIL opening a copy replaced the original split, changed its views or lost its layout");
                    return;
                }
                fs::write(
                    a.base.join("six-layout.json"),
                    serde_json::to_vec(&session).unwrap(),
                )
                .unwrap();
                self.end(a, "PASS");
            }
            1050 if ready() && headings(a) == 2 && saved() && main_is(a, 8) => {
                if a.split_tree()
                    .and_then(|tree| tree.title())
                    .is_none_or(|title| !title.starts_with("Studio desk"))
                    || a.split_sets().filter_map(|s| s.title()).count() != 2
                {
                    self.end(a, "FAIL split names were not restored");
                    return;
                }
                let saved_session: session::Session =
                    serde_json::from_slice(&fs::read(a.base.join("six-layout.json")).unwrap())
                        .unwrap();
                let current = disk();
                if current.layouts != saved_session.layouts
                    || current.background_layouts != saved_session.background_layouts
                    || current.saved != saved_session.saved
                    || a.tabs[..7].iter().any(|t| t.live())
                {
                    self.end(
                        a,
                        "FAIL saved geometry changed or inactive tabs woke on restart",
                    );
                    return;
                }
                let Some((r, _)) = a.hits.iter().find(|(r, action)| {
                    r.x >= a.rail_width() && *action == Action::Close(a.current().id)
                }) else {
                    self.end(a, "FAIL no close button within the main caption");
                    return;
                };
                Self::click_area(a.hwnd, *r, a.scale);
                self.advance(1051, "Close the main tab with its visible caption X");
            }
            1051 if Self::visible_panes(a, 5) && a.tabs.len() == 12 && headings(a) == 2 => {
                event(Action::Reopen);
                self.advance(
                    1052,
                    "Undo restores the closed pane, leaving the other split alone",
                );
            }
            1052 if ready() && a.tabs.len() == 13 && headings(a) == 2 => {
                let Some(save) = a.prefs.key_action(keys::ctrl(0x53)) else {
                    self.end(a, "FAIL missing save shortcut");
                    return;
                };
                event(save);
                self.advance(1062, "Check the default Save shortcut opens the split form");
            }
            1062 if a.panel == Panel::SaveSplit => {
                event(Action::ExitPanel);
                self.advance(1063, "Cancel saving without changing the library");
            }
            1063 if ready() && a.panel == Panel::Page && a.saved().len() == 2 => {
                split(C::Main(false));
                self.advance(1053, "Freeze the split without moving visible pages");
            }
            1053 if ready() && !a.main_split() => {
                self.panes.geometry = geometry(a);
                split(C::Grid);
                self.advance(1054, "Switch to a manual six-pane grid");
            }
            1054 if ready() && geometry(a) != self.panes.geometry => {
                self.panes.tickets = tickets(a);
                self.panes.geometry = geometry(a);
                let next = if a.sel == 7 { 8 } else { 7 };
                event(Action::Select(a.tabs[next].id));
                self.advance(1055, "Manual mode keeps the other panes fixed");
            }
            1055 if ready()
                && tickets(a) == self.panes.tickets
                && geometry(a) == self.panes.geometry =>
            {
                Self::key(a, VK_F10.0);
                self.advance(1056, "Expand one tab using F10");
            }
            1056 if a.fullscreen.is_some() && !a.splitting() => {
                Self::key(a, VK_F10.0);
                self.advance(1057, "Restore all six panes after F10");
            }
            1057 if ready() && geometry(a) == self.panes.geometry => {
                if self.click_main(a, Action::Split(C::Remove(Pane::Tab(a.current().id)))) {
                    self.advance(1058, "Minus removes only the pane");
                }
            }
            1058 if Self::visible_panes(a, 5) && a.tabs.len() == 13 => {
                split(C::Exit);
                event(Action::Select(a.tabs[0].id));
                self.advance(
                    1059,
                    "The original split still opens after exiting the copy",
                );
            }
            1059 if ready() && headings(a) == 1 && main_is(a, 0) && saved() => {
                self.baseline = a.tabs[2].id;
                self.ticket = a.tabs[2].ticket;
                split(C::Remove(Pane::Tab(self.baseline)));
                self.advance(1060, "Keep a background page open outside its split");
            }
            1060 if Self::visible_panes(a, 5) && a.tabs.len() == 13 && headings(a) == 1 => {
                event(Action::Organize(state::Organize::Tab(self.baseline)));
                self.advance(1077, "Check a loose tab's shortcut to the five-pane set");
            }
            1077 if a.panel == Panel::TabGroups && a.organizing_tab == Some(self.baseline) => {
                if self.click_popup(a, Action::Split(C::Add(Some(self.baseline)))) {
                    self.advance(
                        1078,
                        "Add to the existing split without replacing the main view",
                    );
                }
            }
            1078 if ready()
                && main_is(a, 0)
                && a.tabs
                    .iter()
                    .any(|t| t.id == self.baseline && t.ticket == self.ticket) =>
            {
                split(C::Remove(Pane::Tab(self.baseline)));
                self.advance(1079, "Check drag and drop on the same live page");
            }
            1079 if Self::visible_panes(a, 5) && a.tabs.len() == 13 && headings(a) == 1 => {
                let anchor = a.rail().rows[0].index;
                if self.group_drag(
                    a,
                    Action::Select(self.baseline),
                    Action::Split(C::OpenSet(a.tabs[anchor].id)),
                    true,
                ) {
                    self.advance(1061, "Drag the loose page onto the split header");
                }
            }
            1061 if ready()
                && a.tabs.iter().any(|t| {
                    t.id == self.baseline && t.ticket == self.ticket && t.group == session::DEFAULT
                })
                && saved() =>
            {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
