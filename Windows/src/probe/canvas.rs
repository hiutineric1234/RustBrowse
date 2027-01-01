//! Exercise the real window, hit regions, controller rectangles and input queue
//! on an inactive desktop. The interactive preview has no scripted input.
use super::*;
mod resize;
use split::Command as C;
use windows::Win32::Graphics::Gdi::ClientToScreen;

const FIRST: u32 = 1310;
const SELECTION: [usize; 14] = [0, 0, 1, 2, 3, 4, 4, 5, 6, 7, 0, 0, 7, 0];
/// Seed tab metadata, not eight live controllers. The normal Restore event
/// requests only pages intersecting the initial viewport. Ordinary preview
/// launches do not install a probe, an input driver or a recording callback.
pub fn prepare_preview(a: &mut App) -> Result<(), String> {
    let folder = a.base.join("fixtures/Windual");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    model::write_atomic(
        &folder.join("appearance-v1.json"),
        include_bytes!("../../tests/appearance-ocean.json"),
    )
    .map_err(|e| e.to_string())?;
    a.prefs.oled = false;
    if std::env::args().any(|arg| arg == "--preview-test") {
        let mut runner = Probe::new(a, false);
        runner.advance(1370, "Check the packaged canvas with lazy startup");
        a.seed_preview(&runner.server);
        a.probe = Some(runner);
    } else {
        a.seed_preview(&fixtures::server(None));
    }
    Ok(())
}
fn layout(a: &App) -> serde_json::Value {
    let plan = a.split_plan().unwrap();
    let cells: Vec<_> = a
        .tabs
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let r = plan.content(t.id)?.pixels(a.scale);
            Some(serde_json::json!({"id":i+1,"content":[r.left,r.top,r.right,r.bottom]}))
        })
        .collect();
    serde_json::json!({"active":a.sel+1,"cells":cells,"pair":a.on_canvas()&&a.canvas.strip.slots==2,
        "x":a.canvas.offset,"width":a.w,"height":a.h})
}

impl Probe {
    pub(crate) fn trace_travel(&self, a: &App, event: &Event) {
        if !matches!(self.phase, 1356..=1358 | 1377) {
            return;
        }
        let label = match event {
            Event::CanvasPress(id) => format!(
                "content from {:?}",
                a.tabs.iter().position(|t| t.id == *id).map(|i| i + 1)
            ),
            Event::Action(Action::CyclePane(forward)) => format!("key forward={forward}"),
            Event::PageFocus(ticket) => format!(
                "focus from {:?}",
                a.tabs
                    .iter()
                    .position(|t| t.ticket == *ticket)
                    .map(|i| i + 1)
            ),
            _ => return,
        };
        let _ = writeln!(
            &self.log,
            "{} ms  selected={} offset={} moving={} {label}",
            self.since.elapsed().as_millis(),
            a.sel + 1,
            a.canvas.offset,
            a.canvas.moving()
        );
    }
    pub(super) fn record_canvas(&self, a: &App) {
        if !(FIRST..FIRST + 2 * SELECTION.len() as u32).contains(&self.phase)
            || (self.phase - FIRST) % 2 != 0
            || self.since.elapsed().as_millis() > 600
            || a.panel != Panel::Page
            || !a.splitting()
        {
            return;
        }
        let stage = (self.phase - FIRST) / 2;
        let us = self.since.elapsed().as_micros();
        let path = a
            .base
            .join("canvas")
            .join(format!("move-{stage:02}-{us:07}"));
        let _ = fs::write(path.with_extension("json"), layout(a).to_string());
        unsafe { capture(a.hwnd, &path.with_extension("bmp")) }
    }
    fn swipe(a: &App, dx: i32) {
        let x = a.w / 2;
        let y = a.header() + 14;
        // Feed a short gesture to the private window only. Keep the message
        // pump free to draw every intermediate position before release.
        let handle = a.hwnd.0 as usize;
        let scale = a.scale;
        Self::point(a.hwnd, WM_LBUTTONDOWN, x, y, scale);
        std::thread::spawn(move || {
            let w = HWND(handle as _);
            for k in 1..=9 {
                std::thread::sleep(Duration::from_millis(16));
                Self::drag_to(w, x + dx * k / 9, y, scale);
            }
            std::thread::sleep(Duration::from_millis(12));
            Self::point(w, WM_LBUTTONUP, x + dx, y, scale);
        });
    }
    fn wheel(a: &App, delta: i16) {
        let mut pt = POINT {
            x: 200,
            y: (a.h - 20).max(0),
        };
        unsafe {
            let _ = ClientToScreen(a.hwnd, &mut pt);
            let _ = PostMessageW(
                Some(a.hwnd),
                WM_MOUSEHWHEEL,
                WPARAM(((delta as u16) as usize) << 16),
                LPARAM(((pt.y as isize) << 16) | (pt.x as isize & 0xffff)),
            );
        }
    }
    pub(super) fn canvas_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |c| post(hwnd, Event::Action(c));
        let focus = |i: usize| Action::Split(C::Focus(a.tabs[i].id));
        match self.phase {
            1351..=1369 => self.canvas_resize_probe(a),
            1300 => {
                {
                    fs::create_dir_all(a.base.join("canvas")).unwrap();
                    fs::copy(
                        self.folder.join("test-profile.txt"),
                        self.folder.join("canvas-take.txt"),
                    )
                    .unwrap();
                    self.set_size(a, 1016, 738);
                }
                let file = a.base.join("fixtures/Windual/appearance-v1.json");
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                model::write_atomic(&file, include_bytes!("../../tests/appearance-ocean.json"))
                    .unwrap();
                if a.prefs.oled {
                    event(Action::ToggleOled);
                }
                a.sync_appearance(crate::appearance::Trigger::Popup);
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(1301, "Open local journal in a fresh profile");
            }
            1301..=1307
                if a.tabs.len() == (self.phase - 1300) as usize
                    && a.current().live()
                    && !a.current().loading
                    && !a.current().title.is_empty() =>
            {
                event(Action::New);
                event(Action::Go(format!(
                    "{}pane-{}",
                    self.server,
                    a.tabs.len() + 1
                )));
                self.advance(self.phase + 1, "Load independent page");
            }
            1308 if a.tabs.len() == 8
                && a.tabs.iter().all(|t| {
                    t.live() && !t.loading && t.error.is_none() && !t.title.is_empty()
                }) =>
            {
                self.panes.tickets = a.tabs.iter().map(|t| t.ticket).collect();
                if self
                    .panes
                    .tickets
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    != 8
                {
                    self.end(a, "FAIL duplicate controller");
                    return;
                }
                event(Action::Select(a.tabs[0].id));
                self.advance(1309, "Select first of eight");
            }
            1309 if a.sel == 0 && a.panel == Panel::Page => {
                event(Action::Split(C::Fill));
                self.advance(FIRST, "Save six-grid before entering Canvas");
            }
            1350 if a.panel == Panel::Split => {
                self.snap(a, "canvas-chooser");
                if self.click_popup(a, Action::Split(C::Canvas(true))) {
                    self.advance(FIRST + 2, "Choose Canvas through popup");
                }
            }
            1310..=1337 if a.panel == Panel::Page && a.splitting() && !a.canvas.moving() => {
                let stage = (self.phase - FIRST) as usize / 2;
                let is_canvas = (1..=12).contains(&stage);
                let pair = (6..=10).contains(&stage);
                let expected = if !is_canvas {
                    6
                } else if pair {
                    4
                } else {
                    3
                };
                if is_canvas != a.on_canvas()
                    || a.sel != SELECTION[stage]
                    || (is_canvas && a.canvas.ids.len() != 8)
                    || a.tabs
                        .iter()
                        .map(|t| t.ticket)
                        .ne(self.panes.tickets.iter().copied())
                {
                    self.end(
                        a,
                        &format!(
                            "FAIL stage {stage} selected={} on_canvas={} members={}",
                            a.sel + 1,
                            a.on_canvas(),
                            a.canvas.ids.len()
                        ),
                    );
                    return;
                }
                let visible = a
                    .tabs
                    .iter()
                    .filter(|t| t.page.as_ref().is_some_and(|p| p.visible))
                    .count();
                if !Self::visible_panes(a, expected) || visible != expected {
                    let _ = writeln!(
                        self.log,
                        "waiting stage {stage} visible={visible} expected={expected} {}",
                        layout(a)
                    );
                    return;
                }
                if stage == 0 {
                    self.panes.geometry = a
                        .split_plan()
                        .unwrap()
                        .panes
                        .iter()
                        .map(|(_, r)| *r)
                        .collect();
                }
                if stage == 13
                    && self.panes.geometry
                        != a.split_plan()
                            .unwrap()
                            .panes
                            .iter()
                            .map(|(_, r)| *r)
                            .collect::<Vec<_>>()
                {
                    self.end(a, "FAIL lost original split layout");
                    return;
                }
                let name = format!("canvas-{stage:02}");
                if (self.phase - FIRST) % 2 == 0 {
                    self.request_views(a, &name, self.phase + 1);
                    return;
                }
                if self.since.elapsed().as_millis() < 600 || !self.capture_views(a, &name) {
                    return;
                }
                fs::write(
                    a.base.join("canvas").join(format!("stage-{stage:02}.json")),
                    layout(a).to_string(),
                )
                .unwrap();
                let _=writeln!(self.log,"stage={stage} selected={} visible={visible} settled=true controller identity preserved",a.sel+1);
                let next = self.phase + 1;
                match stage {
                    0 => {
                        event(Action::Show(Panel::Split));
                        self.advance(1350, "Open layout picker");
                    }
                    1 => {
                        if self.click_main(a, focus(1)) {
                            self.advance(next, "Click the visible right preview title");
                        }
                    }
                    2 => {
                        Self::swipe(a, -148);
                        self.advance(next, "Swipe left in the actual title band");
                    }
                    3 => {
                        Self::key(a, VK_F6.0);
                        self.advance(next, "Next tab by keyboard");
                    }
                    4 => {
                        Self::wheel(a, 120);
                        self.advance(next, "Horizontal wheel step");
                    }
                    5 => {
                        if self.click_main(a, Action::Split(C::Spread(true))) {
                            self.advance(next, "Select the two-page control");
                        }
                    }
                    6 => {
                        self.advance(1351, "Check resizing and body clicks between live WebViews");
                    }
                    7 => {
                        if self.click_main(a, Action::Split(C::Pan(true))) {
                            self.advance(next, "Go past tab six using the next arrow");
                        }
                    }
                    8 => {
                        Self::swipe(a, -91);
                        self.advance(next, "Reveal the eighth page with a drag");
                    }
                    9 => {
                        Self::key(a, VK_F6.0);
                        self.advance(next, "Wrap from eight to one on the same canvas");
                    }
                    10 => {
                        if self.click_main(a, Action::Split(C::Spread(false))) {
                            self.advance(next, "Focus on a single page");
                        }
                    }
                    11 => {
                        Self::swipe(a, 154);
                        self.advance(next, "Wrap from one back to eight");
                    }
                    12 => {
                        if self.click_main(a, Action::Split(C::Canvas(false))) {
                            self.advance(next, "Exit to the original six panes");
                        }
                    }
                    _ => self.end(a, "PASS"),
                }
            }
            1370 if Self::visible_panes(a, 3) && !a.canvas.moving() => {
                if !a.on_canvas()
                    || a.tabs.len() != 8
                    || a.tabs.iter().filter(|t| t.ticket != 0).count() != 3
                {
                    self.end(a, "FAIL extra renderers on startup");
                    return;
                }
                self.request_views(a, "preview", 1371);
            }
            1371 if self.since.elapsed().as_millis() > 560 => {
                if !self.capture_views(a, "preview") {
                    return;
                }
                Self::swipe(a, -126);
                self.advance(1372, "Swipe to load one new adjacent page");
            }
            1372 if a.sel == 1 && !a.canvas.moving() && Self::visible_panes(a, 3) => {
                if a.tabs.iter().filter(|t| t.ticket != 0).count() != 4 {
                    self.end(a, "FAIL expected only four loaded pages");
                    return;
                }
                if self.click_main(a, Action::Split(C::Spread(true))) {
                    self.advance(1373, "Switch to a pair");
                }
            }
            1373 if !a.canvas.moving()
                && a.canvas.strip.slots == 2
                && Self::visible_panes(a, 4) =>
            {
                if self.click_main(a, Action::Split(C::Canvas(false))) {
                    self.advance(1374, "Leave to original six-grid");
                }
            }
            1374 if !a.on_canvas() && Self::visible_panes(a, 6) => {
                event(Action::Split(C::Canvas(true)));
                self.advance(1375, "Re-enter without losing the selected tab");
            }
            1375 if a.on_canvas() && a.sel == 1 && Self::visible_panes(a, 3) => {
                Self::point(hwnd, WM_LBUTTONDOWN, a.w / 2, a.header() + 12, a.scale);
                Self::drag_to(hwnd, a.w / 2 - 122, a.header() + 12, a.scale);
                Self::point(hwnd, WM_CANCELMODE, 0, 0, a.scale);
                self.advance(1376, "Cancel a partial drag via WM_CANCELMODE");
            }
            1376 if a.sel == 1 && !a.canvas.moving() && Self::visible_panes(a, 3) => {
                if a.canvas.offset != 0 || unsafe { GetCapture() == hwnd } {
                    self.end(a, "FAIL drag capture stuck");
                    return;
                }
                for _ in 0..9 {
                    event(Action::CyclePane(true));
                }
                for _ in 0..5 {
                    event(Action::CyclePane(false));
                }
                self.advance(1377, "Rapidly reverse a fourteen-command burst");
            }
            1377 if self.since.elapsed().as_millis() > 800
                && !a.canvas.moving()
                && Self::visible_panes(a, 3) =>
            {
                if a.sel != 5 || a.canvas.offset != 0 {
                    self.end(
                        a,
                        &format!("FAIL stale focus after rapid traversal {}", a.sel + 1),
                    );
                    return;
                }
                event(Action::Split(C::Spread(true)));
                self.advance(1378, "Two-page mode after fast input");
            }
            1378 if !a.canvas.moving() && Self::visible_panes(a, 4) => {
                self.set_size(a, 730, 671);
                self.advance(1379, "Narrow the paired viewport");
            }
            1379 if a.w < 740
                && a.canvas.pair
                && a.canvas.strip.slots == 1
                && Self::visible_panes(a, 3) =>
            {
                self.set_size(a, 1016, 738);
                self.advance(1380, "Expand and recover both pages");
            }
            1380 if a.canvas.strip.slots == 2 && a.sel == 5 && Self::visible_panes(a, 4) => {
                if self.click_main(a, Action::New) {
                    self.advance(1381, "Open a ninth blank tab on the canvas");
                }
            }
            1381 if a.on_canvas()
                && a.tabs.len() == 9
                && a.home()
                && a.canvas.full(a.current().id) =>
            {
                event(Action::CloseCurrent);
                self.advance(1382, "Closing a blank returns to its source");
            }
            1382 if a.tabs.len() == 8
                && a.sel == 5
                && !a.canvas.moving()
                && Self::visible_panes(a, 4) =>
            {
                Self::point(hwnd, WM_LBUTTONDOWN, a.w / 2, a.header() + 12, a.scale);
                Self::drag_to(hwnd, a.w / 2 + 84, a.header() + 12, a.scale);
                Self::key(a, VK_ESCAPE.0);
                self.advance(1383, "Escape cancels an unfinished gesture");
            }
            1383 if !a.canvas.moving()
                && a.canvas.offset == 0
                && a.sel == 5
                && Self::visible_panes(a, 4) =>
            {
                let other = a
                    .tabs
                    .iter()
                    .find(|t| t.id != a.current().id && a.canvas.full(t.id))
                    .unwrap();
                self.ticket = other.ticket;
                other.page.as_ref().unwrap().focus();
                self.advance(
                    1385,
                    "A real WebView focus still selects its partner after a gesture",
                );
            }
            1385 if a.current().ticket == self.ticket && !a.canvas.moving() => {
                event(Action::Select(a.tabs[5].id));
                self.advance(1386, "Restore sixth page using its stable ID");
            }
            1386 if a.sel == 5
                && !a.canvas.moving()
                && a.current().page.as_ref().is_some_and(|p| p.owns_focus()) =>
            {
                event(Action::CloseCurrent);
                self.advance(1384, "Closing a page selects the next canvas neighbour");
            }
            1384 if a.tabs.len() == 7
                && a.current().url.ends_with("/pane-7")
                && a.canvas.full(a.current().id)
                && Self::visible_panes(a, 4) =>
            {
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
