//! Restored pages, inactive tabs and transfer search after restart.
use super::*;

impl Probe {
    pub(super) fn reopen_probe(&mut self, a: &mut App, waited: u128) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        match self.phase {
            30 if a.current().url.ends_with("/another#restored")
                && a.current().title == "Second local page"
                && a.current().live()
                && !a.current().loading =>
            {
                if a.tabs.len() != 2
                    || a.sel != 1
                    || a.tabs[0].ticket != 0
                    || a.tabs[0].live()
                    || a.tabs[0].group == a.tabs[1].group
                    || a.saved().len() != 1
                    || a.library.lock().unwrap().data.items.len() != 2
                {
                    self.end(a, "FAIL cold restore");
                    return;
                }
                self.snap(a, "restored");
                event(Action::Select(a.tabs[0].id));
                self.advance(
                    31,
                    "Restart restored the active URL and groups. Inactive tab stayed unloaded.",
                );
            }
            31 if a.sel == 0
                && a.current().live()
                && !a.current().loading
                && a.current().title == "Sable local page" =>
            {
                self.advance(
                    32,
                    "Inactive tab loaded on selection. Waiting for memory saver.",
                );
            }
            32 if a.tabs[1].page.as_ref().is_some_and(|p| p.suspended) && waited > 47_000 => {
                event(Action::Select(a.tabs[1].id));
                self.advance(33, "Inactive Chromium tab suspended");
            }
            33 if a.sel == 1
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| !p.suspended && p.visible) =>
            {
                event(Action::Import);
                self.advance(34, "Resumed. Opening local import.");
            }
            34 if a.panel == Panel::Import => {
                self.snap(a, "import");
                a.begin_review(transfer::Input::File("tests/transfer-sample.json".into()));
                self.advance(35, "Read transfer file");
            }
            35 if a.panel == Panel::Preview => {
                self.snap(a, "import-preview");
                event(Action::Apply);
                self.advance(36, "Confirmed local import");
            }
            36 if a.panel == Panel::Archive && a.imports.archive.items.len() == 7 => {
                self.snap(a, "imported");
                if a.saved().len() != 3
                    || a.tabs.len() != 2
                    || a.library.lock().unwrap().data.items.len() != 3
                {
                    self.end(a, "FAIL incorrect archive, saved group or bookmark count");
                    return;
                }
                unsafe {
                    let _ = SetWindowTextW(a.edit, w!("Science"));
                }
                event(Action::Submit);
                self.advance(37, "Imported six categories without navigating");
            }
            37 if a.imports.archive.visible.len() == 1 => {
                self.snap(a, "import-search");
                event(Action::ExitPanel);
                self.advance(38, "Search matched one history record");
            }
            38 if a.panel == Panel::Page => {
                if !a.imports.archive.items.is_empty()
                    || !a.prefs.prefer_chromium.contains("127.0.0.1")
                {
                    self.end(a, "FAIL releasing archive or remembering engine choice");
                    return;
                }
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
