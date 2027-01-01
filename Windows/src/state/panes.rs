//! Per-Space split layouts. Focus changes exchange slots without moving a
//! controller between tabs. Only an explicit Add or Fill can open extra pages.
use super::*;
use sable_core::split::{Axis, Command, Layouts, Node, Pane, Plan, MAX};
use Pane::Tab as Slot;

mod saved;
mod sets;
mod storage;
use storage::Positions;
pub(super) use storage::{restore_sets, save_sets};
impl App {
    pub fn split_tree(&self) -> Option<&Node> {
        self.splits.get(&self.current().space)
    }
    pub fn splitting(&self) -> bool {
        self.fullscreen.is_none()
            && self.player.is_none()
            && self.panel.shows_page()
            && !self.canvas_start()
            && (self.on_canvas() || self.split_tree().is_some())
    }
    pub(crate) fn main_split(&self) -> bool {
        self.split_tree().map_or_else(
            || self.pending_main_split == Some(self.current().space),
            Node::follows_focus,
        )
    }

    pub(in crate::state) fn split_bounds(&self) -> Area {
        let left = self.rail_width();
        let top = self.header();
        bx(left, top, (self.w - left).max(1), (self.h - top).max(1))
    }

    pub fn split_plan(&self) -> Option<Plan> {
        if !self.splitting() {
            return None;
        }
        if self.on_canvas() {
            return Some(self.canvas.plan(self.header(), self.h, false));
        }
        Some(self.split_tree()?.plan(self.split_bounds()))
    }

    pub(super) fn promote_pane(&mut self, pane: Pane) -> bool {
        if self.on_canvas()
            || self.drag.is_some()
            || self.player.is_some()
            || !self.split_tree().is_some_and(Node::follows_focus)
        {
            return false;
        }
        let bounds = self.split_bounds();
        let space = self.current().space;
        self.splits
            .get_mut(&space)
            .is_some_and(|tree| tree.promote(pane, bounds))
    }

    // Input-enabled controllers can already have reported GotFocus on show.
    // Recheck native focus for an actual click even if there is no new event.
    pub(crate) fn child_press(&self, point: POINT) -> Option<Event> {
        if self.minimized || self.panel != Panel::Page || !self.splitting() {
            return None;
        }
        let plan = self.split_plan()?;
        let x = (point.x as f32 / self.scale).floor() as i32;
        let y = (point.y as f32 / self.scale).floor() as i32;
        self.tabs.iter().find_map(|t| {
            (t.id != self.current().id
                && t.hidden.is_none()
                && t.page.as_ref().is_some_and(|p| p.visible)
                && plan.content(t.id).is_some_and(|r| r.has(x, y)))
            .then_some(Event::PageFocus(t.ticket))
        })
    }
    // A press in a descendant of a popup can generate a notification for
    // the main window too. Only uncovered coordinates can select a pane.
    pub(crate) fn parent_press(&self, lp: LPARAM) -> Option<Event> {
        let point = POINT {
            x: lp.0 as i16 as i32,
            y: (lp.0 >> 16) as i16 as i32,
        };
        if self
            .popup
            .as_ref()
            .is_some_and(|p| p.covers(self.hwnd, point))
        {
            return None;
        }
        if self.on_canvas() {
            self.canvas_body_pixel(point).map(Event::CanvasPress)
        } else {
            self.servo_pane_at(lp).map(Event::PageFocus)
        }
    }
    // A hosted Servo window has no WebView2 GotFocus callback. Windows
    // supplies the click position relative to its parent in WM_PARENTNOTIFY.
    pub(crate) fn servo_pane_at(&self, lp: LPARAM) -> Option<u64> {
        if !self.splitting() || self.minimized || !self.tabs.iter().any(|t| t.servo.is_some()) {
            return None;
        }
        let x = (lp.0 as i16 as f32 / self.scale).floor() as i32;
        let y = ((lp.0 >> 16) as i16 as f32 / self.scale).floor() as i32;
        let plan = self.split_plan()?;
        self.tabs.iter().find_map(|t| {
            (t.servo.as_ref().is_some_and(|v| v.attached())
                && t.hidden.is_none()
                && plan.content(t.id).is_some_and(|r| r.has(x, y)))
            .then_some(t.ticket)
        })
    }

    pub fn split_candidates(&self) -> Vec<usize> {
        let space = self.current().space;
        let layout = self.split_tree();
        let reserved = self.background_panes(space);
        let mut indices: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                (i != self.sel
                    && t.space == space
                    && t.parked.is_none()
                    && !t.held_for_game
                    && !layout.is_some_and(|tree| tree.contains(Slot(t.id)))
                    && !reserved.contains(&t.id))
                .then_some(i)
            })
            .collect();
        indices.sort_by_key(|&i| {
            (
                self.tabs[i].group != self.current().group,
                !self.tabs[i].pinned,
            )
        });
        indices
    }
    pub(super) fn trim_splits(&mut self) {
        if self.splits.is_empty() && self.background_splits.is_empty() {
            return;
        }
        let positions = Positions::for_sets(&self.tabs, &self.splits, &self.background_splits);
        let valid = |space, p| match p {
            Slot(id) => positions
                .get(space, id)
                .is_some_and(|i| self.tabs[i].parked.is_none()),
            Pane::Play => true,
        };
        sets::retain_panes(&mut self.splits, &mut self.background_splits, valid);
        self.select_in_split(self.sel);
    }

    pub(super) fn restore_visible_panes(&mut self) {
        let panes = if self.on_canvas() {
            self.canvas
                .plan(self.header(), self.h, true)
                .panes
                .into_iter()
                .map(|(pane, _)| pane)
                .collect()
        } else if let Some(tree) = self.split_tree().filter(|_| self.splitting()) {
            tree.panes()
        } else {
            return;
        };
        for id in panes {
            let Some(i) = self.tabs.iter().position(|t| Slot(t.id) == id) else {
                continue;
            };
            let t = &self.tabs[i];
            if i == self.sel
                || t.ticket != 0
                || t.url.is_empty()
                || t.error.is_some()
                || t.parked.is_some()
            {
                continue;
            }
            let url = t.url.clone();
            let choice = self.decision_for(t, &url, self.prefs.mode);
            self.tabs[i].why = choice.reason;
            self.start_view(i, url, choice.engine);
        }
    }
    pub(super) fn focus_pane(&mut self, ticket: u64) {
        let Some(i) = self.tab_index(ticket) else {
            return;
        };
        let tab = &self.tabs[i];
        let pane = Slot(tab.id);
        if !self.splitting()
            || self.minimized
            || tab.hidden.is_some()
            || !(tab.page.as_ref().is_some_and(|page| page.visible)
                || tab.servo.as_ref().is_some_and(|view| view.attached()))
            || !self
                .split_plan()
                .is_some_and(|plan| plan.cell(pane).is_some())
        {
            return;
        }
        let moved = self.promote_pane(pane);
        if i == self.sel && !moved {
            return;
        }
        self.sel = i;
        self.remember_tab();
        self.manual_scroll = false;
        self.top_edit = false;
        self.update_address();
        self.pending_save = Some(Instant::now() + Duration::from_millis(500));
        self.layout();
        if self.on_canvas() {
            self.restore_visible_panes();
        }
    }
    fn insert_pane(&mut self, pane: Pane) -> bool {
        let space = self.current().space;
        let current = Slot(self.current().id);
        let main = self.main_split();
        let tree = self.splits.entry(space).or_insert(Node::Leaf(current));
        if !tree.split(current, pane, self.split_axis) {
            return false;
        }
        if main {
            tree.arrange_main(current);
        } else {
            self.split_axis = match self.split_axis {
                Axis::Across => Axis::Down,
                Axis::Down => Axis::Across,
            };
        }
        self.pending_main_split = None;
        true
    }

    pub(super) fn split_command(&mut self, command: Command) {
        match command {
            Command::Canvas(enabled) => return self.set_canvas(enabled),
            Command::Spread(pair) => return self.set_spread(pair),
            Command::Pan(forward) => return self.travel_canvas(forward, true),
            Command::Focus(id) if self.on_canvas() => {
                if let Some(i) = self
                    .tabs
                    .iter()
                    .position(|t| t.id == id && self.canvas.ids.contains(&t.id))
                {
                    if i == self.sel && !self.minimized {
                        self.end_canvas_motion();
                        self.tabs[i].reported_stall = false;
                        if let Some(page) = self.tabs[i].page.as_mut() {
                            page.recheck_input();
                        }
                    }
                    self.select(i);
                }
                return;
            }
            Command::Exit if self.on_canvas() => return self.set_canvas(false),
            _ if self.on_canvas() => self.set_canvas(false),
            _ => {}
        }
        let current = self.current().id;
        let space = self.current().space;
        let selected = Slot(current);
        match command {
            Command::Main(enabled) => {
                let bounds = self.split_bounds();
                if let Some(tree) = self.splits.get_mut(&space) {
                    if enabled {
                        tree.arrange_main(selected);
                        tree.promote(selected, bounds);
                    } else {
                        tree.freeze(bounds);
                    }
                } else {
                    // Picking a layout alone must not wake background tabs.
                    self.pending_main_split = enabled.then_some(space);
                    self.set_panel(Panel::Split);
                    return;
                }
            }
            Command::Fill => {
                let count = self.split_tree().map_or(1, Node::count);
                let ids: Vec<_> = self
                    .split_candidates()
                    .into_iter()
                    .take(MAX.saturating_sub(count))
                    .map(|i| self.tabs[i].id)
                    .collect();
                if ids.is_empty() {
                    return;
                }
                let main = self.main_split();
                for id in ids {
                    if !self.insert_pane(Slot(id)) {
                        break;
                    }
                }
                if !main {
                    if let Some(tree) = self.splits.get_mut(&space) {
                        tree.grid();
                    }
                }
            }
            Command::Direction(axis) => {
                self.split_axis = axis;
                return;
            }
            Command::Add(id) => {
                if self.split_tree().is_some_and(|tree| tree.count() >= MAX) {
                    self.notice(format!("This split already has {MAX} panes."));
                    return;
                }
                let i = if let Some(id) = id {
                    let Some(candidate) = self
                        .split_candidates()
                        .into_iter()
                        .find(|&i| self.tabs[i].id == id)
                    else {
                        self.notice("Choose a tab that is not already in this split.");
                        return;
                    };
                    candidate
                } else {
                    self.tabs.push(Tab {
                        space,
                        group: self.current().group.clone(),
                        ..Tab::home()
                    });
                    self.tabs.len() - 1
                };
                let keep_main = id.is_some() && self.main_split() && !self.home();
                if !self.insert_pane(Slot(self.tabs[i].id)) {
                    if id.is_none() {
                        self.tabs.pop();
                    }
                    return;
                }
                if !keep_main {
                    self.select(i);
                    return;
                }
            }
            Command::OpenSet(id) | Command::FocusPlay(id) => {
                let Some(index) = self.rail_index(id) else {
                    return;
                };
                let play = matches!(command, Command::FocusPlay(_));
                let Some(tree) = self.split_sets().find(|tree| tree.contains(Slot(id))) else {
                    return;
                };
                if play && !tree.contains(Pane::Play) {
                    return;
                }
                if !tree.contains(selected) {
                    self.select_restored(index);
                } else if !play {
                    self.set_panel(Panel::Split);
                    return;
                }
                if play
                    && self
                        .split_tree()
                        .is_some_and(|tree| tree.contains(Pane::Play))
                {
                    self.promote_pane(Pane::Play);
                    self.set_panel(Panel::Page);
                    self.focus_play_pane();
                }
                return;
            }
            Command::Focus(id) => {
                if self
                    .split_tree()
                    .is_some_and(|tree| tree.contains(Slot(id)))
                {
                    if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                        self.select(i);
                    }
                }
                return;
            }
            Command::Remove(p) => {
                let Some(tree) = self.split_tree() else {
                    return;
                };
                if !tree.contains(p) {
                    return;
                }
                let rest = tree.remap(&|v| (v != p).then_some(v));
                let next = rest.as_ref().and_then(Node::first_tab);
                if let Some(rest) = rest.filter(|tree| tree.count() > 1) {
                    self.splits.insert(space, rest);
                } else {
                    self.splits.remove(&space);
                }
                if p == selected {
                    if let Some(i) = self.tabs.iter().position(|t| Some(t.id) == next) {
                        self.select(i);
                        return;
                    }
                }
            }
            Command::Exit => {
                self.splits.remove(&space);
                self.split_axis = Axis::Across;
                self.pending_main_split = None;
            }
            arrangement => {
                let Some(tree) = self.splits.get_mut(&space) else {
                    return;
                };
                match arrangement {
                    Command::Rotate => tree.rotate(),
                    Command::Balance => tree.balance(),
                    Command::Grid => tree.grid(),
                    Command::Swap => tree.swap(),
                    _ => return,
                }
            }
        }
        self.set_panel(Panel::Page);
        self.restore_visible_panes();
        self.layout();
    }
    pub fn divider_input(&mut self, msg: u32, x: i32, y: i32) -> bool {
        if self.drag.is_none()
            && (self.panel != Panel::Page
                || !matches!(msg, WM_LBUTTONDOWN | WM_MOUSEMOVE)
                || !self.splitting())
        {
            return false;
        }
        let bar = if let Some(drag) = self.drag {
            drag.bar
        } else if let Some(bar) = self.split_plan().and_then(|p| p.hit(x, y)) {
            bar
        } else {
            return false;
        };
        unsafe {
            let cursor = if bar.axis == Axis::Across {
                IDC_SIZEWE
            } else {
                IDC_SIZENS
            };
            SetCursor(LoadCursorW(None, cursor).ok());
            if msg == WM_LBUTTONDOWN {
                self.pressed = None;
                self.drag = Some(bar.grab(x, y));
                let _ = SetCapture(self.hwnd);
            }
            if let Some(drag) = self
                .drag
                .filter(|_| matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP))
            {
                let space = self.current().space;
                if let Some(tree) = self.splits.get_mut(&space) {
                    tree.set_ratio(drag.bar.key, drag.ratio(x, y));
                    self.layout();
                }
                if msg == WM_LBUTTONUP {
                    self.drag = None;
                    let _ = ReleaseCapture();
                    post(self.hwnd, Event::SplitChanged);
                }
            }
        }
        true
    }
}
