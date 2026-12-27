#![windows_subsystem = "windows"]
mod chromium;
mod model;
mod paint;
mod pair;
mod player;
#[cfg(debug_assertions)]
mod probe;
mod router;
mod screen;
mod servo;
mod servo_bar;
mod session;
mod state;
mod transfer;
mod ui;

use state::{Action, App, Event, Panel};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    path::PathBuf,
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{
            Gdi::*,
            GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput},
        },
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{
            Controls::EM_SETLIMITTEXT, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*,
        },
    },
};
const DISPATCH: u32 = WM_APP + 73;
const SERVO_LOCATION: u32 = WM_APP + 74;
const WM_MOUSELEAVE: u32 = 0x02a3;
thread_local! {
    static DATA:RefCell<Option<App>>=const{RefCell::new(None)};
    static EVENTS:RefCell<VecDeque<Event>>=const{RefCell::new(VecDeque::new())};
    static OLED:Cell<bool>=const{Cell::new(true)};
    static QUEUED:Cell<bool>=const{Cell::new(false)};
}
pub fn set_edit_colors(oled: bool) {
    OLED.with(|s| s.set(oled));
}
fn post(hwnd: HWND, event: Event) {
    EVENTS.with(|q| q.borrow_mut().push_back(event));
    request_dispatch(hwnd);
}
fn request_dispatch(hwnd: HWND) {
    // Leave the flag set while an action runs. File dialogs pump nested messages,
    // and a nested dispatch must never attempt to borrow the same App again.
    QUEUED.with(|queued| {
        if !queued.replace(true) {
            unsafe {
                if PostMessageW(Some(hwnd), DISPATCH, WPARAM(0), LPARAM(0)).is_err() {
                    queued.set(false);
                }
            }
        }
    });
}
fn shortcut(key: u32) -> Option<Action> {
    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 };
    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 };
    let alt = unsafe { GetKeyState(VK_MENU.0 as i32) < 0 };
    match key {
        0x7a => Some(Action::Full),
        // Keep Escape available to games and to HTML video controls outside
        // user-requested browser full screen.
        0x1b if DATA.with(|apps| {
            apps.try_borrow().is_ok_and(|v| {
                v.as_ref()
                    .is_some_and(|a| a.fullscreen.is_some() && !a.video)
            })
        }) =>
        {
            Some(Action::ExitPanel)
        }
        0x74 => Some(Action::Reload),
        0x25 if alt => Some(Action::Back),
        0x27 if alt => Some(Action::Forward),
        _ if !ctrl || alt => None,
        0x4c => Some(Action::Focus),
        0x54 => Some(Action::New),
        0x57 => Some(Action::CloseCurrent),
        9 => Some(Action::Cycle(!shift)),
        0x47 => Some(Action::Show(Panel::Groups(false))),
        0x53 if !shift => Some(Action::SaveGroup),
        0x44 => Some(Action::Bookmark),
        0x52 => Some(Action::Reload),
        0x48 => Some(Action::Archive(4)),
        0x42 if shift => Some(Action::Archive(0)),
        0x42 => Some(Action::Show(Panel::Library(false))),
        0x4f if shift => Some(Action::ToggleOled),
        0x53 if shift => Some(Action::Sync),
        0x50 if shift => Some(Action::Play),
        0x41 if shift => Some(Action::AfkKey),
        0x4d if shift => Some(Action::Show(Panel::Engines)),
        _ => None,
    }
}
fn init() -> Result<(), String> {
    let argv: Vec<_> = std::env::args().skip(1).collect();
    let play = argv.iter().any(|a| a == "--play")
        || std::env::current_exe()
            .ok()
            .and_then(|p| {
                p.file_stem()
                    .map(|v| v.to_string_lossy().eq_ignore_ascii_case("Sable Play"))
            })
            .unwrap_or(false);
    #[cfg(debug_assertions)]
    let resume = argv
        .first()
        .and_then(|v| v.strip_prefix("--sable-resume="))
        .and_then(|s| s.parse::<u32>().ok());
    #[cfg(not(debug_assertions))]
    let resume: Option<u32> = None;
    #[cfg(debug_assertions)]
    let test = resume.is_some() || argv.iter().any(|v| v == "--sable-probe");
    #[cfg(not(debug_assertions))]
    let test = false;
    let base = if test {
        std::env::current_dir()
            .unwrap()
            .join("test-results")
            .join(format!(
                "profile-{}",
                resume.unwrap_or_else(std::process::id)
            ))
    } else {
        PathBuf::from(
            std::env::var_os("LOCALAPPDATA").ok_or("Local application data folder is missing.")?,
        )
        .join("Sable")
    };
    unsafe {
        let base = if play { base.join("Play") } else { base };
        let class = if test {
            w!("Sable.Probe")
        } else if play {
            w!("Sable.Play")
        } else {
            w!("Sable.Window")
        };
        if !test {
            let _instance = CreateMutexW(
                None,
                false,
                if play {
                    w!("Local\\Sable.Play.v1")
                } else {
                    w!("Local\\Sable.Windows.v1")
                },
            )
            .map_err(|e| e.to_string())?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(w) = FindWindowW(class, PCWSTR::null()) {
                    if IsIconic(w).as_bool() {
                        let _ = ShowWindow(w, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(w);
                }
                let _ = CloseHandle(_instance);
                return Ok(());
            }
        }
        let instance = HINSTANCE(GetModuleHandleW(None).map_err(|e| e.to_string())?.0);
        let wc = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(proc),
            lpszClassName: class,
            hIcon: LoadIconW(Some(instance), PCWSTR(101 as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("Could not register Sable.".into());
        }
        let d = GetDpiForSystem() as f32 / 96.;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let ww = ((1190. * d) as i32).min(sw - 44);
        let wh = ((812. * d) as i32).min(sh - 94);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            if play { w!("Sable Play") } else { w!("Sable") },
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (sw - ww) / 2,
            (sh - wh - 32).max(0) / 2,
            ww,
            wh,
            None,
            None,
            Some(instance),
            None,
        )
        .map_err(|e| e.to_string())?;
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            20,
            20,
            Some(hwnd),
            Some(HMENU(301 as _)),
            Some(instance),
            None,
        )
        .map_err(|e| e.to_string())?;
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(4096)), None);
        let mut app = App::new(hwnd, edit, base, play)?;
        #[cfg(debug_assertions)]
        if test {
            app.probe = Some(probe::Probe::new(&app, resume.is_some()));
        }
        app.apply_theme();
        app.layout();
        app.update_address();
        app.schedule();
        DATA.with(|d| *d.borrow_mut() = Some(app));
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        if let Some(url) = argv.iter().find(|s| model::web(s)) {
            if !play && DATA.with(|d| d.borrow().as_ref().is_some_and(|a| !a.home())) {
                post(hwnd, Event::Action(Action::New));
            }
            post(hwnd, Event::Action(Action::Go(url.clone())));
        } else {
            post(hwnd, Event::Restore);
        }
        post(hwnd, Event::Layout);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
                let key = msg.wParam.0 as u32;
                let action = match key {
                    13 if msg.hwnd == edit => Some(Action::Submit),
                    27 => Some(Action::ExitPanel),
                    _ => shortcut(key),
                };
                if let Some(a) = action {
                    post(hwnd, Event::Action(a));
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DATA.with(|d| d.borrow_mut().take());
        EVENTS.with(|d| d.borrow_mut().clear());
    }
    Ok(())
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as _);
            let (bg, fg) = OLED.with(|s| {
                if s.get() {
                    (ui::FIELD, 0xd2dcd8)
                } else {
                    (ui::FIELD_LIGHT, 0xf6f9f7)
                }
            });
            SetTextColor(dc, paint::color(fg));
            SetBkColor(dc, paint::color(bg));
            SetDCBrushColor(dc, paint::color(bg));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        WM_SIZE => {
            post(hwnd, Event::Layout);
            return LRESULT(0);
        }
        WM_ACTIVATE => {
            post(hwnd, Event::Activate(wp.0 & 0xffff != 0));
        }
        WM_GETMINMAXINFO => {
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
            DATA.with(|d| {
                if let Ok(mut v) = d.try_borrow_mut() {
                    v.take();
                }
            });
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        SERVO_LOCATION => {
            post(hwnd, Event::ServoLocation);
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == 1 => {
            post(hwnd, Event::Tick);
            return LRESULT(0);
        }
        DISPATCH => {
            DATA.with(|d| {
                if let Ok(mut state) = d.try_borrow_mut() {
                    if let Some(a) = state.as_mut() {
                        let evt = EVENTS.with(|q| q.borrow_mut().pop_front());
                        if let Some(e) = evt {
                            a.event(e);
                        }
                    }
                }
            });
            QUEUED.with(|q| q.set(false));
            if EVENTS.with(|q| !q.borrow().is_empty()) {
                request_dispatch(hwnd);
            }
            return LRESULT(0);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            DATA.with(|d| {
                if let Ok(mut state) = d.try_borrow_mut() {
                    if let Some(a) = state.as_mut() {
                        a.paint(dc);
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MBUTTONUP
        | WM_MOUSEWHEEL => {
            DATA.with(|d| {
                let Ok(mut state) = d.try_borrow_mut() else {
                    return;
                };
                let Some(a) = state.as_mut() else { return };
                if msg == WM_MOUSEWHEEL {
                    let step = if (wp.0 >> 16) as i16 > 0 { -2 } else { 2 };
                    if matches!(
                        a.panel,
                        Panel::Library(_) | Panel::Groups(_) | Panel::Extensions | Panel::Archive
                    ) {
                        post(hwnd, Event::Action(Action::Scroll(step)));
                    } else if a.panel == Panel::Page && a.fullscreen.is_none() {
                        let mut point = POINT {
                            x: lp.0 as i16 as i32,
                            y: (lp.0 >> 16) as i16 as i32,
                        };
                        let _ = ScreenToClient(hwnd, &mut point);
                        if point.y >= 0 && point.y < (state::TOP as f32 * a.scale) as i32 {
                            post(hwnd, Event::Action(Action::Cycle(step > 0)));
                        }
                    }
                    return;
                }
                let x = (lp.0 as i16 as f32 / a.scale) as i32;
                let y = ((lp.0 >> 16) as i16 as f32 / a.scale) as i32;
                let hit = if msg == WM_MOUSELEAVE {
                    None
                } else {
                    a.hits
                        .iter()
                        .rev()
                        .find(|(r, _)| r.has(x, y))
                        .map(|(_, action)| action.clone())
                };
                if msg == WM_MOUSEMOVE {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        ..Default::default()
                    };
                    let _ = TrackMouseEvent(&mut t);
                    if hit.is_some() {
                        SetCursor(LoadCursorW(None, IDC_HAND).ok());
                    }
                }
                if hit != a.hover {
                    a.hover = hit.clone();
                    a.refresh();
                }
                if msg == WM_LBUTTONDOWN {
                    a.pressed = hit.clone();
                    if hit.is_none() {
                        let _ = SetFocus(Some(hwnd));
                    }
                }
                if msg == WM_LBUTTONUP && a.pressed.take() == hit {
                    if let Some(c) = hit {
                        post(hwnd, Event::Action(c));
                    }
                } else if msg == WM_MBUTTONUP {
                    if let Some(Action::Select(i) | Action::Close(i)) = hit {
                        post(hwnd, Event::Action(Action::Close(i)));
                    }
                }
            });
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut token = 0;
        GdiplusStartup(
            &mut token,
            &GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            },
            std::ptr::null_mut(),
        );
        let entered = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        if let Err(err) = init() {
            MessageBoxW(None, &HSTRING::from(err), w!("Sable"), MB_OK | MB_ICONERROR);
        }
        if entered {
            CoUninitialize();
        }
        GdiplusShutdown(token);
    }
}
