//! Capture only the private probe window. WebView2 owns the six redirected
//! surfaces, so save those separately for each layout via CapturePreview.
//! Record real paint times rather than simulating the focus line in the video.
use super::*;
use split::{Command as C, Pane};
const START: u32 = 1210;
const STEPS: usize = 9;

impl Probe {
    pub(crate) fn after_frame(&self, a: &App) {
        if (1300..=1398).contains(&self.phase) {
            self.record_canvas(a);
            return;
        }
        if !(START..START + 2 * STEPS as u32).contains(&self.phase)
            || (self.phase - START) % 2 != 0
            || a.tabs.len() != 6
        {
            return;
        }
        let elapsed = self.since.elapsed().as_micros();
        if elapsed > 350_000 || a.panel != Panel::Page || !a.splitting() {
            return;
        }
        let stage = (self.phase - START) / 2;
        let file = a
            .base
            .join("take")
            .join(format!("frame-{stage}-{elapsed:07}.bmp"));
        unsafe { capture(a.hwnd, &file) }
    }
    pub(super) fn motion_probe(&mut self, a: &mut App) {
        let hwnd = a.hwnd;
        let event = |command| post(hwnd, Event::Action(command));
        match self.phase {
            1200 => {
                fs::create_dir_all(a.base.join("take")).unwrap();
                fs::copy(
                    self.folder.join("test-profile.txt"),
                    self.folder.join("take.txt"),
                )
                .unwrap();
                let file = a.base.join("fixtures/Windual/appearance-v1.json");
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                model::write_atomic(&file, include_bytes!("../../tests/appearance-ocean.json"))
                    .unwrap();
                if a.prefs.oled {
                    event(Action::ToggleOled);
                }
                a.sync_appearance(crate::appearance::Trigger::Popup);
                self.set_size(a, 1016, 738);
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(1201, "Load the first local page in the private desktop");
            }
            1201..=1205
                if a.current().live()
                    && !a.current().loading
                    && !a.current().title.is_empty()
                    && a.tabs.len() == (self.phase - 1200) as usize =>
            {
                event(Action::New);
                event(Action::Go(format!(
                    "{}pane-{}",
                    self.server,
                    a.tabs.len() + 1
                )));
                self.advance(self.phase + 1, "Create an independent local controller");
            }
            1206 if a.tabs.len() == 6
                && a.tabs
                    .iter()
                    .all(|t| t.live() && !t.loading && t.error.is_none()) =>
            {
                self.panes.tickets = a.tabs.iter().map(|t| t.ticket).collect();
                if self
                    .panes
                    .tickets
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    != 6
                {
                    self.end(a, "FAIL duplicate ticket");
                    return;
                }
                event(Action::Select(a.tabs[0].id));
                self.advance(1207, "Return to the first tab");
            }
            1207 if a.sel == 0 && a.panel == Panel::Page => {
                event(Action::Split(C::Fill));
                self.advance(START, "Fill the grid with six existing tabs");
            }
            START..=1227 if Self::visible_panes(a, 6) && a.panel == Panel::Page => {
                let stage = (self.phase - START) as usize / 2;
                let plan = a.split_plan().unwrap();
                let selected = [0, 1, 3, 3, 4, 2, 3, 3, 3][stage];
                let main = (3..=7).contains(&stage);
                if a.sel != selected
                    || plan.main != main.then_some(Pane::Tab(a.tabs[selected].id))
                    || a.tabs
                        .iter()
                        .map(|t| t.ticket)
                        .ne(self.panes.tickets.iter().copied())
                {
                    self.end(
                        a,
                        "FAIL selected tab, layout or controller ticket changed unexpectedly",
                    );
                    return;
                }
                let name = format!("focus-{stage}");
                let geometry: Vec<_> = plan.panes.iter().map(|(_, r)| *r).collect();
                let (motion, changes, paints, running) = a.indicator_probe();
                if (self.phase - START) % 2 == 0 {
                    if running {
                        return;
                    }
                    if matches!(stage, 1 | 2 | 4 | 5 | 6) && self.panes.geometry != geometry {
                        self.end(a, "FAIL selecting a pane resized another slot");
                        return;
                    }
                    self.panes.geometry = geometry;
                    self.request_views(a, &name, self.phase + 1);
                    return;
                }
                if self.since.elapsed().as_millis() < 1000 || !self.capture_views(a, &name) {
                    return;
                }
                let cells:Vec<_>=a.tabs.iter().enumerate().map(|(i,t)|{
                    let r=plan.content(t.id).unwrap().pixels(a.scale);
                    let header=plan.cell(Pane::Tab(t.id)).unwrap().pixels(a.scale);
                    serde_json::json!({"id":i+1,"content":[r.left,r.top,r.right,r.bottom],"cap":[header.left,header.top,header.right,r.top]})
                }).collect();
                let record = serde_json::json!({"stage":stage,"cells":cells,"active":a.sel+1,
                    "main":main,"motion":motion,"changes":changes,"paints":paints,"running":running});
                fs::write(
                    a.base.join("take").join(format!("layout-{stage}.json")),
                    record.to_string(),
                )
                .unwrap();
                let _=writeln!(self.log,"stage={stage} focused={} main={main} motion={motion} changes={changes} cue_paints={paints} idle={}",a.sel+1,!running);
                if running {
                    self.end(a, "FAIL animation did not stop");
                    return;
                }
                let next = self.phase + 1;
                match stage {
                    0 | 1 | 3 | 4 => {
                        let id = match stage {
                            0 => 1,
                            1 => 3,
                            3 => 4,
                            _ => 2,
                        };
                        if self.click_main(a, Action::Split(C::Focus(a.tabs[id].id))) {
                            self.advance(next, "Click the visible caption of another pane");
                        }
                    }
                    2 => {
                        event(Action::Split(C::Main(true)));
                        self.advance(next, "Switch to Main + sides");
                    }
                    5 => {
                        Self::key(a, VK_F6.0);
                        self.advance(next, "Move focus with F6");
                    }
                    6 => {
                        Self::drag_bar(a, 1, -66);
                        self.advance(next, "Resize the main divider");
                    }
                    7 => {
                        event(Action::Split(C::Grid));
                        self.advance(next, "Return to the 3 by 2 grid");
                    }
                    _ => {
                        if motion && (changes < 5 || paints == 0) {
                            self.end(a, "FAIL missing native cue");
                            return;
                        }
                        self.end(a, "PASS");
                    }
                }
            }
            _ => {}
        }
    }
}
