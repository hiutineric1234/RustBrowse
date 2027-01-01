//! Each space owns its view choice, widths and reference tabs.
//! Gesture state, timing and renderer handles stay transient.
use super::*;
mod dock;
mod guards;
mod resize;
mod stack;
mod strip;
mod target;
mod video;
mod views;
use crate::paint::ToPixels;
use sable_core::canvas::{decay, Grip, Strip};
use split::{Command as C, Pane, Plan};
pub(crate) use stack::Stacks;
pub(crate) use strip::{DropTarget, StackCommand};
pub(crate) use video::VideoCommand;
pub(super) use views::{restore_views, save_views};

pub(crate) const TIMER: usize = 5;
pub(crate) const DOCK: i32 = 56;

#[derive(Clone, Copy)]
struct Press {
    x: i32,
    start: i32,
    id: u64,
    moved: bool,
    at: Instant,
}

#[derive(Default)]
pub(crate) struct Ribbon {
    space: Option<u32>,
    original: Option<u64>,
    pub ids: Vec<u64>,
    pub anchor: usize,
    pub strip: Strip,
    pub pair: bool,
    pub offset: i32,
    pub(super) feedback: Option<(u64, String, Instant)>,
    selection: Option<u64>,
    focus_after_slide: std::cell::Cell<Option<u64>>,
    slide: Option<(Instant, i32)>,
    drag: Option<Press>,
    dock: Option<dock::DockPress>,
    guards: guards::Guards,
    tab_press: Option<strip::TabPress>,
    resize: Option<resize::Resize>,
    grip_hover: Option<Grip>,
    grip_click: Option<(Instant, Grip, i32, i32)>,
    wheel: i32,
    wheel_at: Option<Instant>,
}
impl Ribbon {
    pub fn moving(&self) -> bool {
        self.slide.is_some() || self.dragging_controls()
    }
    pub(crate) fn dragging_controls(&self) -> bool {
        self.drag.is_some() || self.resizing() || self.pressing_tab()
    }
    pub fn panning(&self) -> bool {
        self.slide.is_some() || self.drag.is_some()
    }
    pub fn resizing(&self) -> bool {
        self.resize.is_some()
    }
    pub fn index(&self, id: u64) -> Option<usize> {
        self.ids.iter().position(|p| *p == id)
    }
    fn stop(&mut self, hwnd: HWND) {
        if self.slide.take().is_some() {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER);
            }
        }
    }
    fn release(&mut self, hwnd: HWND) {
        let resize = self.resize.take();
        if let Some(press) = resize {
            self.strip = press.start;
        }
        let tab = self.tab_press.take();
        let dock = self.dock.take();
        if dock.is_some() {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER);
            }
        }
        if self.drag.take().is_some() || resize.is_some() || tab.is_some() || dock.is_some() {
            unsafe {
                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
            }
        }
    }
    fn reset(&mut self, hwnd: HWND) {
        self.stop(hwnd);
        self.release(hwnd);
        *self = Self::default();
    }
    fn resting_anchor(&self, selected: usize) -> usize {
        if self.ids.len() <= self.strip.slots {
            0
        } else if self.ids.len() == self.strip.slots + 1 {
            selected.min(1)
        } else {
            selected
        }
    }
    fn begin(&mut self, hwnd: HWND, from: i32, enabled: bool) {
        self.stop(hwnd);
        self.offset = 0;
        if enabled && from != 0 && unsafe { SetTimer(Some(hwnd), TIMER, 10, None) } != 0 {
            self.offset = from.clamp(-self.strip.pitch() * 2, self.strip.pitch() * 2);
            self.slide = Some((Instant::now(), self.offset));
        }
    }
    pub fn full(&self, id: u64) -> bool {
        (0..self.strip.slots)
            .any(|n| self.ids.get(self.strip.at(self.anchor, n as i32)) == Some(&id))
    }
    pub fn plan(&self, top: i32, h: i32, settled: bool) -> Plan {
        let mut layout = Plan::default();
        for item in self
            .strip
            .cards(self.anchor, if settled { 0 } else { self.offset })
        {
            let r = bx(item.x, top, item.width, (h - top - DOCK).max(1));
            layout.panes.push((Pane::Tab(self.ids[item.index]), r));
        }
        layout
    }
}

impl App {
    #[cfg(debug_assertions)]
    pub(crate) fn seed_preview(&mut self, origin: &str) {
        let space = self.current().space;
        let titles = [
            "Golden hour",
            "East wind",
            "Tide chart",
            "Coast path",
            "Moonrise",
            "Ferry times",
            "Harbour light",
            "Harbour skyline",
        ];
        self.tabs = titles
            .iter()
            .enumerate()
            .map(|(i, title)| Tab {
                space,
                title: title.to_string(),
                url: format!("{origin}pane-{}", i + 1),
                engine_choice: Some(Engine::Chromium),
                ..Tab::home()
            })
            .collect();
        self.sel = 0;
        let first = self.current().id;
        let mut tree = split::Node::Leaf(Pane::Tab(first));
        for tab in self.tabs.iter().take(split::MAX).skip(1) {
            assert!(tree.split(Pane::Tab(first), Pane::Tab(tab.id), split::Axis::Across));
        }
        tree.grid();
        self.splits.insert(space, tree);
        self.canvas.space = Some(space);
        self.canvas.original = Some(first);
    }
    pub(crate) fn on_canvas(&self) -> bool {
        self.canvas.space.is_some_and(|space| {
            self.tabs
                .get(self.sel)
                .is_some_and(|current| current.space == space)
        }) && self.fullscreen.is_none()
            && self.player.is_none()
            && self.panel.shows_page()
            && !self.current().held_for_game
            && self.current().parked.is_none()
    }
    fn canvas_motion(&self) -> bool {
        self.active
            && !self.minimized
            && self.panel == Panel::Page
            && self.windual.motion()
            && !self.colors.high()
    }
    pub(super) fn set_canvas(&mut self, enable: bool) {
        if enable
            && (self.player.is_some()
                || self.game.paired
                || self.current().parked.is_some()
                || self.current().held_for_game)
        {
            self.notice("Release Play before using Canvas.");
            return;
        }
        if enable && self.on_canvas() {
            self.set_panel(Panel::Page);
            return;
        }
        let space = self.current().space;
        let original = self.canvas.original;
        let source = self.split_tree().map(|_| self.current().id);
        let view = self.canvas_views.entry(space).or_default();
        view.enabled = enable;
        view.original = source.filter(|_| enable);
        let restored = *view;
        self.canvas.reset(self.hwnd);
        self.peek_rail = false;
        self.finish_indicator();
        if enable {
            self.canvas.space = Some(space);
            self.canvas.original = restored.original;
            self.canvas.pair = restored.pair;
        } else if let Some(id) = original {
            // Return to the previous arrangement even from a non-member tab.
            if self
                .split_tree()
                .is_none_or(|tree| !tree.contains(Pane::Tab(id)))
            {
                if let Some(i) = self.tabs.iter().position(|t| {
                    t.id == id
                        && t.space == self.current().space
                        && t.parked.is_none()
                        && !t.held_for_game
                }) {
                    self.select_restored(i);
                    return;
                }
            }
        }
        self.set_panel(Panel::Page);
        self.restore_visible_panes();
        self.focus_web();
    }
    pub(super) fn reconcile_canvas(&mut self) {
        self.stacks.sync(&self.tabs, self.sel);
        let space = self.current().space;
        if self.game.paired || self.current().parked.is_some() || self.current().held_for_game {
            self.canvas.reset(self.hwnd);
            return;
        }
        if self.canvas.space != Some(space) {
            if self.canvas.space.is_some() {
                self.canvas.reset(self.hwnd);
            }
            if self.player.is_some() {
                return;
            }
            let view =
                self.canvas_views
                    .get(&space)
                    .copied()
                    .unwrap_or_else(|| session::CanvasView {
                        enabled: self.canvas_default && self.split_tree().is_none(),
                        ..Default::default()
                    });
            if !view.enabled {
                return;
            }
            self.canvas_views.insert(space, view);
            self.canvas.space = Some(space);
            self.canvas.pair = view.pair;
            self.canvas.original = view.original;
        }
        let enabled = self.canvas_motion();
        let visible = self.on_canvas();
        let current = self.current().id;
        let r = &mut self.canvas;
        if !visible || !enabled {
            r.stop(self.hwnd);
            r.offset = 0;
            if !visible || self.minimized || self.panel != Panel::Page {
                r.release(self.hwnd);
                r.grip_hover = None;
                r.grip_click = None;
            }
            if !visible {
                return;
            }
        }
        let ids = self.stacks.faces(&self.tabs, space);
        if (r.resize.is_some() || r.pressing_tab())
            && (self.w != r.strip.width || ids != r.ids || r.selection != Some(current))
        {
            r.release(self.hwnd);
        }
        let sizes = r
            .resize
            .map(|s| s.draft)
            .or_else(|| self.canvas_views.get(&space).map(|v| v.sizes))
            .unwrap_or_default();
        let strip = Strip::sized(self.w, ids.len(), r.pair, sizes);
        let selected = ids.iter().position(|&id| id == current).unwrap_or(0);
        if r.ids != ids || r.strip != strip || r.selection.is_none() {
            // A one/two-page toggle changes each web viewport just once.
            // Animate position only, starting at the selected page's old edge.
            let toggle = r.ids == ids
                && r.strip.width == strip.width
                && r.strip.slots != strip.slots
                && r.selection == Some(current)
                && strip.count > strip.slots + 1;
            let old_left = if toggle {
                r.strip
                    .cards(r.anchor, r.offset)
                    .into_iter()
                    .find(|c| c.index == selected)
                    .map(|c| c.x)
            } else {
                None
            };
            r.stop(self.hwnd);
            r.release(self.hwnd);
            r.offset = 0;
            // A narrow window temporarily hides the second page. Retain the
            // left tab so widening it or reopening selects the same pair.
            let previous = if strip.slots == 2 && r.strip.slots < 2 {
                self.canvas_views
                    .get(&space)
                    .and_then(|v| v.left)
                    .or_else(|| r.ids.get(r.anchor).copied())
            } else {
                r.ids.get(r.anchor).copied()
            };
            r.grip_hover = None;
            r.grip_click = None;
            r.ids = ids;
            r.strip = strip;
            let keep = previous
                .and_then(|id| {
                    r.index(id)
                        .or_else(|| r.ids.iter().position(|&face| self.stacks.same(id, face)))
                })
                .filter(|&i| {
                    strip.count > strip.slots + 1 || i <= r.ids.len().saturating_sub(strip.slots)
                });
            r.anchor =
                keep.map_or_else(|| r.resting_anchor(selected), |a| strip.follow(a, selected));
            if let Some(left) = old_left {
                if let Some(now) = strip
                    .cards(r.anchor, 0)
                    .into_iter()
                    .find(|c| c.index == selected)
                {
                    r.begin(self.hwnd, left - now.x, enabled);
                }
            }
        } else if r.selection != Some(current) {
            let next = strip.follow(r.anchor, selected);
            if next != r.anchor {
                let by = if strip.count == strip.slots + 1 {
                    next as i32 - r.anchor as i32
                } else {
                    strip.distance(r.anchor, next)
                };
                let from = if by.abs() == 1 {
                    let travel = if strip.count == strip.slots + 1 {
                        strip.short_travel()
                    } else {
                        strip.pitch()
                    };
                    r.offset + by * travel
                } else {
                    0
                };
                r.anchor = next;
                r.begin(self.hwnd, from, enabled);
            }
        }
        r.selection = Some(current);
        if strip.slots == 2 {
            if let Some(view) = self.canvas_views.get_mut(&space) {
                view.left = r.ids.get(r.anchor).copied();
            }
        }
    }
    pub(super) fn set_spread(&mut self, pair: bool) {
        if !self.on_canvas() {
            return;
        }
        self.canvas.pair = pair;
        let space = self.current().space;
        if let Some(view) = self.canvas_views.get_mut(&space) {
            view.pair = pair;
            if !pair {
                view.left = None;
            }
        }
        self.set_panel(Panel::Page);
        self.restore_visible_panes();
        self.focus_web();
    }
    pub(in crate::state) fn travel_canvas(&mut self, forward: bool, pan: bool) {
        if !self.on_canvas() || self.canvas.ids.len() < 2 {
            return;
        }
        let r = &self.canvas;
        let Some(at) = r.index(self.current().id) else {
            return;
        };
        let s = r.strip;
        let target = if pan && s.count > s.slots {
            if s.count == s.slots + 1 {
                if r.anchor == 0 {
                    s.count - 1
                } else {
                    0
                }
            } else if forward {
                s.at(r.anchor, s.slots as i32)
            } else {
                s.at(r.anchor, -1)
            }
        } else {
            s.at(at, if forward { 1 } else { -1 })
        };
        let id = r.ids[target];
        if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
            self.select(i);
        }
    }
    pub(crate) fn scroll_canvas(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
        if self.canvas.resizing() || self.canvas.pressing_tab() {
            return true;
        }
        if !self.on_canvas() || self.panel != Panel::Page {
            return false;
        }
        let mut pt = POINT {
            x: lp.0 as i16 as i32,
            y: (lp.0 >> 16) as i16 as i32,
        };
        unsafe {
            let _ = ScreenToClient(self.hwnd, &mut pt);
        }
        let y = (pt.y as f32 / self.scale) as i32;
        let x = (pt.x as f32 / self.scale) as i32;
        let over_tab = (self.header()..self.header() + split::CAPTION).contains(&y)
            && self.stacks.count(self.current().id) > 1
            && self.canvas_pane_at(x) == Some(self.current().id);
        if msg != WM_MOUSEHWHEEL
            && !(self.header()..self.header() + split::CAPTION).contains(&y)
            && y < self.h - DOCK
        {
            return false;
        }
        let mut delta = (wp.0 >> 16) as i16 as i32;
        if msg != WM_MOUSEHWHEEL {
            delta = -delta;
        }
        let r = &mut self.canvas;
        if r.wheel_at.is_none_or(|at| at.elapsed().as_millis() > 240)
            || delta.signum() != r.wheel.signum()
        {
            r.wheel = 0
        }
        r.wheel_at = Some(Instant::now());
        r.wheel += delta;
        if r.wheel.abs() >= 120 {
            let forward = r.wheel > 0;
            r.wheel = 0;
            let action = if over_tab {
                Action::Stack(StackCommand::Step(self.current().id, forward))
            } else {
                Action::Split(C::Pan(forward))
            };
            post(self.hwnd, Event::Action(action));
        }
        true
    }
    pub(in crate::state) fn wait_for_canvas_focus(&self) -> bool {
        if self.on_canvas() && self.canvas.moving() {
            self.canvas.focus_after_slide.set(Some(self.current().id));
            true
        } else {
            self.canvas.focus_after_slide.set(None);
            false
        }
    }
    pub(in crate::state) fn finish_canvas_focus(&self) {
        if self.canvas.moving() {
            return;
        }
        if let Some(id) = self.canvas.focus_after_slide.take() {
            if self.on_canvas()
                && self.current().id == id
                && !self.minimized
                && self.active
                && self.panel == Panel::Page
                && unsafe { GetFocus() } != self.edit
                && self
                    .current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.visible && !p.owns_focus())
            {
                self.focus_web();
            }
        }
    }
    fn move_cards(&mut self) {
        let layout = self.canvas.plan(self.header(), self.h, false);
        let current = self.current().id;
        let mut guards = Vec::new();
        for tab in &mut self.tabs {
            let rect = layout.content(tab.id);
            // Never touch an unrelated hidden renderer during a transition.
            if rect.is_none() && tab.hidden.is_some() {
                continue;
            }
            let shown = rect.is_some();
            if shown {
                tab.hidden = None
            } else if tab.live() {
                tab.hidden = Some(Instant::now())
            }
            let bounds = rect.map(|a| a.pixels(self.scale)).unwrap_or_default();
            if let Some(page) = tab.page.as_mut() {
                if shown && page.visible {
                    page.move_card(bounds);
                } else if shown != page.visible {
                    page.position(bounds, shown, self.prefs.saver);
                }
            }
            if let Some(view) = tab.servo.as_mut() {
                view.position(bounds, shown);
            }
            if shown && tab.id != current && tab.needs_canvas_guard() {
                guards.push(bounds);
            }
        }
        self.place_canvas_guards(&guards);
        self.finish_canvas_focus();
        self.refresh_chrome();
    }
    pub(crate) fn canvas_frame(&mut self) {
        if self.canvas.dock.is_some() {
            self.dock_frame();
            return;
        }
        let Some((start, from)) = self.canvas.slide else {
            return;
        };
        if !self.on_canvas() || self.minimized {
            self.canvas.stop(self.hwnd);
            self.canvas.offset = 0;
            return;
        }
        let offset = if self.canvas_motion() {
            decay(from, start.elapsed().as_millis().min(240) as u32)
        } else {
            0
        };
        if offset == 0 {
            self.canvas.stop(self.hwnd);
        }
        if self.canvas.offset != offset {
            self.canvas.offset = offset;
            self.move_cards();
        }
    }
    pub(crate) fn cancel_canvas_drag(&mut self) {
        self.canvas.grip_hover = None;
        if self.canvas.dragging_controls() {
            self.pressed = None;
            self.canvas.release(self.hwnd);
            self.canvas.offset = 0;
            if self.on_canvas() && !self.minimized {
                self.move_cards();
            }
        }
    }
    pub(crate) fn end_canvas_motion(&mut self) {
        self.canvas.grip_hover = None;
        self.canvas.grip_click = None;
        if !self.canvas.moving() {
            return;
        }
        self.canvas.stop(self.hwnd);
        self.canvas.release(self.hwnd);
        self.canvas.offset = 0;
        if self.on_canvas() && !self.minimized {
            self.move_cards();
        }
    }
    fn settle_canvas(&mut self) {
        let enabled = self.canvas_motion();
        self.canvas.begin(self.hwnd, self.canvas.offset, enabled);
        if self.canvas.offset == 0 {
            self.move_cards();
        }
    }
    pub(crate) fn canvas_input(&mut self, msg: u32, x: i32, y: i32, hit: Option<&Action>) -> bool {
        if !self.on_canvas() || self.panel != Panel::Page {
            return false;
        }
        if self.dock_input(msg, x, y, hit)
            || self.stack_input(msg, x, y, hit)
            || self.canvas_resize_input(msg, x, y)
        {
            return true;
        }
        if msg == WM_LBUTTONDOWN {
            if self.canvas.ids.len() < 2 {
                return false;
            }
            // Native blank/error pages have no child HWND. Hit the actual
            // card even before the next paint has rebuilt its control list.
            if let Some(id) = self.canvas_body_at(x, y) {
                self.pressed = None;
                post(self.hwnd, Event::CanvasPress(id));
                return true;
            }
            // Keep the title band continuous for swiping. Only the gap
            // between the actual page bodies resizes the corresponding seam.
            let id = match hit {
                Some(Action::Split(C::Focus(id))) if self.canvas.ids.contains(id) => *id,
                None if (self.header()..self.header() + split::CAPTION).contains(&y)
                    || (self.h - DOCK..self.h).contains(&y) =>
                {
                    self.current().id
                }
                _ => return false,
            };
            self.canvas.stop(self.hwnd);
            self.pressed = None;
            self.canvas.drag = Some(Press {
                x,
                start: self.canvas.offset,
                id,
                moved: false,
                at: Instant::now(),
            });
            unsafe {
                let _ = SetCapture(self.hwnd);
            }
            return true;
        }
        let Some(mut press) = self.canvas.drag else {
            return false;
        };
        if !matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP) {
            return false;
        }
        let dx = x - press.x;
        press.moved |= dx.abs() > 6;
        if msg == WM_MOUSEMOVE {
            self.canvas.drag = Some(press);
            unsafe {
                let _ = SetCursor(LoadCursorW(None, IDC_SIZEWE).ok());
            }
            let s = self.canvas.strip;
            if press.moved && s.count > s.slots && self.canvas_motion() {
                let next = if s.count == s.slots + 1 {
                    let d = s.short_travel();
                    if self.canvas.anchor == 0 {
                        (press.start + dx).clamp(-d, 0)
                    } else {
                        (press.start + dx).clamp(0, d)
                    }
                } else {
                    (press.start + dx).clamp(-s.pitch(), s.pitch())
                };
                if next != self.canvas.offset {
                    self.canvas.offset = next;
                    self.move_cards();
                }
            }
            return true;
        }
        self.canvas.release(self.hwnd);
        let threshold = (self.canvas.strip.pitch() / 6).clamp(36, 90);
        let flick = press.at.elapsed().as_millis() < 235 && dx.abs() >= 27;
        let s = self.canvas.strip;
        let toward = dx < 0;
        let valid =
            s.count > s.slots && (s.count != s.slots + 1 || (self.canvas.anchor == 0) == toward);
        if press.moved && valid && (dx.abs() >= threshold || flick) {
            post(self.hwnd, Event::Action(Action::Split(C::Pan(toward))));
        } else {
            self.settle_canvas();
            if !press.moved && hit == Some(&Action::Split(C::Focus(press.id))) {
                post(self.hwnd, Event::Action(Action::Split(C::Focus(press.id))));
            }
        }
        true
    }
}
