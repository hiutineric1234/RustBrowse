//! Protect inactive cards at press time. A release belongs to the gesture
//! that began it, irrespective of the card under its final coordinates.
use super::*;
use windows::Win32::System::SystemServices::{
    MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MK_XBUTTON1, MK_XBUTTON2,
};

const SIDE: u32 = MK_XBUTTON1.0 | MK_XBUTTON2.0;
const BUTTONS: u32 = MK_LBUTTON.0 | MK_RBUTTON.0 | MK_MBUTTON.0 | SIDE;

fn button(msg: u32, flags: WPARAM) -> Option<(u32, bool)> {
    let side = || match (flags.0 >> 16) as u16 {
        XBUTTON1 => Some(MK_XBUTTON1.0),
        XBUTTON2 => Some(MK_XBUTTON2.0),
        _ => None,
    };
    Some(match msg {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => (MK_LBUTTON.0, true),
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => (MK_RBUTTON.0, true),
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => (MK_MBUTTON.0, true),
        WM_XBUTTONDOWN | WM_XBUTTONDBLCLK => (side()?, true),
        WM_LBUTTONUP => (MK_LBUTTON.0, false),
        WM_RBUTTONUP => (MK_RBUTTON.0, false),
        WM_MBUTTONUP => (MK_MBUTTON.0, false),
        WM_XBUTTONUP => (side()?, false),
        WM_MOUSEMOVE | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => (0, false),
        _ => return None,
    })
}

pub(super) fn interrupted(message: u32, flags: WPARAM) -> bool {
    matches!(
        message,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_CANCELMODE | WM_CAPTURECHANGED
    ) || message == WM_MOUSEMOVE && flags.0 as u32 & MK_LBUTTON.0 == 0
}

struct Drag {
    child: HWND,
    ticket: u64,
    left: bool,
}

impl Drag {
    fn current(&self) -> bool {
        try_with_app(|a| {
            a.on_canvas()
                && a.panel == Panel::Page
                && !a.minimized
                && a.current().ticket == self.ticket
                && a.current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.visible && p.host_input)
        })
        .unwrap_or(false)
    }
    // A host-routed child can get a leave before its captured pointer is
    // released. Re-arm OS tracking after the gesture, so real exits still
    // dismiss hover UI and re-entry needs no simulated input.
    unsafe fn finish(self, parent: HWND) {
        if self.left && IsChild(parent, self.child).as_bool() {
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.child,
                ..Default::default()
            };
            let _ = TrackMouseEvent(&mut track);
        }
    }
    unsafe fn keep_target(&self, parent: HWND, msg: &mut MSG) {
        if msg.hwnd == self.child
            || !(msg.hwnd == parent || IsChild(parent, msg.hwnd).as_bool())
            || !IsChild(parent, self.child).as_bool()
            || !IsWindowVisible(self.child).as_bool()
        {
            return;
        }
        let capture = GetCapture();
        if !capture.is_invalid() && capture != self.child {
            return;
        }
        let mut point = client_point(msg.lParam);
        if ClientToScreen(msg.hwnd, &mut point).as_bool()
            && ScreenToClient(self.child, &mut point).as_bool()
        {
            msg.hwnd = self.child;
            msg.lParam = LPARAM((((point.y as u16 as u32) << 16) | point.x as u16 as u32) as isize);
        }
    }
}

fn client_point(lp: LPARAM) -> POINT {
    POINT {
        x: lp.0 as i16 as i32,
        y: (lp.0 >> 16) as i16 as i32,
    }
}

#[derive(Default)]
pub(super) struct Router {
    blocked: u32,
    activation: Option<HWND>,
    drag: Option<Drag>,
}

impl Router {
    unsafe fn track_drag(&mut self, parent: HWND, msg: &mut MSG) -> bool {
        let Some(drag) = self.drag.as_mut() else {
            return false;
        };
        let ended = interrupted(msg.message, msg.wParam);
        if !ended && !matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONUP | WM_MOUSELEAVE) {
            return false;
        }
        if ended || !drag.current() {
            if let Some(d) = self.drag.take() {
                d.finish(parent);
            }
            return false;
        }
        if msg.message == WM_MOUSELEAVE {
            if msg.hwnd == drag.child {
                drag.left = true;
                return true;
            }
            return false;
        }
        drag.keep_target(parent, msg);
        if msg.message == WM_LBUTTONUP {
            if let Some(d) = self.drag.take() {
                d.finish(parent);
            }
        }
        false
    }
    pub(super) unsafe fn route(&mut self, hwnd: HWND, edit: HWND, msg: &mut MSG) -> bool {
        if self.track_drag(hwnd, msg) {
            return true;
        }
        if matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)
            && self.activation.take() == Some(msg.hwnd)
        {
            // Windows may count the consumed activation as the first half
            // of a double click. The document has seen neither half yet.
            msg.message = WM_LBUTTONDOWN;
        }
        let Some((key, down)) = button(msg.message, msg.wParam) else {
            return false;
        };
        let child = msg.hwnd != hwnd && msg.hwnd != edit && IsChild(hwnd, msg.hwnd).as_bool();
        if key != 0 {
            let paired = self.blocked & key != 0;
            self.blocked &= !key;
            if !down {
                return paired && (child || msg.hwnd == hwnd || msg.hwnd == edit);
            }
        }
        if !(child || key & SIDE != 0 && msg.hwnd == hwnd) {
            return false;
        }
        if msg.message == WM_MOUSEMOVE {
            let held = msg.wParam.0 as u32 & BUTTONS;
            if held != 0 {
                return self.blocked & held != 0;
            }
        }
        let mut point = client_point(msg.lParam);
        if !matches!(msg.message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL)
            && !ClientToScreen(msg.hwnd, &mut point).as_bool()
        {
            return false;
        }
        if !ScreenToClient(hwnd, &mut point).as_bool() {
            return false;
        }
        let primary = key == MK_LBUTTON.0;
        let route = try_with_app_mut(|a| {
            // A popup can appear over the destination of a queued page
            // press. Never activate or click through the covered surface.
            if a.popup.as_ref().is_some_and(|p| p.covers(hwnd, point)) {
                return Some((None, true));
            }
            if !a.on_canvas() {
                return if primary {
                    a.child_press(point).map(|event| (Some(event), false))
                } else {
                    None
                };
            }
            // If the host missed its release, the next input may be sent
            // straight to a WebView child. Clear the obsolete host gesture
            // before hit testing or it can bypass the inactive-card guard.
            if a.canvas.dragging_controls() && interrupted(msg.message, msg.wParam) {
                a.cancel_canvas_drag();
            }
            if let Some(id) = a.canvas_body_pixel(point) {
                return Some((primary.then_some(Event::CanvasPress(id)), true));
            }
            if a.panel == Panel::Page {
                if key & SIDE != 0 {
                    let command = if key == MK_XBUTTON1.0 {
                        Action::Back
                    } else {
                        Action::Forward
                    };
                    return Some((Some(Event::Action(command)), true));
                }
                if primary
                    && a.current()
                        .page
                        .as_ref()
                        .is_some_and(|p| p.host_input && p.visible)
                {
                    self.drag = Some(Drag {
                        child: msg.hwnd,
                        ticket: a.current().ticket,
                        left: false,
                    });
                }
            }
            None
        })
        .flatten();
        if let Some((event, block)) = route {
            if let Some(event) = event {
                post(hwnd, event);
            }
            if block && down {
                self.blocked |= key;
                if primary {
                    self.activation = Some(msg.hwnd);
                }
            }
            return block;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_use_the_same_bits_as_moves_and_have_distinct_releases() {
        let mut seen = 0;
        for (down, up, flag, side) in [
            (WM_LBUTTONDOWN, WM_LBUTTONUP, MK_LBUTTON.0, 0),
            (WM_RBUTTONDOWN, WM_RBUTTONUP, MK_RBUTTON.0, 0),
            (WM_MBUTTONDOWN, WM_MBUTTONUP, MK_MBUTTON.0, 0),
            (WM_XBUTTONDOWN, WM_XBUTTONUP, MK_XBUTTON1.0, XBUTTON1),
            (WM_XBUTTONDOWN, WM_XBUTTONUP, MK_XBUTTON2.0, XBUTTON2),
        ] {
            let hi = (side as usize) << 16;
            assert_eq!(button(down, WPARAM(hi | flag as usize)), Some((flag, true)));
            assert_eq!(button(up, WPARAM(hi)), Some((flag, false)));
            assert_eq!(seen & flag, 0);
            seen |= flag;
        }
        assert_eq!(seen, BUTTONS);
        assert_eq!(button(WM_XBUTTONDOWN, WPARAM(0)), None);
    }

    #[test]
    fn a_new_press_or_an_unheld_move_cancels_a_stale_drag() {
        assert!(interrupted(WM_LBUTTONDOWN, WPARAM(1)));
        assert!(interrupted(WM_MOUSEMOVE, WPARAM(MK_RBUTTON.0 as usize)));
        assert!(interrupted(WM_CANCELMODE, WPARAM(0)));
        assert!(!interrupted(WM_MOUSEMOVE, WPARAM(MK_LBUTTON.0 as usize)));
        assert!(!interrupted(WM_LBUTTONUP, WPARAM(0)));
    }
}
