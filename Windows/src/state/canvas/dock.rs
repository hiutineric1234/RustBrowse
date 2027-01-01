//! Drag the bottom label to move a whole pane. Unlike dragging a single tab,
//! this never dissolves its stack, changes the selected page or follows a URL.
use super::*;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(super) struct DockPress {
    id: u64,
    source: usize,
    start: (i32, i32),
    moved: bool,
    x: i32,
    step: i32,
    first: usize,
    shown: usize,
    edge: Option<usize>,
    scroll: i32,
}

impl DockPress {
    fn track(&mut self, x: i32, y: i32, height: i32, count: usize) {
        self.moved |= (x - self.start.0).abs().max((y - self.start.1).abs()) >= 7;
        let right = self.x + self.step * self.shown as i32;
        self.scroll = 0;
        self.edge = None;
        if !self.moved
            || !(height - DOCK - 12..height).contains(&y)
            || !(self.x - 42..right + 42).contains(&x)
        {
            return;
        }
        if x < self.x && self.first > 0 {
            self.scroll = -1;
        }
        if x >= right && self.first + self.shown < count {
            self.scroll = 1;
        }
        let slot = (x - self.x)
            .div_euclid(self.step)
            .clamp(0, self.shown as i32 - 1);
        let index = self.first + slot as usize;
        let local = x - self.x - slot * self.step;
        let after = strip::drop_after(local, self.step, index > self.source);
        self.edge = Some(index + usize::from(after));
    }
}

impl Ribbon {
    pub(crate) fn dock_first(&self, default: usize) -> usize {
        self.dock.map_or(default, |d| d.first)
    }
    pub(crate) fn dock_drop(&self) -> Option<(u64, usize, Option<usize>, i32)> {
        self.dock
            .filter(|d| d.moved)
            .map(|d| (d.id, d.source, d.edge, d.scroll))
    }
}

impl App {
    pub(super) fn dock_input(&mut self, msg: u32, x: i32, y: i32, hit: Option<&Action>) -> bool {
        if let Some(mut d) = self.canvas.dock {
            if !matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP) {
                return true;
            }
            let previous = (d.moved, d.edge, d.scroll);
            d.track(x, y, self.h, self.canvas.ids.len());
            if msg == WM_MOUSEMOVE {
                self.canvas.dock = Some(d);
                unsafe {
                    let cursor = if !d.moved {
                        IDC_HAND
                    } else if d.edge.is_some() {
                        IDC_SIZEWE
                    } else {
                        IDC_NO
                    };
                    let _ = SetCursor(LoadCursorW(None, cursor).ok());
                    if d.scroll != previous.2 {
                        if d.scroll == 0 {
                            let _ = KillTimer(Some(self.hwnd), TIMER);
                        } else {
                            SetTimer(Some(self.hwnd), TIMER, 320, None);
                        }
                    }
                }
                if previous != (d.moved, d.edge, d.scroll) {
                    self.refresh_chrome();
                }
            } else {
                self.canvas.release(self.hwnd);
                self.hover = None;
                self.pressed = None;
                self.refresh_chrome();
                if !d.moved {
                    let go = Action::Split(C::Focus(d.id));
                    if hit == Some(&go) {
                        post(self.hwnd, Event::Action(go));
                    }
                } else if let Some(edge) = d.edge {
                    if edge != d.source && edge != d.source + 1 {
                        let before = self.canvas.ids.get(edge).copied();
                        post(
                            self.hwnd,
                            Event::Action(Action::Stack(StackCommand::Reorder(d.id, before))),
                        );
                    }
                }
            }
            return true;
        }
        if msg != WM_LBUTTONDOWN
            || y < self.h - DOCK
            || self.canvas.ids.len() < 2
            || self.canvas.drag.is_some()
            || self.canvas.resizing()
            || self.canvas.pressing_tab()
        {
            return false;
        }
        let Some(Action::Split(C::Focus(id))) = hit else {
            return false;
        };
        let Some(source) = self.canvas.index(*id) else {
            return false;
        };
        // Use the actual painted label bounds. DPI, narrow windows, paired
        // mode and the optional pan arrows all change the available width.
        let mut slots = self.hits.iter().filter_map(|(r, a)| match a {
            Action::Split(C::Focus(f)) if r.y >= self.h - DOCK => Some((r, *f)),
            _ => None,
        });
        let Some((rect, first_id)) = slots.next() else {
            return false;
        };
        let Some(first) = self.canvas.index(first_id) else {
            return false;
        };
        let d = DockPress {
            id: *id,
            source,
            start: (x, y),
            moved: false,
            x: rect.x,
            step: rect.w.max(1),
            first,
            shown: slots.count() + 1,
            edge: None,
            scroll: 0,
        };
        if self.canvas.panning() {
            self.end_canvas_motion();
        }
        self.hints.hide();
        self.pressed = None;
        self.canvas.dock = Some(d);
        unsafe {
            let _ = SetCapture(self.hwnd);
        }
        true
    }

    pub(super) fn dock_frame(&mut self) {
        let Some(d) = self.canvas.dock.as_mut() else {
            return;
        };
        if d.scroll == 0 {
            return;
        }
        let max = self.canvas.ids.len().saturating_sub(d.shown);
        d.first = (d.first as i32 + d.scroll).clamp(0, max as i32) as usize;
        d.edge = Some(if d.scroll < 0 {
            d.first
        } else {
            d.first + d.shown
        });
        if d.scroll < 0 && d.first == 0 || d.scroll > 0 && d.first == max {
            d.scroll = 0;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER);
            }
        }
        self.refresh_chrome();
    }

    pub(super) fn reorder_pane(&mut self, id: u64, before: Option<u64>) {
        let mut order = self.canvas.ids.clone();
        let Some(at) = self.canvas.index(id) else {
            return;
        };
        let pos = match before {
            Some(dest) => match self.canvas.index(dest) {
                Some(i) => i,
                None => return,
            },
            None => order.len(),
        };
        if pos == at || pos == at + 1 {
            return;
        }
        order.remove(at);
        order.insert(pos - usize::from(at < pos), id);
        let current = self.current().id;
        let space = self.current().space;
        arrange(&mut self.tabs, space, &self.stacks, &order);
        self.sel = self
            .tabs
            .iter()
            .position(|t| t.id == current)
            .unwrap_or(self.sel);
        self.layout();
        self.restore_visible_panes();
        self.refresh();
    }
}

// Only reorder the slots belonging to this space. A sidebar move may have
// interleaved members of a stack with tabs belonging to another desktop.
fn arrange(tabs: &mut [Tab], space: u32, stacks: &Stacks, order: &[u64]) {
    let ranks = stacks.ranks(order);
    let slots: Vec<_> = tabs
        .iter()
        .enumerate()
        .filter_map(|(i, t)| (t.space == space && ranks.contains_key(&t.id)).then_some(i))
        .collect();
    let mut ids: Vec<_> = slots.iter().map(|&i| tabs[i].id).collect();
    ids.sort_by_key(|id| ranks[id]);
    let mut index: HashMap<_, _> = slots.iter().map(|&i| (tabs[i].id, i)).collect();
    for (i, id) in slots.into_iter().zip(ids) {
        let old = index[&id];
        if old != i {
            index.insert(tabs[i].id, old);
            tabs.swap(old, i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_of_a_title_selects_the_same_destination_from_both_directions() {
        for step in [44, 95, 108, 127, 195, 244] {
            for source in 0..5 {
                let mut d = DockPress {
                    id: 1,
                    source,
                    start: (0, 0),
                    moved: true,
                    x: 100,
                    step,
                    first: 0,
                    shown: 5,
                    edge: None,
                    scroll: 0,
                };
                for slot in 0..5 {
                    for offset in [step / 3, step / 2, 2 * step / 3] {
                        d.track(100 + slot as i32 * step + offset, 778, 800, 5);
                        let edge = d.edge.unwrap();
                        assert_eq!(edge - usize::from(edge > source), slot);
                    }
                }
            }
            assert!(!strip::drop_after(2, step, true));
            assert!(strip::drop_after(step - 2, step, false));
        }
    }

    #[test]
    fn moving_whole_panes_preserves_hidden_members_history_and_other_spaces() {
        let mut tabs: Vec<_> = (1..=7)
            .map(|id| Tab {
                id,
                space: u32::from(id == 2 || id == 6),
                ..Tab::home()
            })
            .collect();
        let mut s = Stacks::default();
        s.attach(0, 1, 5, true);
        s.attach(0, 3, 7, true);
        s.remember_forward(1, 5);
        s.sync(&tabs, 4);
        arrange(&mut tabs, 0, &s, &[3, 4, 5]);
        assert_eq!(
            tabs.iter().map(|t| t.id).collect::<Vec<_>>(),
            [3, 2, 7, 4, 1, 6, 5]
        );
        assert_eq!(s.faces(&tabs, 0), [3, 4, 5]);
        assert_eq!(s.continuation(1), Some(5));
        assert_eq!(s.parent(7), Some(3));
        arrange(&mut tabs, 0, &s, &[5, 3, 4]);
        assert_eq!(s.faces(&tabs, 0), [5, 3, 4]);
        assert_eq!(s.faces(&tabs, 1), [2, 6]);
    }

    #[test]
    fn dock_has_a_click_threshold_cancel_band_and_bounded_scroll() {
        let mut d = DockPress {
            id: 1,
            source: 2,
            start: (162, 778),
            moved: false,
            x: 100,
            step: 120,
            first: 2,
            shown: 3,
            edge: None,
            scroll: 0,
        };
        d.track(157, 776, 800, 9);
        assert!(!d.moved);
        d.track(70, 778, 800, 9);
        assert_eq!((d.edge, d.scroll), (Some(2), -1));
        d.track(370, 778, 800, 9);
        assert_eq!((d.edge, d.scroll), (Some(4), 0));
        d.track(468, 778, 800, 9);
        assert_eq!((d.edge, d.scroll), (Some(5), 1));
        d.track(430, 430, 800, 9);
        assert_eq!((d.edge, d.scroll), (None, 0));
        d.track(775, 778, 800, 9);
        assert_eq!(d.edge, None);
    }
}
