//! Main window procedure. Queue application events and keep synchronous
//! Windows responses (painting, focus, sizing and hit testing) local.
use super::{
    dispatch_next, input, paint_with_app, post, release_app, try_with_app, try_with_app_mut,
    DISPATCH, PRIVATE_TAB, SERVO_LOCATION, WM_MOUSELEAVE,
};
#[cfg(debug_assertions)]
use crate::probe;
use crate::{appearance, default_browser, edit, paint, screen, state, Action, App, Event};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if screen::is_frameless(hwnd) => return LRESULT(0),
        WM_NCHITTEST if screen::is_frameless(hwnd) => {
            if let Some(hit) = screen::resize_hit(hwnd, lp) {
                return hit;
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_NOTIFY if wp.0 == 301 && lp.0 != 0 => {
            if edit::rich_notify(lp) {
                post(hwnd, Event::Address(state::suggest::Change::Composition));
            }
        }
        WM_COMMAND if wp.0 & 0xffff == 301 => {
            let code = (wp.0 >> 16) as u32;
            use windows::Win32::UI::Controls::RichEdit::{EN_ENDCOMPOSITION, EN_STARTCOMPOSITION};
            if code == EN_STARTCOMPOSITION {
                edit::start_preedit(HWND(lp.0 as _));
            } else {
                edit::notification(code);
            }
            if code == EN_SETFOCUS {
                post(hwnd, Event::BrowserFocus);
                post(hwnd, Event::Address(state::suggest::Change::Focus));
            } else if code == EN_KILLFOCUS {
                post(hwnd, Event::Address(state::suggest::Change::Leave));
            } else if matches!(code, EN_STARTCOMPOSITION | EN_ENDCOMPOSITION)
                || code == EN_UPDATE && edit::composing()
            {
                post(hwnd, Event::Address(state::suggest::Change::Composition));
            } else if code == EN_CHANGE
                && try_with_app(|a| a.panel == state::Panel::Page && a.remember_addresses())
                    .unwrap_or(false)
            {
                // A model-driven edit::set happens while App is borrowed.
                // Only a user's edit can reach this path.
                post(hwnd, Event::Address(state::suggest::Change::Edit));
            }
        }
        WM_SETFOCUS => post(hwnd, Event::BrowserFocus),
        WM_PARENTNOTIFY if wp.0 as u16 == WM_LBUTTONDOWN as u16 => {
            if let Some(event) = try_with_app(|app| app.parent_press(lp)).flatten() {
                post(hwnd, event);
            }
        }
        WM_MOVE => {
            post(hwnd, Event::ParentMoved);
        }
        WM_SIZE => {
            post(hwnd, Event::Layout);
            return LRESULT(0);
        }
        WM_WINDOWPOSCHANGED if lp.0 != 0 => {
            // The shell can hide or show an HWND without changing its size.
            // Keep DefWindowProc's normal WM_SIZE/WM_MOVE processing below.
            let change = &*(lp.0 as *const WINDOWPOS);
            if change.flags.0 & (SWP_HIDEWINDOW | SWP_SHOWWINDOW).0 != 0 {
                post(hwnd, Event::WindowVisibility);
            }
        }
        WM_POWERBROADCAST => {
            match wp.0 as u32 {
                PBT_APMSUSPEND => post(hwnd, Event::SystemSleep(true)),
                PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL => {
                    post(hwnd, Event::SystemSleep(false))
                }
                _ => {}
            }
            return LRESULT(1);
        }
        appearance::CHANGED => {
            post(hwnd, Event::Appearance(appearance::Trigger::File));
            return LRESULT(0);
        }
        WM_SYSCOLORCHANGE | WM_SETTINGCHANGE | WM_THEMECHANGED => {
            post(hwnd, Event::Appearance(appearance::Trigger::Refresh));
        }
        WM_ACTIVATE => {
            post(hwnd, Event::Activate(wp.0 & 0xffff != 0));
        }
        #[cfg(debug_assertions)]
        probe::game::SAMPLE => {
            post(hwnd, Event::GameSample(wp.0 as u32));
            return LRESULT(0);
        }
        state::game::USAGE_REPORT => {
            post(hwnd, Event::PlayUsage(HWND(lp.0 as _), wp.0));
            return LRESULT(0);
        }
        state::game::MESSAGE => {
            if let Some(signal) = state::game::Signal::from_word(wp.0) {
                post(hwnd, Event::Game(signal, HWND(lp.0 as _)));
            }
            return LRESULT(0);
        }
        WM_GETMINMAXINFO if GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_CHILD.0 == 0 => {
            let d = GetDpiForWindow(hwnd) as f32 / 96.;
            let info = &mut *(lp.0 as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT {
                x: (730. * d) as i32,
                y: (562. * d) as i32,
            };
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            post(hwnd, Event::Layout);
            return LRESULT(0);
        }
        WM_CLOSE => {
            if try_with_app_mut(App::wait_for_game).unwrap_or(false) {
                return LRESULT(0);
            }
            release_app();
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        WM_COPYDATA => {
            let regular = try_with_app(|a| !a.isolated && !a.private).unwrap_or(false);
            if regular {
                if let Some(url) = default_browser::receive(lp) {
                    post(hwnd, Event::External(url));
                    return LRESULT(1);
                }
            }
            return LRESULT(0);
        }
        PRIVATE_TAB => {
            if try_with_app(|a| a.private).unwrap_or(false) {
                post(hwnd, Event::Action(Action::New));
            }
            return LRESULT(0);
        }
        SERVO_LOCATION => {
            post(hwnd, Event::ServoLocation);
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == state::canvas::TIMER => {
            try_with_app_mut(App::canvas_frame);
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == state::indicator::TIMER => {
            try_with_app_mut(App::indicator_frame);
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == state::shine::TIMER => {
            try_with_app_mut(App::light_frame);
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == appearance::RETRY_TIMER => {
            appearance::cancel_retry(hwnd);
            post(hwnd, Event::Appearance(appearance::Trigger::Retry));
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == 1 => {
            post(hwnd, Event::Tick);
            return LRESULT(0);
        }
        DISPATCH => {
            dispatch_next(hwnd);
            return LRESULT(0);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            if screen::is_frameless(hwnd) {
                let brush = CreateSolidBrush(paint::color(0x090f10));
                FillRect(dc, &ps.rcPaint, brush);
                let _ = DeleteObject(brush.into());
            }
            paint_with_app(hwnd, |a| a.paint(dc, ps.rcPaint));
            let _ = EndPaint(hwnd, &ps);
            #[cfg(debug_assertions)]
            try_with_app(|a| {
                if let Some(probe) = &a.probe {
                    probe.after_frame(a);
                }
            });
            return LRESULT(0);
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            try_with_app_mut(|a| {
                a.cancel_canvas_drag();
                a.cancel_rail_drag();
                if a.drag.take().is_some() {
                    post(hwnd, Event::SplitChanged);
                }
            });
        }
        WM_MOUSEHWHEEL if try_with_app(|a| a.on_canvas()).unwrap_or(false) => {
            input::mouse(hwnd, msg, wp, lp);
            return LRESULT(0);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MBUTTONUP
        | WM_RBUTTONUP | WM_MOUSEWHEEL => {
            input::mouse(hwnd, msg, wp, lp);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
