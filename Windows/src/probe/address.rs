//! Exercise real RichEdit notifications, local rows and the Chromium surface on
//! a separate desktop. No simulated key is sent to the active desktop or IME.
use super::*;
use crate::state::suggest::{Command as C, Kind};
use crate::transfer::{Item, Kind as Imported};

fn type_draft(edit: HWND, text: &str) {
    edit::select_all(edit);
    for unit in text.encode_utf16() {
        unsafe {
            PostMessageW(Some(edit), WM_CHAR, WPARAM(unit as usize), LPARAM(1)).unwrap();
        }
    }
}
fn press(edit: HWND, key: u16) {
    unsafe {
        PostMessageW(Some(edit), WM_KEYDOWN, WPARAM(key as usize), LPARAM(1)).unwrap();
    }
}
fn preedit(a: &App, active: bool) {
    use windows::Win32::UI::Controls::RichEdit::{EN_ENDCOMPOSITION, EN_STARTCOMPOSITION};
    let code = if active {
        EN_STARTCOMPOSITION
    } else {
        EN_ENDCOMPOSITION
    };
    unsafe {
        PostMessageW(
            Some(a.hwnd),
            WM_COMMAND,
            WPARAM((code as usize) << 16 | 301),
            LPARAM(a.edit.0 as isize),
        )
        .unwrap();
    }
}
fn empty(edit: HWND) -> bool {
    unsafe { GetWindowTextLengthW(edit) == 0 }
}
fn seed(a: &App, server: &str) {
    let mut records = vec![];
    for (page, name) in [
        ("pane-4", "香港圖書館 · 閱讀筆記"),
        ("pane-5", "Moonrise over the harbour"),
        ("pane-6", "香港渡輪時間表"),
        ("pane-1", "Weekend reading"),
        ("login?code=demo", "Exclude this item"),
    ] {
        let item = Item::web(
            Imported::History,
            &format!("{server}{page}"),
            name,
            "Example",
        );
        records.push(item);
    }
    records.push(Item::web(
        Imported::Bookmark,
        &format!("{server}pane-7"),
        "Hong Kong · 香港地圖",
        "Example",
    ));
    for i in 0..12 {
        records.push(Item::web(
            Imported::History,
            &format!("{server}catalog-{i}"),
            &format!("Trip notes {i}"),
            "Example",
        ));
    }
    let bytes = sable_core::transfer::encode_archive(records.iter().collect()).unwrap();
    fs::write(a.base.join("Imported.json"), bytes).unwrap();
}
impl Probe {
    pub(super) fn address_probe(&mut self, a: &mut App) {
        let event = |c| post(a.hwnd, Event::Action(c));
        let loaded = |tail: &str| {
            a.current().live() && !a.current().loading && a.current().url.ends_with(tail)
        };
        let focused = unsafe { GetFocus() == a.edit };
        let panel =
            a.popup.as_ref().is_some_and(|p| p.in_front(a.hwnd)) && a.address_menu_rect().is_some();
        let menu = &a.suggestions;
        let rows = menu.rows();
        let selected = menu.cursor();
        let pick = |i| Action::Suggest(C::Pick(menu.revision, i));
        let titles = || rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>();
        let key = |k| press(a.edit, k);
        let at = |s: &str| edit::submitted_text(a.edit).is_some_and(|v| v == s);
        let shot = |name: &str| unsafe {
            capture(
                a.popup.as_ref().unwrap().hwnd,
                &self.folder.join(format!("{name}.bmp")),
            )
        };
        if self.since.elapsed().as_secs() > 3 {
            let _=writeln!(self.log,"at {} focus={focused}, menu={panel}, selected={selected:?}, visits={}, rows={:?}, active={}, query={:?}",
                 self.phase,menu.count(),titles(),a.active,edit::submitted_text(a.edit));
        }
        match self.phase {
            1400 => {
                self.set_size(a, 1120, 820);
                seed(a, &self.server);
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(1401, "Load a regular page on loopback");
            }
            1401 if loaded("pane-1") && a.current().title == "Weekend reading" => {
                self.ticket = a.current().ticket;
                event(Action::New);
                event(Action::Go(format!("{}pane-2", self.server)));
                self.advance(1402, "Load a second real tab");
            }
            1402 if loaded("pane-2") && a.current().title == "Project notebook" => {
                event(Action::Go(format!("{}pane-3", self.server)));
                self.advance(1403, "Navigate again in the same view");
            }
            1403 if loaded("pane-3") && menu.count() == 3 => {
                if panel {
                    self.end(a, "FAIL passive page load opened the address list");
                    return;
                }
                event(Action::Focus);
                self.advance(1404, "Focus the address bar and wait for local imports");
            }
            1404 if panel && focused && rows.len() >= 6 => {
                let _ = writeln!(self.log, "recent rows {:?}", titles());
                if rows
                    .iter()
                    .any(|r| r.url.contains("code=") || r.kind == Kind::Bookmark)
                    || rows.iter().filter(|r| r.url.ends_with("pane-1")).count() != 1
                    || !rows[0].url.ends_with("pane-3")
                    || rows[1].title != "Project notebook"
                {
                    self.end(a, "FAIL order, duplicate, stale title or sensitive URL");
                    return;
                }
                shot("address-recent");
                type_draft(a.edit, "trip notes");
                self.advance(1430, "Filter twelve matching records");
            }
            1430 if panel && at("trip notes") && rows.len() == 12 => {
                for _ in 0..8 {
                    key(VK_DOWN.0)
                }
                self.advance(
                    1431,
                    "Scroll the keyboard selection beyond the initial viewport",
                );
            }
            1431 if panel && selected == Some(7) && a.address_range().contains(&7) => {
                shot("address-scroll");
                unsafe {
                    PostMessageW(
                        Some(a.popup.as_ref().unwrap().hwnd),
                        WM_MOUSEWHEEL,
                        WPARAM(120 << 16),
                        LPARAM(0),
                    )
                    .unwrap();
                }
                self.advance(
                    1432,
                    "Mouse wheel scrolls the list and releases keyboard selection",
                );
            }
            1432 if panel && selected.is_none() && a.address_range().start == 0 => {
                key(VK_DOWN.0);
                self.advance(1433, "Select the first visible result");
            }
            1433 if selected == Some(0) && at("trip notes") => {
                if !a.address_key(46, true) {
                    self.end(a, "FAIL Shift+Delete shortcut was not consumed");
                    return;
                }
                self.advance(1434, "Shift+Delete hides only the selected item");
            }
            1434 if panel && selected.is_none() && rows.len() == 11 && at("trip notes") => {
                type_draft(a.edit, "香港");
                self.advance(
                    1405,
                    "Filter history and bookmarks by Chinese title before pressing Enter",
                );
            }
            1405 if panel && focused && at("香港") && rows.len() == 3 => {
                if !rows.iter().all(|r| r.title.contains("香港"))
                    || selected.is_some()
                    || !loaded("pane-3")
                {
                    self.end(a, "FAIL blank selection or CJK filtering");
                    return;
                }
                key(VK_DOWN.0);
                self.advance(1406, "Down selects a row without replacing the draft");
            }
            1406 if panel && selected == Some(0) && at("香港") => {
                shot("address-hk");
                key(VK_ESCAPE.0);
                self.advance(
                    1407,
                    "Escape hides the menu and preserves both the page and draft",
                );
            }
            1407 if !panel && focused && at("香港") && loaded("pane-3") => {
                type_draft(a.edit, "pRoJ");
                self.advance(
                    1408,
                    "Match an earlier title from a navigation in the same tab",
                );
            }
            1408 if panel && rows.len() == 1 && rows[0].url.ends_with("pane-2") => {
                key(VK_DOWN.0);
                self.advance(1409, "Arm the local Project notebook row");
            }
            1409 if panel && selected == Some(0) && at("pRoJ") => {
                key(VK_RETURN.0);
                self.advance(1410, "Enter opens that page and dismisses the list");
            }
            1410 if !panel && loaded("pane-2") && menu.count() == 3 => {
                Self::point(a.edit, WM_LBUTTONDOWN, 16, 8, a.scale);
                Self::point(a.edit, WM_LBUTTONUP, 16, 8, a.scale);
                self.advance(
                    1411,
                    "Click directly on the RichEdit text with the current URL intact",
                );
            }
            1411 if panel && focused && menu.recent() && rows[0].url.ends_with("pane-2") => {
                type_draft(a.edit, "weekend");
                self.advance(1412, "Find the first tab by title");
            }
            1412 if panel && rows.len() == 1 && rows[0].kind == Kind::Tab(a.tabs[0].id) => {
                if self.click_popup(a, pick(0)) {
                    self.advance(1413, "Select the existing tab by mouse")
                }
            }
            1413 if !panel
                && a.sel == 0
                && a.current().ticket == self.ticket
                && loaded("pane-1") =>
            {
                event(Action::Focus);
                self.advance(1414, "The tab switched without a new controller");
            }
            1414 if panel && focused => {
                type_draft(a.edit, "moonrise");
                self.advance(1415, "Filter a local import and prepare to hide it");
            }
            1415 if panel && rows.len() == 1 && rows[0].url.ends_with("pane-5") => {
                key(VK_UP.0);
                self.advance(1416, "Up selects the last visible row");
            }
            1416 if panel && selected == Some(0) => {
                if self.click_popup(a, Action::Suggest(C::Hide(menu.revision, 0))) {
                    self.advance(1417, "Hide a suggestion, retaining its original import")
                }
            }
            1417 if focused && !panel && at("moonrise") => {
                let mut archive = transfer::Archive::default();
                archive.load(&a.base).unwrap();
                if !archive.items.iter().any(|r| r.url.ends_with("pane-5")) {
                    self.end(a, "FAIL hiding changed imports");
                    return;
                }
                type_draft(a.edit, "not found in any of these fixtures");
                self.advance(1418, "Unmatched text stays in the field without a popup");
            }
            1418 if focused && !panel && at("not found in any of these fixtures") => {
                type_draft(a.edit, "pane-6");
                self.advance(1419, "Reopen suggestions using part of an address");
            }
            1419 if panel && rows.len() == 1 => {
                preedit(a, true);
                self.advance(1420, "Starting composition keeps prefix matches visible");
            }
            1420 if panel
                && edit::composing()
                && menu.previewing()
                && focused
                && rows.len() == 1 =>
            {
                if [27, 38, 40, 46]
                    .into_iter()
                    .any(|k| a.address_key(k, k == 46))
                {
                    self.end(a, "FAIL address shortcuts intercepted composition");
                    return;
                }
                preedit(a, false);
                self.advance(1421, "Commit switches to normal suggestions");
            }
            1421 if panel && focused && rows.len() == 1 && at("pane-6") => {
                event(Action::New);
                self.advance(
                    1422,
                    "Open an empty tab without exposing a list on automatic focus",
                );
            }
            1422 if !panel && a.home() && focused => {
                if !empty(a.edit) {
                    self.end(a, "FAIL expected an empty editor");
                    return;
                }
                match ime::Fixture::start(a.edit, "香港") {
                    Ok(fixture) => self.ime = Some(fixture),
                    Err(e) => {
                        self.end(a, &format!("FAIL TSF fixture {e}"));
                        return;
                    }
                }
                self.advance(
                    1440,
                    "TSF list alone triggers matches with no start message and an empty address field",
                );
            }
            1440 if panel
                && focused
                && menu.previewing()
                && rows.len() == 3
                && rows.iter().all(|r| r.title.contains("香港")) =>
            {
                if !empty(a.edit)
                    || edit::submitted_text(a.edit).is_some()
                    || selected.is_some()
                    || !edit::preedit::candidate_only()
                {
                    self.end(a, "FAIL candidate was inserted or selected automatically");
                    return;
                }
                self.snap(a, "address-tsf-empty");
                self.ime.as_ref().unwrap().update("渡輪");
                self.advance(
                    1441,
                    "Change only the candidate list, without an editor change",
                );
            }
            1441 if panel
                && focused
                && menu.previewing()
                && rows.len() == 1
                && rows[0].title.contains("渡輪") =>
            {
                if !empty(a.edit) || menu.count() != 3 {
                    self.end(a, "FAIL preview committed a result");
                    return;
                }
                self.snap(a, "address-tsf-changed");
                self.ime.as_ref().unwrap().update("fb");
                self.advance(1460, "Match Facebook before the TSF candidate is committed");
            }
            1460 if panel
                && focused
                && menu.previewing()
                && rows.first().is_some_and(|r| {
                    r.kind == Kind::Popular
                        && r.url == "https://facebook.com/"
                        && r.title == "Facebook"
                }) =>
            {
                if !empty(a.edit)
                    || edit::submitted_text(a.edit).is_some()
                    || selected.is_some()
                    || menu.count() != 3
                    || !a.home()
                {
                    self.end(a, "FAIL unexpected action for the Facebook preview");
                    return;
                }
                self.snap(a, "address-tsf-facebook");
                self.ime.as_ref().unwrap().update("x");
                self.advance(1461, "Update the uncommitted preview to X without a visit");
            }
            1461 if panel
                && focused
                && menu.previewing()
                && rows.first().is_some_and(|r| {
                    r.kind == Kind::Popular && r.url == "https://x.com/" && r.title == "X"
                }) =>
            {
                if !empty(a.edit)
                    || edit::submitted_text(a.edit).is_some()
                    || selected.is_some()
                    || menu.count() != 3
                    || !a.home()
                    || rows.iter().any(|r| r.url.contains("facebook"))
                {
                    self.end(a, "FAIL stale list or unexpected action for the X preview");
                    return;
                }
                self.snap(a, "address-tsf-x");
                self.ime.take();
                self.advance(
                    1446,
                    "Closing the candidate UI releases the editor without a commit",
                );
            }
            1446 if !edit::composing() && !menu.previewing() && focused && empty(a.edit) => {
                preedit(a, true);
                self.advance(
                    1442,
                    "Fall back to recent entries if an IME exposes no text",
                );
            }
            1442 if panel
                && menu.previewing()
                && menu.recent()
                && focused
                && empty(a.edit)
                && rows.len() > 4 =>
            {
                type_draft(a.edit, "香港");
                self.advance(
                    1443,
                    "Inline text narrows history while IME still owns the editor",
                );
            }
            1443 if panel
                && focused
                && menu.previewing()
                && rows.len() == 3
                && edit::composing() =>
            {
                if edit::submitted_text(a.edit).is_some() || selected.is_some() || !a.home() {
                    self.end(a, "FAIL preview submitted text");
                    return;
                }
                self.snap(a, "address-ime-inline");
                preedit(a, false);
                self.advance(1444, "Switch preview to committed list without navigating");
            }
            1444 if panel && focused && !menu.previewing() && at("香港") && rows.len() == 3 => {
                edit::select_all(a.edit);
                key(VK_BACK.0);
                self.advance(1445, "Clear synthetic text with the editor");
            }
            1445 if focused && empty(a.edit) && !menu.previewing() => {
                match ime::Fixture::start(a.edit, "Weekend") {
                    Ok(fixture) => self.ime = Some(fixture),
                    Err(e) => {
                        self.end(a, &format!("FAIL second TSF fixture {e}"));
                        return;
                    }
                }
                self.advance(
                    1452,
                    "Offer a previously loaded tab before the IME chooses a word",
                );
            }
            1452 if focused
                && panel
                && menu.previewing()
                && rows.len() == 1
                && rows[0].kind == Kind::Tab(a.tabs[0].id) =>
            {
                if self.click_popup(a, pick(0)) {
                    self.advance(
                        1453,
                        "Click the preview result without committing the IME text",
                    );
                }
            }
            1453 if a.sel == 0
                && loaded("pane-1")
                && !panel
                && !edit::composing()
                && menu.count() == 3 =>
            {
                self.ime.take();
                if a.current().ticket != self.ticket {
                    self.end(a, "FAIL preview row reloaded the tab");
                    return;
                }
                event(Action::Select(a.tabs.last().unwrap().id));
                self.advance(
                    1454,
                    "Switch back to the empty editor with no stale composition",
                );
            }
            1454 if focused
                && a.home()
                && empty(a.edit)
                && !menu.previewing()
                && !edit::composing() =>
            {
                Self::point(a.edit, WM_LBUTTONDOWN, 18, 7, a.scale);
                Self::point(a.edit, WM_LBUTTONUP, 18, 7, a.scale);
                self.advance(1423, "Click the native search field on the blank page");
            }
            1423 if panel && focused && rows.len() >= 5 => {
                self.snap(a, "address-home");
                type_draft(a.edit, "香港");
                self.advance(1424, "Capture a filtered list under the home search box");
            }
            1424 if panel && focused && rows.len() == 3 => {
                self.snap(a, "address-home-filter");
                if self.click_popup(a, Action::Configure(settings::Section::Data)) {
                    self.advance(1425, "Open Data and sync through the Manage action");
                }
            }
            1425 if !panel && a.settings.is_some() => {
                self.snap_settings(a, "address-options");
                if self.click_setting(a, Action::Configure(settings::Section::General)) {
                    self.advance(
                        1450,
                        "Locate the Windows default browser button without invoking it",
                    );
                }
            }
            1450 if a.settings.as_ref().is_some_and(|win| {
                win.hits
                    .iter()
                    .any(|(_, action)| *action == Action::DefaultBrowser)
            }) =>
            {
                self.snap_settings(a, "default-browser");
                if self.click_setting(a, Action::Configure(settings::Section::Data)) {
                    self.advance(
                        1451,
                        "Return to Data and sync without changing system defaults",
                    );
                }
            }
            1451 if a.settings.as_ref().is_some_and(|win| {
                win.hits
                    .iter()
                    .any(|(_, action)| *action == Action::Suggest(C::Toggle))
            }) =>
            {
                self.snap_settings(a, "popular-settings");
                if self.click_setting(a, Action::Suggest(C::TogglePopular)) {
                    self.advance(
                        1456,
                        "Turn off only popular sites while keeping personal suggestions",
                    )
                }
            }
            1456 if menu.enabled() && !menu.popular() && menu.count() == 3 => {
                if self.click_setting(a, Action::Suggest(C::TogglePopular)) {
                    self.advance(1457, "Turn popular sites back on without changing visits")
                }
            }
            1457 if menu.enabled() && menu.popular() && menu.count() == 3 => {
                if self.click_setting(a, Action::Suggest(C::Toggle)) {
                    self.advance(1426, "Switch suggestions off")
                }
            }
            1426 if !menu.enabled() && !menu.popular() => {
                if self.click_setting(a, Action::Suggest(C::Toggle)) {
                    self.advance(1427, "Enable again without losing earlier records")
                }
            }
            1427 if menu.enabled() && menu.popular() && menu.count() == 3 => {
                if self.click_setting(a, Action::Show(Panel::ClearVisits)) {
                    self.advance(1428, "Review local address clearing")
                }
            }
            1428 if a.panel == Panel::ClearVisits => {
                self.snap(a, "address-clear");
                event(Action::Apply);
                self.advance(
                    1429,
                    "Confirm clearing the local list without deleting bookmarks or imports",
                );
            }
            1429 if a.panel == Panel::Page && menu.count() == 0 => {
                let disk = fs::read_to_string(a.base.join("AddressHistory.json")).unwrap();
                if disk.contains("pane-")
                    || disk.contains("facebook.com")
                    || disk.contains("x.com")
                    || disk.contains("moonrise")
                    || disk.contains("not found")
                    || disk.contains("香港")
                {
                    self.end(
                        a,
                        "FAIL history contains removed visits or unsubmitted input",
                    );
                    return;
                }
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
