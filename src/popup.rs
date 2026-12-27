//! A native child window above the renderer. The current tab stays visible
//! while volume is being adjusted, including pages that pause when hidden.
use crate::{
    music::Control,
    paint::{bx, Area, Canvas},
    *,
};

impl Panel {
    pub fn engine_menu(&self) -> bool {
        matches!(
            self,
            Self::Engines
                | Self::SiteRules
                | Self::EngineDefaults
                | Self::ConfirmTab(..)
                | Self::ConfirmSite(..)
                | Self::Confirm(_)
        )
    }
    pub fn floating(&self) -> bool {
        self.engine_menu()
            || matches!(
                self,
                Self::Settings
                    | Self::Addons
                    | Self::Music
                    | Self::Volume
                    | Self::Vault
                    | Self::Bitwarden
                    | Self::DownloadBitwarden
            )
    }
    pub fn shows_page(&self) -> bool {
        self == &Self::Page || self.floating()
    }
}
pub struct Popup {
    pub hwnd: HWND,
    area: Area,
    hits: Vec<(Area, Action)>,
    hover: Option<Action>,
    pressed: Option<Action>,
    dragging: bool,
    scale: f32,
}
impl Popup {
    fn new(parent: HWND) -> windows::core::Result<Self> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = w!("Sable.FloatingTools");
            let wc = WNDCLASSW {
                hInstance: instance,
                lpszClassName: class,
                lpfnWndProc: Some(procedure),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(windows::core::Error::from_thread());
            }
            let hwnd = CreateWindowExW(
                WS_EX_NOPARENTNOTIFY,
                class,
                w!("Sable tools"),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                1,
                1,
                Some(parent),
                None,
                Some(instance),
                None,
            )?;
            Ok(Self {
                hwnd,
                area: Area::default(),
                scale: 1.,
                hits: vec![],
                hover: None,
                pressed: None,
                dragging: false,
            })
        }
    }
    pub fn refresh(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn position(&mut self, area: Area, scale: f32, visible: bool) {
        if !visible {
            self.pressed = None;
            self.hover = None;
            self.dragging = false;
            self.hits.clear();
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            return;
        }
        let r = area.pixels(scale);
        let changed = self.area != area || self.scale != scale;
        self.area = area;
        self.scale = scale;
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOP),
                r.left,
                r.top,
                width,
                height,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            if changed {
                let d = (28. * scale).round() as i32;
                let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, d, d);
                if !region.is_invalid() && SetWindowRgn(self.hwnd, Some(region), false) == 0 {
                    let _ = DeleteObject(region.into());
                }
            }
        }
        self.refresh();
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
        if msg == WM_CAPTURECHANGED {
            self.dragging = false;
            self.pressed = None;
            return;
        }
        if msg == WM_LBUTTONDOWN {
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
            let point = x.clamp(19, self.area.w - 20);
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
                    let _ = ReleaseCapture();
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
    #[cfg(debug_assertions)]
    pub fn target(&self, action: &Action) -> Option<Area> {
        self.hits
            .iter()
            .find_map(|(r, a)| (a == action).then_some(*r))
    }
    #[cfg(debug_assertions)]
    pub fn in_front(&self, owner: HWND) -> bool {
        unsafe {
            let area = self.area.pixels(self.scale);
            IsWindowVisible(self.hwnd).as_bool()
                && ChildWindowFromPointEx(
                    owner,
                    POINT {
                        x: area.left + 40,
                        y: area.top + 40,
                    },
                    CWP_SKIPINVISIBLE,
                ) == self.hwnd
        }
    }
}
impl App {
    pub fn position_popup(&mut self) {
        if !self.panel.floating() || self.minimized {
            if let Some(v) = self.popup.as_mut() {
                v.position(Area::default(), self.scale, false);
            }
            return;
        }
        if self.popup.is_none() {
            match Popup::new(self.hwnd) {
                Ok(v) => self.popup = Some(v),
                Err(_) => {
                    self.panel = Panel::Page;
                    self.notice("Could not open the floating window.");
                    return;
                }
            }
        }
        let top = if self.panel.engine_menu() {
            state::TOP + 5
        } else {
            self.header() + 7
        };
        let (w, h) = match self.panel {
            Panel::Engines => (390, 345),
            Panel::SiteRules | Panel::EngineDefaults => (390, 303),
            Panel::ConfirmTab(..) => (410, 245),
            Panel::ConfirmSite(..) | Panel::Confirm(_) => (390, 188),
            Panel::Music => (468, 364),
            Panel::Volume => (456, 292),
            Panel::Vault => (414, 678),
            Panel::Settings | Panel::Addons => (364, self.menu_height()),
            _ => (628, 336),
        };
        let h = h.min(self.h - top - 11);
        let w = w.min(self.w - 24);
        let right = if self.panel.engine_menu() {
            self.hits
                .iter()
                .find_map(|(area, action)| {
                    (*action == Action::Show(Panel::Engines)).then_some(area.x + area.w)
                })
                .unwrap_or(self.w - 12)
        } else {
            self.w - 12
        };
        let area = bx((right - w).clamp(12, (self.w - w - 12).max(12)), top, w, h);
        if let Some(pop) = self.popup.as_mut() {
            pop.position(area, self.scale, true);
        }
        if let Some(v) = &self.vault {
            v.position(bx(3, 46, w - 6, (h - 49).max(1)).pixels(self.scale), true);
        }
    }
    fn paint_popup(&mut self, dc: HDC) {
        if !self.panel.floating() {
            return;
        }
        let Some(mut v) = self.popup.take() else {
            return;
        };
        let mut area = RECT::default();
        unsafe {
            let _ = GetClientRect(v.hwnd, &mut area);
        }
        if area.right > 0 && area.bottom > 0 {
            let mut p = Canvas::new(dc, area.right, area.bottom, self.scale);
            std::mem::swap(&mut self.hits, &mut v.hits);
            std::mem::swap(&mut self.hover, &mut v.hover);
            self.hits.clear();
            self.floating_ui(&mut p, v.area.w, v.area.h, v.dragging);
            std::mem::swap(&mut self.hover, &mut v.hover);
            std::mem::swap(&mut self.hits, &mut v.hits);
        }
        self.popup = Some(v);
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            DATA.with(|d| {
                if let Ok(mut state) = d.try_borrow_mut() {
                    if let Some(a) = state.as_mut() {
                        a.paint_popup(dc);
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            if let Ok(parent) = GetParent(hwnd) {
                post(
                    parent,
                    Event::Action(Action::Scroll(if (wp.0 >> 16) as i16 > 0 { -3 } else { 3 })),
                );
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_CAPTURECHANGED => {
            DATA.with(|d| {
                if let Ok(mut state) = d.try_borrow_mut() {
                    if let Some(a) = state.as_mut() {
                        if let Some(pop) = a.popup.as_mut() {
                            pop.input(a.hwnd, msg, lp);
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
