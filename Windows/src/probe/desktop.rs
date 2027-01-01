//! Library, extensions, renderer selection and session handoff.
use super::*;

impl Probe {
    pub(super) fn desktop_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        match self.phase {
            3 if a.saved().len() == 1 => {
                self.snap(a, "groups");
                event(Action::OpenGroup(0));
                self.advance(4, "Group saved");
            }
            4 if a.tabs.len() == 2 && a.current().page.is_some() && !a.current().loading => {
                event(Action::Show(Panel::Extensions));
                self.advance(5, "Saved group reopened");
            }
            5 => {
                let dir = a.base.join("test-extension");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("manifest.json"),r#"{"manifest_version":3,"name":"Sable offline fixture","version":"1.0","action":{"default_popup":"panel.html"},"content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["page.js"],"run_at":"document_end"}]}"#).unwrap();
                fs::write(dir.join("page.js"), "document.title = 'Extension active';").unwrap();
                fs::write(
                    dir.join("panel.html"),
                    "<title>Sable Action</title><h1>Offline action</h1>",
                )
                .unwrap();
                a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .install(a.hwnd, &dir.to_string_lossy())
                    .unwrap();
                self.advance(6, "Requested test extension");
            }
            6 if a
                .extensions
                .installed
                .iter()
                .any(|e| e.name == "Sable offline fixture" && e.enabled) =>
            {
                self.snap(a, "extensions");
                a.event(Event::Action(Action::Show(Panel::Addons)));
                let Some(query) = a.pending_extension_query() else {
                    self.end(a, "FAIL profile query did not start");
                    return;
                };
                self.ticket = query;
                a.event(Event::Action(Action::Show(Panel::Extensions)));
                self.advance(171, "Requested a newer extension list");
            }
            171 if a.pending_extension_query().is_none() => {
                a.event(Event::Extensions(self.ticket, Ok(vec![])));
                let Some(ext) = a
                    .extensions
                    .installed
                    .iter()
                    .find(|e| e.name == "Sable offline fixture")
                else {
                    self.end(a, "FAIL stale extension query superseded the current list");
                    return;
                };
                if !a.prefs.extension_actions.contains_key(&ext.id) {
                    self.end(a, "FAIL action not stored");
                    return;
                }
                event(Action::Show(Panel::Addons));
                event(Action::Pin(tools::Tool::Extension(ext.id.clone())));
                event(Action::OpenExtension(ext.id.clone()));
                self.advance(
                    168,
                    "Ignored stale extension query and pinned the installed action",
                );
            }
            168 if a.panel == Panel::Vault
                && a.extensions.vault.is_some()
                && a.extensions.selected.is_some() =>
            {
                event(Action::ExitPanel);
                event(Action::Reload);
                self.advance(21, "Extension added, testing content script");
            }
            21 if !a.current().loading && a.current().title == "Extension active" => {
                event(Action::Show(Panel::Extensions));
                self.advance(22, "Confirmed extension content script on local page");
            }
            22 if a
                .extensions
                .installed
                .iter()
                .any(|e| e.name == "Sable offline fixture" && e.enabled) =>
            {
                event(Action::ChangeExt(
                    a.extensions
                        .installed
                        .iter()
                        .find(|e| e.name == "Sable offline fixture")
                        .unwrap()
                        .id
                        .clone(),
                ));
                self.advance(7, "Requested disable");
            }
            7 if a
                .extensions
                .installed
                .iter()
                .any(|e| e.name == "Sable offline fixture" && !e.enabled) =>
            {
                event(Action::ExitPanel);
                event(Action::Reload);
                self.advance(23, "Disabled, checking script is gone");
            }
            23 if !a.current().loading && a.current().title == "Sable local page" => {
                event(Action::Show(Panel::Extensions));
                self.advance(24, "No script after disable");
            }
            24 if a
                .extensions
                .installed
                .iter()
                .any(|e| e.name == "Sable offline fixture" && !e.enabled) =>
            {
                event(Action::Show(Panel::RemoveExt(
                    a.extensions
                        .installed
                        .iter()
                        .find(|e| e.name == "Sable offline fixture")
                        .unwrap()
                        .id
                        .clone(),
                )));
                event(Action::Apply);
                self.advance(8, "Extension disabled");
            }
            8 if !a
                .extensions
                .installed
                .iter()
                .any(|e| e.name == "Sable offline fixture") =>
            {
                event(Action::Mode(Mode::Lite));
                self.advance(9, "Extension removed");
            }
            9 if a.panel == Panel::Confirm(Mode::Lite) => {
                a.tabs[a.sel].url = format!("{}servo-start", self.server);
                event(Action::Apply);
                self.advance(10, "Switch to Lite");
            }
            10 if a.renderer.chromium_pids.is_empty()
                && a.in_servo()
                && a.current().title == "Second local page"
                && a.current().url == format!("{}another", self.server) =>
            {
                self.snap(a, "servo");
                let _ = writeln!(
                    self.log,
                    "Servo redirect, title and current address verified"
                );
                event(Action::Show(Panel::Library(true)));
                self.advance(11, "Chromium group exited. Servo attached");
            }
            11 => {
                self.snap(a, "library");
                event(Action::ExitPanel);
                event(Action::New);
                event(Action::ToggleOled);
                self.advance(12, "Library");
            }
            12 => {
                if a.current().group != crate::session::DEFAULT
                    || a.current().return_to != Some(a.tabs[1].id)
                {
                    self.end(a, "FAIL new loose tab lost its grouped source");
                    return;
                }
                self.snap(a, "standard");
                event(Action::ToggleOled);
                event(Action::CloseCurrent);
                event(Action::Mode(Mode::Chromium));
                self.advance(13, "OLED toggle");
            }
            13 if a.panel == Panel::Confirm(Mode::Chromium) => {
                if a.sel != 1 || a.current().url != format!("{}another", self.server) {
                    self.end(
                        a,
                        "FAIL closing loose tab did not return to its grouped source",
                    );
                    return;
                }
                event(Action::Apply);
                self.advance(14, "Return to Chromium");
            }
            14 if a.current().engine == Some(Engine::Chromium)
                && a.current().title == "Second local page"
                && !a.current().loading =>
            {
                let session = crate::session::Session::read(&a.base.join("Session.json")).unwrap();
                if session.open.len() != 2
                    || !session.open[1].url.ends_with("/another")
                    || session.saved.len() != 1
                    || session.active != 1
                    || a.library.lock().unwrap().data.items.len() != 2
                {
                    self.end(a, "FAIL saved session");
                    return;
                }
                event(Action::Show(Panel::Tools));
                self.advance(15, "Verified session, selected tab and library");
            }
            15 => {
                self.snap(a, "settings");
                event(Action::ExitPanel);
                a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .open(&format!("{}another#restored", self.server))
                    .unwrap();
                self.advance(16, "Navigate the active tab to a new address");
            }
            16 if a.current().url.ends_with("/another#restored")
                && a.current().title == "Second local page"
                && !a.current().loading =>
            {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
