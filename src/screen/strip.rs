//! Native controls above the live WebView. Paint, hit testing and the Windows
//! regression probe all use the same button rectangles, in logical pixels.
use super::*;
use crate::{paint::Area, player::Profile};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Button {
    Drag,
    Mode(Profile),
    Timer,
    Usage,
    Settings,
    Full,
    Exit,
}
impl Button {
    fn action(self) -> Option<Action> {
        match self {
            Self::Drag => None,
            Self::Mode(mode) => Some(Action::SetProfile(mode)),
            Self::Timer => Some(Action::Timer(crate::player::TimerCommand::Open)),
            Self::Usage => Some(Action::Show(Panel::GameUsage)),
            Self::Settings => Some(Action::Show(Panel::Profiles)),
            Self::Full => Some(Action::Full),
            Self::Exit => Some(Action::ExitPanel),
        }
    }
}
const GAME_WIDTH: i32 = 687;
const ICON_WIDTH: i32 = 36;
const LABELED: [i32; 3] = [94, 98, 112];
const WIDE: i32 = GAME_WIDTH + LABELED[0] + LABELED[1] + LABELED[2] - 3 * ICON_WIDTH;
const WIDTH: i32 = 460;
pub(super) const HEIGHT: i32 = 48;

#[derive(Default)]
pub(super) struct Strip {
    mode: Option<Profile>,
    named: bool,
    large_text: bool,
    pub(super) hot: Option<Button>,
    pub(super) down: Option<Button>,
}
impl Strip {
    pub(super) fn configure(
        &mut self,
        width: i32,
        mode: Option<Profile>,
        prefs: &model::Prefs,
    ) -> bool {
        let named = mode.is_some() && prefs.tool_names && width >= WIDE + 20;
        let changed =
            self.mode != mode || named != self.named || self.large_text != prefs.large_text;
        self.mode = mode;
        self.named = named;
        self.large_text = prefs.large_text;
        changed
    }
    pub(super) fn width(&self) -> i32 {
        if self.named {
            WIDE
        } else if self.mode.is_some() {
            GAME_WIDTH
        } else {
            WIDTH
        }
    }
    fn buttons(&self, borderless: bool) -> Vec<(Area, Button)> {
        use Button::*;
        if self.mode.is_some() {
            let mut items = vec![
                (bx(186, 7, 78, 34), Mode(Profile::Focus)),
                (bx(267, 7, 67, 34), Mode(Profile::Afk)),
                (bx(337, 7, 73, 34), Mode(Profile::Pause)),
            ];
            let mut x = 415;
            let widths = if self.named { LABELED } else { [ICON_WIDTH; 3] };
            for (button, w) in [Timer, Usage, Settings].into_iter().zip(widths) {
                items.push((bx(x, 7, w, 34), button));
                x += w + 3;
            }
            if borderless {
                items.push((bx(0, 0, 182, HEIGHT), Drag));
                items.push((bx(x, 7, ICON_WIDTH, 34), Full));
            }
            items.push((bx(x + ICON_WIDTH + 6, 7, 105, 34), Exit));
            items
        } else if borderless {
            vec![(bx(0, 0, 268, HEIGHT), Drag), (bx(270, 7, 182, 34), Exit)]
        } else {
            vec![(bx(270, 7, 182, 34), Exit)]
        }
    }
    #[cfg(debug_assertions)]
    pub(super) fn region(&self, borderless: bool, button: Button) -> Option<Area> {
        self.buttons(borderless)
            .into_iter()
            .find_map(|(r, b)| (b == button).then_some(r))
    }
    fn hit(&self, borderless: bool, x: i32, y: i32) -> Option<Button> {
        self.buttons(borderless)
            .into_iter()
            .find_map(|(r, b)| r.has(x, y).then_some(b))
    }
    fn paint(&self, p: &mut Canvas, borderless: bool, origin: &str) {
        let w = self.width();
        let game = self.mode.is_some();
        let text = if borderless {
            format!("Drag   ·   {origin}")
        } else {
            origin.to_owned()
        };
        p.band(bx(0, 0, w + 2, HEIGHT + 1), 0x213032, 0x0c1318);
        if game {
            p.icon("game", 25, 24, 0xd0c6ff);
            p.text(bx(46, 0, 130, HEIGHT), &text, 13, false, 0xd7e1df, false);
            p.fill(bx(179, 11, 1, 26), 0x364649);
        } else {
            p.logo(24, 24, 9, 0x152125, 0x9fe6c7);
            p.text(bx(45, 0, 218, HEIGHT), &text, 13, false, 0xd1dfdc, false);
        }
        for (r, button) in self.buttons(borderless) {
            let hot = self.hot == Some(button);
            match button {
                Button::Drag => {}
                Button::Mode(mode) => {
                    let active = self.mode == Some(mode);
                    let (base, ink) = if active {
                        if mode == Profile::Focus {
                            (0x244b3f, 0xadf1d1)
                        } else {
                            (0x49372d, 0xffc999)
                        }
                    } else if hot {
                        (0x314551, 0xffffff)
                    } else {
                        (0x1b272e, 0xc7d2da)
                    };
                    p.glass(r, 10, base);
                    if active {
                        p.circle((r.x + 13) as f32, r.cy() as f32, 3., ink);
                    }
                    let offset = if active { 9 } else { 0 };
                    p.text(
                        bx(r.x + offset, r.y, r.w - offset, r.h),
                        mode.name(),
                        13,
                        true,
                        ink,
                        true,
                    );
                }
                Button::Timer | Button::Usage | Button::Settings | Button::Full => {
                    if hot {
                        p.glass(r, 10, 0x30454e);
                    }
                    let (icon, label) = match button {
                        Button::Timer => ("timer", "Timer"),
                        Button::Usage => ("usage", "Usage"),
                        Button::Settings => ("settings", "Settings"),
                        _ => ("full", ""),
                    };
                    p.icon(icon, r.x + 18, r.cy(), 0xc5d6da);
                    if r.w > ICON_WIDTH {
                        p.text(
                            bx(r.x + 34, r.y, r.w - 36, r.h),
                            label,
                            13,
                            true,
                            0xe7eef0,
                            false,
                        );
                    }
                }
                Button::Exit => {
                    p.glass(r, 10, if hot { 0x315849 } else { 0x203c34 });
                    let label = if game {
                        "Exit  ·  Esc"
                    } else if borderless {
                        "Exit borderless   ·   Esc"
                    } else {
                        "Exit full screen    ·    Esc"
                    };
                    p.text(r, label, 13, true, 0xadf1d1, true);
                }
            }
        }
    }
}

fn current<T>(hwnd: HWND, f: impl FnOnce(&mut Screen) -> T) -> Option<T> {
    DATA.with(|d| {
        let mut app = d.try_borrow_mut().ok()?;
        let screen = app.as_mut()?.fullscreen.as_mut()?;
        (screen.exit == hwnd).then(|| f(screen))
    })
}

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            if GetClientRect(hwnd, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
                let scale = GetDpiForWindow(hwnd) as f32 / 96.;
                current(hwnd, |s| {
                    let mut p = Canvas::new(dc, r.right, r.bottom, scale)
                        .with_text_size(s.strip.large_text);
                    s.strip.paint(&mut p, s.borderless, &s.origin);
                });
            }
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let scale = GetDpiForWindow(hwnd) as f32 / 96.;
            let x = (lp.0 as i16 as f32 / scale) as i32;
            let y = ((lp.0 >> 16) as i16 as f32 / scale) as i32;
            let hit = current(hwnd, |s| {
                let b = if matches!(msg, WM_MOUSELEAVE | WM_CAPTURECHANGED) {
                    None
                } else {
                    s.strip.hit(s.borderless, x, y)
                };
                if s.strip.hot != b {
                    s.strip.hot = b;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                match msg {
                    WM_LBUTTONDOWN if b != Some(Button::Drag) => s.strip.down = b,
                    WM_LBUTTONUP if s.strip.down.take() != b => return None,
                    WM_CAPTURECHANGED => s.strip.down = None,
                    _ => {}
                }
                b
            })
            .flatten();
            if msg == WM_MOUSEMOVE {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut track);
                SetCursor(
                    LoadCursorW(
                        None,
                        match hit {
                            Some(Button::Drag) => IDC_SIZEALL,
                            Some(_) => IDC_HAND,
                            None => IDC_ARROW,
                        },
                    )
                    .ok(),
                );
            }
            // Release the App borrow before capture changes or the modal Win32 move loop.
            if msg == WM_LBUTTONDOWN {
                if hit == Some(Button::Drag) {
                    if let Ok(parent) = GetParent(hwnd) {
                        let mut cursor = POINT::default();
                        if GetCursorPos(&mut cursor).is_ok() {
                            let packed =
                                ((cursor.y as u16 as u32) << 16) | (cursor.x as u16 as u32);
                            let _ = ReleaseCapture();
                            SendMessageW(
                                parent,
                                WM_NCLBUTTONDOWN,
                                Some(WPARAM(HTCAPTION as usize)),
                                Some(LPARAM(packed as isize)),
                            );
                        }
                    }
                } else if hit.is_some() {
                    let _ = SetCapture(hwnd);
                }
            }
            if msg == WM_LBUTTONUP {
                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
                if let (Ok(parent), Some(action)) = (GetParent(hwnd), hit.and_then(Button::action))
                {
                    post(parent, Event::Action(action));
                }
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_controls_fit_and_keep_the_same_hit_targets_with_and_without_names() {
        let mut strip = Strip::default();
        for tool_names in [true, false] {
            let prefs = model::Prefs {
                tool_names,
                ..Default::default()
            };
            for width in [710, WIDE + 19, WIDE + 20, 1440] {
                strip.configure(width, Some(Profile::Focus), &prefs);
                assert_eq!(strip.named, tool_names && width >= WIDE + 20);
                assert!(strip.width() <= width);
                for borderless in [false, true] {
                    let mut items = strip.buttons(borderless);
                    items.sort_by_key(|(r, _)| r.x);
                    let mut edge = 0;
                    for (r, button) in items {
                        assert!(r.x >= edge && r.w >= 34 && r.h >= 32);
                        assert_eq!(strip.hit(borderless, r.mid(), r.cy()), Some(button));
                        edge = r.x + r.w;
                    }
                    assert_eq!(edge + 8, strip.width());
                }
            }
        }
    }
}
