#![windows_subsystem = "windows"]
mod bitwarden;
mod chromium;
mod commands;
mod default_browser;
mod edit;
mod hints;
mod keys;
mod model;
mod music;
mod paint;
mod pair;
mod player;
mod popup;
mod private;
#[cfg(debug_assertions)]
mod probe;
#[cfg(test)]
mod profile_check;
mod router;
mod screen;
mod servo;
mod servo_bar;
mod session;
mod settings;
mod split;
mod state;
mod tools;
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
        System::{
            LibraryLoader::{GetModuleHandleW, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
            Ole::{OleInitialize, OleUninitialize},
            Threading::CreateMutexW,
        },
        UI::{
            Controls::RichEdit::MSFTEDIT_CLASS, HiDpi::*, Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
};
const DISPATCH: u32 = WM_APP + 73;
const SERVO_LOCATION: u32 = WM_APP + 74;
const PRIVATE_TAB: u32 = WM_APP + 75;
const WM_MOUSELEAVE: u32 = 0x02a3;
thread_local! {
    static DATA:RefCell<Option<App>>=const{RefCell::new(None)};
    static EVENTS:RefCell<VecDeque<Event>>=const{RefCell::new(VecDeque::new())};
    static QUEUED:Cell<bool>=const{Cell::new(false)};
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
    DATA.with(|apps| {
        let guard = apps.try_borrow().ok()?;
        let app = guard.as_ref()?;
        if key == 0x1b {
            return (app.panel.floating() || app.fullscreen.is_some() && !app.video)
                .then_some(Action::ExitPanel);
        }
        app.prefs.key_action(keys::Chord::read(key))
    })
}
fn init() -> Result<(), String> {
    let argv: Vec<_> = std::env::args().skip(1).collect();
    if let [arg] = argv.as_slice() {
        if matches!(arg.as_str(), "--register-browser" | "--unregister-browser") {
            return default_browser::register(arg == "--register-browser");
        }
    }
    let address = default_browser::address(&argv)?;
    let private = argv.iter().any(|a| a == "--incognito");
    let play = !private && argv.iter().any(|a| a == "--play");
    #[cfg(debug_assertions)]
    let resume = argv
        .iter()
        .find_map(|v| v.strip_prefix("--sable-resume="))
        .and_then(|s| s.parse::<u64>().ok());
    #[cfg(debug_assertions)]
    let test = resume.is_some() || argv.iter().any(|v| v == "--sable-probe");
    #[cfg(not(debug_assertions))]
    let test = false;
    let user_folder = || -> Result<PathBuf, String> {
        Ok(PathBuf::from(
            std::env::var_os("LOCALAPPDATA").ok_or("Local application data folder is missing.")?,
        )
        .join("Sable"))
    };
    #[cfg(debug_assertions)]
    let base = if test {
        probe::test_folder(resume, play)?
    } else {
        user_folder()?
    };
    #[cfg(not(debug_assertions))]
    let base = user_folder()?;
    unsafe {
        let base = if play { base.join("Play") } else { base };
        let class = if test && play {
            w!("Sable.ProbePlay")
        } else if test {
            w!("Sable.Probe")
        } else if private {
            w!("Sable.Incognito")
        } else if play {
            w!("Sable.Play")
        } else {
            w!("Sable.Window")
        };
        if !test {
            let _instance = CreateMutexW(
                None,
                false,
                if private {
                    w!("Local\\Sable.Incognito.v1")
                } else if play {
                    w!("Local\\Sable.Play.v1")
                } else {
                    w!("Local\\Sable.Windows.v1")
                },
            )
            .map_err(|e| e.to_string())?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(_instance);
                if let Ok(w) = FindWindowW(class, PCWSTR::null()) {
                    if IsIconic(w).as_bool() {
                        let _ = ShowWindow(w, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(w);
                    if private {
                        let _ = PostMessageW(Some(w), PRIVATE_TAB, WPARAM(0), LPARAM(0));
                    } else if !play && address.is_some_and(|url| !default_browser::send(w, url)) {
                        return Err("The browser could not receive this link. If Sable was updated, restart it and try again.".into());
                    }
                } else if address.is_some() && !play && !private {
                    return Err("Sable is still starting. Please open the link again.".into());
                }
                return Ok(());
            }
        }
        // Carry appearance and search choices into temporary profiles, never browsing data.
        let choices = (private || play).then(|| {
            let regular = if play {
                base.parent().unwrap_or(&base)
            } else {
                &base
            };
            let prefs = model::Prefs::load(&regular.join("Preferences.json"));
            (
                prefs.search,
                prefs.compact_tabs,
                prefs.hover_tabs,
                prefs.large_text,
                prefs.tool_names,
                prefs.keys,
            )
        });
        let scratch = if private {
            Some(private::Scratch::new(&base)?)
        } else {
            None
        };
        let base = scratch
            .as_ref()
            .map(|p| p.path().to_owned())
            .unwrap_or(base);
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
            if private {
                w!("Sable  ·  Incognito")
            } else if play {
                w!("Sable Play")
            } else {
                w!("Sable")
            },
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
        let _rich_edit = LoadLibraryExW(w!("msftedit.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
            .map_err(|e| e.to_string())?;
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            MSFTEDIT_CLASS,
            w!(""),
            WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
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
        edit::install(edit, false)?;
        let mut app = App::new(hwnd, edit, base, play, private)?;
        app.game.init(test, play, &argv);
        if let Some((search, compact, hover, large_text, tool_names, keys)) = choices {
            app.prefs.keys = keys;
            app.prefs.search = search;
            app.prefs.compact_tabs = compact;
            app.prefs.hover_tabs = hover;
            app.prefs.large_text = large_text;
            app.prefs.tool_names = tool_names;
        }
        #[cfg(debug_assertions)]
        if test && !argv.iter().any(|a| a == "--game-child") {
            app.source_root = app.base.join("SourceFixtures");
            app.probe = Some(probe::Probe::new(&app, resume.is_some()));
        }
        app.apply_theme();
        app.layout();
        app.update_address();
        app.schedule();
        let dock_on_open = app.game.wants_dock();
        DATA.with(|d| *d.borrow_mut() = Some(app));
        if !dock_on_open {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        if let Some(url) = address.filter(|_| !private) {
            if !play && DATA.with(|d| d.borrow().as_ref().is_some_and(|a| !a.home())) {
                post(hwnd, Event::Action(Action::New));
            }
            post(hwnd, Event::Action(Action::Go(url.to_owned())));
        } else {
            post(hwnd, Event::Restore);
        }
        post(hwnd, Event::Layout);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            hints::relay(&msg);
            if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
                let key = msg.wParam.0 as u32;
                // The settings window captures only its own keys. A selected
                // shortcut must never intercept input sent to the address bar.
                if settings::key_event(hwnd, &msg, key) {
                    continue;
                }
                let form = msg.hwnd != edit
                    && DATA.with(|d| {
                        d.try_borrow().is_ok_and(|s| {
                            s.as_ref().is_some_and(|a| {
                                a.panel.has_name_field()
                                    && a.popup.as_ref().and_then(|p| p.entry) == Some(msg.hwnd)
                            })
                        })
                    });
                if (msg.hwnd == edit || form) && edit::composing() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
                if (msg.hwnd == edit || form)
                    && key == 0x41
                    && GetKeyState(VK_CONTROL.0 as i32) < 0
                    && GetKeyState(VK_MENU.0 as i32) >= 0
                    && GetKeyState(VK_SHIFT.0 as i32) >= 0
                {
                    edit::select_all(msg.hwnd);
                    continue;
                }
                // Navigate search results only inside the focused popup
                // editor. The IME has already had priority above.
                let find_key = form
                    && matches!(key, 13 | 0x26 | 0x28 | 0x21 | 0x22)
                    && GetKeyState(VK_CONTROL.0 as i32) >= 0
                    && GetKeyState(VK_MENU.0 as i32) >= 0
                    && GetKeyState(VK_SHIFT.0 as i32) >= 0
                    && DATA.with(|d| {
                        d.borrow()
                            .as_ref()
                            .is_some_and(|a| a.panel == Panel::FindTabs)
                    });
                let action = match key {
                    _ if find_key => {
                        use state::finder::Command as F;
                        Some(Action::Find(match key {
                            0x26 => F::Move(-1),
                            0x28 => F::Move(1),
                            0x21 => F::Page(-1),
                            0x22 => F::Page(1),
                            _ => F::Enter,
                        }))
                    }
                    13 if form => DATA.with(|d| {
                        d.borrow().as_ref().map(|a| match a.panel {
                            Panel::FindTabs => Action::Find(state::finder::Command::Enter),
                            Panel::EditSpace(_) => Action::Organize(state::Organize::SaveSpace),
                            Panel::EditGroup(_) => Action::Organize(state::Organize::CommitGroup),
                            _ => Action::NewGroup,
                        })
                    }),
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
        // Releasing WebView2 callbacks may enqueue the last notifications.
        // Never run COM destructors while holding the queue's RefCell borrow.
        loop {
            let remaining = EVENTS.with(|d| std::mem::take(&mut *d.borrow_mut()));
            if remaining.is_empty() {
                break;
            }
            drop(remaining);
        }
    }
    Ok(())
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if screen::is_frameless(hwnd) => return LRESULT(0),
        WM_NCHITTEST if screen::is_frameless(hwnd) => {
            if let Some(hit) = screen::resize_hit(hwnd, lp) {
                return hit;
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_NOTIFY if wp.0 == 301 && lp.0 != 0 => {
            edit::rich_notify(lp);
        }
        WM_COMMAND if wp.0 & 0xffff == 301 => {
            let code = (wp.0 >> 16) as u32;
            edit::notification(code);
            if code == EN_SETFOCUS {
                post(hwnd, Event::BrowserFocus);
            }
        }
        WM_SETFOCUS => post(hwnd, Event::BrowserFocus),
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
            if DATA.with(|d| {
                d.try_borrow_mut()
                    .is_ok_and(|mut s| s.as_mut().is_some_and(App::wait_for_game))
            }) {
                return LRESULT(0);
            }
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
        WM_COPYDATA => {
            let regular = DATA.with(|d| {
                d.try_borrow()
                    .is_ok_and(|s| s.as_ref().is_some_and(|a| !a.isolated && !a.private))
            });
            if regular {
                if let Some(url) = default_browser::receive(lp) {
                    post(hwnd, Event::External(url));
                    return LRESULT(1);
                }
            }
            return LRESULT(0);
        }
        PRIVATE_TAB => {
            if DATA.with(|d| {
                d.try_borrow()
                    .is_ok_and(|d| d.as_ref().is_some_and(|a| a.private))
            }) {
                post(hwnd, Event::Action(Action::New));
            }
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
            if screen::is_frameless(hwnd) {
                let brush = CreateSolidBrush(paint::color(0x090f10));
                FillRect(dc, &ps.rcPaint, brush);
                let _ = DeleteObject(brush.into());
            }
            DATA.with(|d| {
                if let Ok(mut state) = d.try_borrow_mut() {
                    if let Some(a) = state.as_mut() {
                        a.paint(dc, ps.rcPaint);
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            DATA.with(|d| {
                if let Ok(mut data) = d.try_borrow_mut() {
                    if let Some(a) = data.as_mut() {
                        a.cancel_rail_drag();
                        if a.drag.take().is_some() {
                            post(hwnd, Event::SplitChanged);
                        }
                    }
                }
            });
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MBUTTONUP
        | WM_RBUTTONUP | WM_MOUSEWHEEL => {
            DATA.with(|d| {
                let Ok(mut state) = d.try_borrow_mut() else {
                    return;
                };
                let Some(a) = state.as_mut() else { return };
                if msg == WM_MOUSEWHEEL {
                    let step = if (wp.0 >> 16) as i16 > 0 { -2 } else { 2 };
                    if matches!(
                        a.panel,
                        Panel::Library(_)
                            | Panel::Spaces
                            | Panel::Groups(_)
                            | Panel::TabGroups
                            | Panel::Extensions
                            | Panel::Category(_)
                            | Panel::Sites
                            | Panel::Addons
                            | Panel::Tools
                            | Panel::FindTabs
                            | Panel::GameUsage
                            | Panel::Archive
                            | Panel::Sources
                    ) {
                        post(hwnd, Event::Action(Action::Scroll(step)));
                    } else if a.panel == Panel::Page && a.fullscreen.is_none() {
                        let mut point = POINT {
                            x: lp.0 as i16 as i32,
                            y: (lp.0 >> 16) as i16 as i32,
                        };
                        let _ = ScreenToClient(hwnd, &mut point);
                        if point.x >= 0
                            && point.x < (a.rail_width() as f32 * a.scale) as i32
                            && point.y >= (a.header() as f32 * a.scale) as i32
                        {
                            post(hwnd, Event::Action(Action::ScrollRail(step)));
                        } else if point.y >= 0 && point.y < (state::TOP as f32 * a.scale) as i32 {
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
                if a.tab_drag.is_some()
                    || matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONUP)
                {
                    let rail = paint::bx(0, a.header(), a.rail_width(), a.h - a.header());
                    if a.rail_input(hwnd, msg, (x, y), rail, hit.as_ref()) {
                        return;
                    }
                }
                if a.divider_input(msg, x, y) {
                    return;
                }
                if msg == WM_MOUSEMOVE && a.panel == Panel::Page && a.pressed.is_none() {
                    let peek = a.prefs.hover_tabs
                        && a.rail_width() == 56
                        && (0..56).contains(&x)
                        && y >= a.header()
                        // Don't move the two space arrows (or the close/scroll
                        // controls) out from under a pointer about to click.
                        && y < a.h - a.rail_footer();
                    if peek != a.peek_rail {
                        post(hwnd, Event::RailPeek(peek));
                    }
                }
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
                if msg == WM_LBUTTONDOWN && a.panel.floating() && hit.is_none() {
                    post(hwnd, Event::Action(Action::ExitPanel));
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
        let entered = OleInitialize(None).is_ok();
        if let Err(err) = init() {
            MessageBoxW(None, &HSTRING::from(err), w!("Sable"), MB_OK | MB_ICONERROR);
        }
        if entered {
            OleUninitialize();
        }
        GdiplusShutdown(token);
    }
}
