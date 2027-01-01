//! Canvas divider input. Resize only persists on button-up. The regular
//! split tree and any in-progress text edit stay untouched.
use super::*;
use crate::runtime::WM_MOUSELEAVE;
use sable_core::canvas::Sizes;

#[derive(Clone, Copy)]
pub(super) struct Resize {
    pub(super) start: Strip,
    pub(super) draft: Sizes,
    saved: Sizes,
    grip: Grip,
    x: i32,
    y: i32,
    moved: bool,
    reset: bool,
}

impl Ribbon {
    pub(crate) fn highlighted_grip(&self, x: i32) -> bool {
        let grip = self.resize.map(|press| press.grip).or(self.grip_hover);
        grip.is_some() && !self.panning() && self.strip.divider(self.anchor, x) == grip
    }
    pub(crate) fn resizing_label(&self) -> Option<String> {
        let press = self.resize?;
        if press.grip == Grip::Middle {
            let left = (self.strip.left() * 100 + self.strip.card) / (2 * self.strip.card);
            Some(format!("{left}%  /  {}%", 100 - left))
        } else {
            Some(format!("Edge {}%", self.strip.preview_percent()))
        }
    }
}

impl App {
    fn canvas_grip(&self, x: i32, y: i32) -> Option<(Grip, i32)> {
        if self.canvas.panning()
            || self.canvas_start()
            || !(self.header() + split::CAPTION..self.h - DOCK).contains(&y)
        {
            return None;
        }
        self.canvas.strip.grip_at(self.canvas.anchor, x)
    }
    pub(crate) fn divider_hint(&self, lp: LPARAM) -> Option<RECT> {
        if self.panel != Panel::Page || !self.on_canvas() || self.canvas.moving() {
            return None;
        }
        let (x, y) = self.canvas_pointer(lp);
        let (_, left) = self.canvas_grip(x, y)?;
        let top = self.header() + split::CAPTION;
        Some(bx(left, top, self.canvas.strip.gap, self.h - DOCK - top).pixels(self.scale))
    }

    pub(super) fn canvas_resize_input(&mut self, msg: u32, x: i32, y: i32) -> bool {
        if !matches!(
            msg,
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE
        ) {
            return false;
        }
        if self.canvas.resizing() {
            if msg == WM_MOUSEMOVE || msg == WM_LBUTTONUP {
                self.update_canvas_resize(x, y, msg == WM_LBUTTONUP);
            }
            return true;
        }
        let over = (msg != WM_MOUSELEAVE)
            .then(|| self.canvas_grip(x, y))
            .flatten()
            .map(|(grip, _)| grip);
        if self.canvas.grip_hover != over {
            self.canvas.grip_hover = over;
            self.refresh_chrome();
        }
        let Some(grip) = over else {
            if msg == WM_LBUTTONDOWN {
                self.canvas.grip_click = None;
            }
            return false;
        };
        unsafe {
            let _ = SetCursor(LoadCursorW(None, IDC_SIZEWE).ok());
        }
        if msg != WM_LBUTTONDOWN {
            // Let the common mouse tracker request WM_MOUSELEAVE as the
            // pointer crosses into a native child browser surface.
            return false;
        }
        let Some(space) = self.canvas.space else {
            return false;
        };
        let saved = self
            .canvas_views
            .get(&space)
            .map(|v| v.sizes)
            .unwrap_or_default();
        let reset = self
            .canvas
            .grip_click
            .take()
            .is_some_and(|(time, prev, sx, sy)| {
                prev == grip
                    && (x - sx).abs() <= 4
                    && (y - sy).abs() <= 4
                    && time.elapsed().as_millis() <= unsafe { GetDoubleClickTime() } as u128
            });
        self.hover = None;
        self.pressed = None;
        self.canvas.resize = Some(Resize {
            start: self.canvas.strip,
            saved,
            draft: saved,
            grip,
            x,
            y,
            moved: false,
            reset,
        });
        unsafe {
            let _ = SetCapture(self.hwnd);
        }
        self.update_canvas_resize(x, y, false);
        true
    }

    fn update_canvas_resize(&mut self, x: i32, y: i32, finish: bool) {
        let Some(mut press) = self.canvas.resize else {
            return;
        };
        unsafe {
            let _ = SetCursor(LoadCursorW(None, IDC_SIZEWE).ok());
        }
        let dx = x - press.x;
        press.moved |= dx.abs() >= 2;
        press.draft = if press.reset {
            press.saved.reset(press.grip, press.start.slots == 2)
        } else if press.moved {
            press.saved.dragged(press.start, press.grip, dx)
        } else {
            press.saved
        };
        let strip = Strip::sized(
            press.start.width,
            press.start.count,
            self.canvas.pair,
            press.draft,
        );
        let changed = self.canvas.strip != strip;
        if finish {
            self.canvas.release(self.hwnd);
            if !press.reset && !press.moved && (press.y - y).abs() <= 4 {
                self.canvas.grip_click = Some((Instant::now(), press.grip, x, y));
            }
            if press.saved != press.draft {
                if let Some(view) = self
                    .canvas
                    .space
                    .and_then(|s| self.canvas_views.get_mut(&s))
                {
                    view.sizes = press.draft;
                    post(self.hwnd, Event::SplitChanged);
                }
            }
        } else {
            self.canvas.resize = Some(press);
        }
        self.canvas.strip = strip;
        if finish {
            self.canvas.grip_hover = self.canvas_grip(x, y).map(|(grip, _)| grip);
        }
        if changed {
            self.move_cards();
        } else if finish || !press.moved {
            self.refresh_chrome();
        }
    }
}
