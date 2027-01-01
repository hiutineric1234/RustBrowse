//! A disposable MV3 action overlaps the trailing preview. Exercise nested
//! child input and the separate Win32 parent-notification fallback.
use super::*;
use split::Command as C;

// Aim at the exposed part of the first page, even when most of its
// content rectangle lies beyond the right side of the client area.
fn preview_point(a: &App) -> (i32, i32) {
    let area = a
        .split_plan()
        .and_then(|p| p.content(a.tabs.first()?.id))
        .expect("the first page must be visible in the fixture");
    let left = area.x.max(0);
    let right = (area.x + area.w).min(a.w);
    (left + (right - left) / 2, area.y + area.h / 3)
}

impl Probe {
    pub(super) fn overlay_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |action| post(hwnd, Event::Action(action));
        let stable = a.on_canvas() && !a.canvas.moving() && !a.current().loading;
        let ready = |status: &str| {
            a.extensions
                .vault
                .as_ref()
                .is_some_and(|v| v.fixture_status(status))
        };
        if (1507..=1508).contains(&self.phase)
            && (a.current().ticket != self.ticket || a.panel != Panel::Vault)
        {
            self.end(
                a,
                "FAIL popup input reached a pane or dismissed the extension",
            );
            return;
        }
        match self.phase {
            1500 => {
                self.set_size(a, 1116, 768);
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(1501, "Open four isolated fixture pages");
            }
            1501..=1503
                if a.tabs.len() == (self.phase - 1500) as usize
                    && !a.current().loading
                    && a.current().page.is_some() =>
            {
                event(Action::New);
                event(Action::Go(format!(
                    "{}pane-{}",
                    self.server,
                    a.tabs.len() + 1
                )));
                self.advance(self.phase + 1, "Load the next fixture");
            }
            1504 if !a.current().loading && a.current().page.is_some() && a.tabs.len() == 4 => {
                event(Action::Split(C::Canvas(true)));
                event(Action::Split(C::Spread(false)));
                self.advance(1505, "Place the fourth page beside a wraparound preview");
            }
            1505 if stable
                && a.sel == 3
                && a.canvas.strip.slots == 1
                && Self::visible_panes(a, 3) =>
            {
                self.ticket = a.current().ticket;
                let dir = a.base.join("canvas-action-fixture");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("manifest.json"),r#"{"manifest_version":3,"name":"Canvas popup fixture","version":"1.0","action":{"default_popup":"panel.html"}}"#).unwrap();
                fs::write(dir.join("panel.html"),r#"<!doctype html><title>Loading fixture</title>
                    <style>body{margin:0}button{width:100vw;height:100vh;background:#173653;color:white;font:18px system-ui;border:0}</style>
                    <button>Local extension action</button><script src="panel.js"></script>"#).unwrap();
                fs::write(dir.join("panel.js"),r#"let clicks=0;document.title='Ready';
                    document.querySelector('button').onclick=e=>{if(e.isTrusted)document.title='Activated '+(++clicks)};"#).unwrap();
                a.set_panel(Panel::DownloadBitwarden);
                a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .install_bitwarden(hwnd, &dir)
                    .unwrap();
                self.advance(
                    1506,
                    "Install a local extension with no permissions or stored items",
                );
            }
            1506 if ready("Ready") => {
                if !a.popup.as_ref().is_some_and(|p| p.in_front(hwnd)) {
                    self.end(a, "FAIL test popup is behind the page");
                    return;
                }
                self.snap(a, "overlay");
                let (x, y) = preview_point(a);
                let p = POINT {
                    x: (x as f32 * a.scale).round() as i32,
                    y: (y as f32 * a.scale).round() as i32,
                };
                if a.canvas_body_pixel(p) != Some(a.tabs[0].id)
                    || unsafe { ChildWindowFromPointEx(hwnd, p, CWP_SKIPINVISIBLE) }
                        != a.popup.as_ref().unwrap().hwnd
                {
                    self.end(a, "FAIL fixture does not cover the trailing preview");
                    return;
                }
                if self.surface_press(a, x, y) {
                    self.advance(
                        1507,
                        "Send a real press to the extension above the next pane",
                    );
                }
            }
            1507 if ready("Activated 1") => {
                // The release harness sends the synchronous notification
                // from another process. Check the same decision directly
                // here while the UI thread is inside this probe callback.
                let (x, y) = preview_point(a);
                let px = (x as f32 * a.scale).round() as isize;
                let py = (y as f32 * a.scale).round() as isize;
                let lp = LPARAM((py << 16) | (px & 0xffff));
                if a.parent_press(lp).is_some() {
                    self.end(a, "FAIL parent notification selected the covered pane");
                    return;
                }
                if self.surface_press(a, x, y) {
                    self.advance(
                        1508,
                        "Handle the nested parent notification on the same point",
                    );
                }
            }
            1508 if ready("Activated 2") => {
                event(Action::ExitPanel);
                self.advance(
                    1509,
                    "Two trusted clicks stayed in the extension on the same page",
                );
            }
            1509 if stable
                && a.panel == Panel::Page
                && a.current().ticket == self.ticket
                && a.extensions.vault.is_none() =>
            {
                let (x, y) = preview_point(a);
                if self.surface_press(a, x, y) {
                    self.advance(1510, "Click the same point after closing the popup");
                }
            }
            1510 if stable && a.sel == 0 && a.tabs.len() == 4 => {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
