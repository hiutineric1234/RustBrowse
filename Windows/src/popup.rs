//! A native child window above the renderer. The current tab stays visible
//! while volume is being adjusted, including pages that pause when hidden.
mod input;
mod layout;
use crate::paint::ToPixels;
use crate::{
    appearance, edit, hints,
    music::Control,
    paint::{self, bx, Area, Canvas},
    runtime::{paint_with_app, post, try_with_app, try_with_app_mut, WM_MOUSELEAVE},
    state, Action, App, Event, Panel,
};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::RichEdit::MSFTEDIT_CLASS, Input::KeyboardAndMouse::*, WindowsAndMessaging::*,
        },
    },
};

pub(crate) const CLASS: windows::core::PCWSTR = w!("Sable.FloatingTools");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Hidden,
    Address,
    Panel,
    Rail,
    Notice,
}
pub struct Popup {
    pub hwnd: HWND,
    pub entry: Option<HWND>,
    font: HFONT,
    font_size: i32,
    area: Area,
    hits: Vec<(Area, Action)>,
    hover: Option<Action>,
    pressed: Option<Action>,
    dragging: bool,
    layer: Layer,
    scale: f32,
}
impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
            if !self.font.is_invalid() {
                let _ = DeleteObject(self.font.into());
            }
        }
    }
}
impl Popup {
    // An extension action is a WebView nested inside the floating child.
    // Its renderer can run on another thread and have several HWND levels.
    pub(crate) fn owns_input(&self, target: HWND) -> bool {
        self.layer != Layer::Hidden
            && (self.hwnd == target || unsafe { IsChild(self.hwnd, target).as_bool() })
    }

    // WM_PARENTNOTIFY contains only parent-client coordinates for a mouse
    // press. Ask Windows which direct child is on top at that physical pixel.
    pub(crate) fn covers(&self, owner: HWND, point: POINT) -> bool {
        self.layer != Layer::Hidden
            && unsafe {
                ChildWindowFromPointEx(
                    owner,
                    point,
                    CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT,
                ) == self.hwnd
            }
    }

    fn name_entry(
        &mut self,
        field: Option<Area>,
        oled: bool,
        large: bool,
        colors: appearance::Palette,
    ) {
        unsafe {
            let Some(field) = field else {
                if let Some(entry) = self.entry {
                    let _ = ShowWindow(entry, SW_HIDE);
                }
                return;
            };
            let entry = if let Some(entry) = self.entry {
                entry
            } else {
                let Ok(entry) = CreateWindowExW(
                    WS_EX_NOPARENTNOTIFY,
                    MSFTEDIT_CLASS,
                    w!(""),
                    WS_CHILD | WS_TABSTOP | WS_CLIPSIBLINGS | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                    0,
                    0,
                    20,
                    20,
                    Some(self.hwnd),
                    Some(HMENU(302 as _)),
                    GetModuleHandleW(None).ok().map(|h| HINSTANCE(h.0)),
                    None,
                ) else {
                    return;
                };
                if edit::install(entry, true).is_err() {
                    let _ = DestroyWindow(entry);
                    return;
                }
                self.entry = Some(entry);
                entry
            };
            let size = (if large { 17.0 } else { 15.0 } * self.scale).round() as i32;
            if self.font_size != size {
                let font = paint::font(size, false);
                SendMessageW(
                    entry,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
                if !self.font.is_invalid() {
                    let _ = DeleteObject(self.font.into());
                }
                self.font = font;
                self.font_size = size;
            }
            edit::colors(entry, oled, colors);
            let pos = bx(field.x + 11, field.cy() - 11, field.w - 22, 23).pixels(self.scale);
            let _ = SetWindowPos(
                entry,
                Some(HWND_TOP),
                pos.left,
                pos.top,
                pos.right - pos.left,
                pos.bottom - pos.top,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
    }
    fn new(parent: HWND) -> windows::core::Result<Self> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let wc = WNDCLASSW {
                hInstance: instance,
                lpszClassName: CLASS,
                lpfnWndProc: Some(input::procedure),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(windows::core::Error::from_thread());
            }
            let hwnd = CreateWindowExW(
                WS_EX_NOPARENTNOTIFY,
                CLASS,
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
                entry: None,
                font: HFONT::default(),
                font_size: 0,
                area: Area::default(),
                scale: 1.,
                hits: vec![],
                hover: None,
                pressed: None,
                dragging: false,
                layer: Layer::Hidden,
            })
        }
    }
    pub fn refresh(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn position(&mut self, area: Area, scale: f32, layer: Layer) {
        if layer != self.layer {
            self.layer = layer;
            self.cancel_slider();
            self.hover = None;
            self.hits.clear();
        }
        if layer == Layer::Hidden {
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
    pub(crate) fn hint_target(&self, lp: LPARAM) -> Option<(RECT, &Action)> {
        hints::hit(&self.hits, self.scale, lp)
    }
    #[cfg(debug_assertions)]
    pub(crate) fn slider_stop(&self, level: u16) -> Option<Area> {
        self.hits.iter().find_map(|(r, a)| {
            (r.h == 36 && *a == Action::Sound(Control::Level(level))).then_some(*r)
        })
    }
    #[cfg(debug_assertions)]
    pub(crate) fn offers_afk(&self) -> bool {
        self.hits
            .iter()
            .any(|(_, cmd)| cmd.requires_standalone_play())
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
    fn paint_popup(&mut self, dc: HDC) {
        if !self.panel.floating()
            && !self.peek_rail
            && !self.live_notice()
            && !self.suggestions.visible()
        {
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
            let mut p = Canvas::new(dc, area.right, area.bottom, self.scale)
                .with_appearance(self.prefs.large_text, self.colors);
            std::mem::swap(&mut self.hits, &mut v.hits);
            std::mem::swap(&mut self.hover, &mut v.hover);
            self.hits.clear();
            match v.layer {
                Layer::Address => self.address_ui(&mut p, v.area.w, v.area.h),
                Layer::Rail => self.draw_rail(&mut p, v.area.w, 0, v.area.h),
                Layer::Panel => self.floating_ui(&mut p, v.area.w, v.area.h, v.dragging),
                Layer::Notice => self.notice_ui(&mut p, bx(0, 0, v.area.w, v.area.h)),
                Layer::Hidden => {}
            }
            std::mem::swap(&mut self.hover, &mut v.hover);
            std::mem::swap(&mut self.hits, &mut v.hits);
        }
        self.popup = Some(v);
    }
}
