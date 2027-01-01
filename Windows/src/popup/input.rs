//! Relay input only for the visible native child. Dialog controls, the
//! volume slider and the hover rail share the current layer's hit targets.
use super::*;

impl Popup {
    pub(super) fn cancel_slider(&mut self) {
        self.pressed = None;
        if std::mem::take(&mut self.dragging) {
            unsafe {
                if GetCapture() == self.hwnd {
                    let _ = ReleaseCapture();
                }
            }
        }
    }
    fn input(&mut self, owner: HWND, msg: u32, lp: LPARAM) {
        let x = (lp.0 as i16 as f32 / self.scale) as i32;
        let y = ((lp.0 >> 16) as i16 as f32 / self.scale) as i32;
        let mut hit = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(x, y))
            .map(|(_, a)| a.clone());
        if msg == WM_MOUSELEAVE {
            if self.layer == Layer::Rail {
                post(owner, Event::RailPeek(false));
            }
            hit = None;
        }
        if msg == WM_MOUSEMOVE {
            unsafe {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut t);
                if hit.is_some() {
                    SetCursor(LoadCursorW(None, IDC_HAND).ok());
                }
            }
        }
        if matches!(msg, WM_CAPTURECHANGED | WM_CANCELMODE) {
            self.cancel_slider();
            return;
        }
        if msg == WM_LBUTTONDOWN {
            self.cancel_slider();
            self.pressed = hit.clone();
            self.dragging = matches!(hit, Some(Action::Sound(Control::Level(_))))
                && self.hits.iter().any(|(r, a)| {
                    r.has(x, y) && r.h == 36 && matches!(a, Action::Sound(Control::Level(_)))
                });
            if self.dragging {
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
        }
        if self.dragging {
            let point = x.clamp(19, (self.area.w - 20).max(19));
            hit = self
                .hits
                .iter()
                .find(|(r, a)| {
                    r.h == 36
                        && r.has(point, r.cy())
                        && matches!(a, Action::Sound(Control::Level(_)))
                })
                .map(|(_, a)| a.clone());
        }
        if self.hover != hit {
            self.hover = hit.clone();
            self.refresh();
        }
        if msg == WM_LBUTTONUP {
            let drag = std::mem::take(&mut self.dragging);
            if drag {
                unsafe {
                    if GetCapture() == self.hwnd {
                        let _ = ReleaseCapture();
                    }
                }
            }
            if self.pressed.take() == hit || drag {
                if let Some(a) = hit {
                    post(owner, Event::Action(a));
                }
            }
            self.refresh();
        }
    }
}

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_NOTIFY if wp.0 == 302 && lp.0 != 0 => {
            let composing = edit::composing();
            edit::rich_notify(lp);
            if composing && !edit::composing() {
                if let Ok(parent) = GetParent(hwnd) {
                    post(parent, Event::FindQuery);
                }
            }
        }
        WM_COMMAND if wp.0 & 0xffff == 302 => {
            let code = (wp.0 >> 16) as u32;
            edit::notification(code);
            if code == EN_CHANGE && !edit::composing() {
                if let Ok(parent) = GetParent(hwnd) {
                    post(parent, Event::FindQuery);
                }
            }
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            paint_with_app(hwnd, |a| a.paint_popup(dc));
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            if let Ok(parent) = GetParent(hwnd) {
                let rail = try_with_app(|a| a.peek_rail).unwrap_or(false);
                let delta = if (wp.0 >> 16) as i16 > 0 { -3 } else { 3 };
                if try_with_app_mut(|a| a.scroll_addresses(delta)).unwrap_or(false) {
                    return LRESULT(0);
                }
                post(
                    parent,
                    Event::Action(if rail {
                        Action::ScrollRail(delta)
                    } else {
                        Action::Scroll(delta)
                    }),
                );
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_CAPTURECHANGED
        | WM_CANCELMODE | WM_RBUTTONUP | WM_MBUTTONUP => {
            try_with_app_mut(|a| {
                if let Some(pop) = a.popup.as_ref().filter(|p| p.layer == Layer::Rail) {
                    let x = (lp.0 as i16 as f32 / pop.scale) as i32;
                    let y = ((lp.0 >> 16) as i16 as f32 / pop.scale) as i32;
                    let area = bx(0, 0, pop.area.w, pop.area.h);
                    let hit = pop
                        .hits
                        .iter()
                        .rev()
                        .find(|(r, _)| r.has(x, y))
                        .map(|(_, a)| a.clone());
                    if a.rail_input(hwnd, msg, (x, y), area, hit.as_ref()) {
                        return;
                    }
                }
                if let Some(pop) = a.popup.as_mut() {
                    if msg == WM_MOUSEMOVE
                        && pop.dragging
                        && wp.0 as u32 & windows::Win32::System::SystemServices::MK_LBUTTON.0 == 0
                    {
                        pop.cancel_slider();
                    }
                    pop.input(a.hwnd, msg, lp);
                }
            });
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
