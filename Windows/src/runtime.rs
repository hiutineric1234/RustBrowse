//! UI thread and native event queue. Only this module drives App::event.
//! Keep the queue borrowed for a single push or pop, never across a callback.
mod input;
mod startup;
mod window;

use crate::{keys, paint, Action, App, Event};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::{
            Gdi::InvalidateRect,
            GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput},
        },
        System::Ole::{OleInitialize, OleUninitialize},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const DISPATCH: u32 = WM_APP + 73;
pub(crate) const SERVO_LOCATION: u32 = WM_APP + 74;
const PRIVATE_TAB: u32 = WM_APP + 75;
pub(crate) const WM_MOUSELEAVE: u32 = 0x02a3;
thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static QUEUED: Cell<bool> = const { Cell::new(false) };
    static MISSED_PAINTS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

/// Native controls can receive synchronous messages before startup, after
/// shutdown, or while a command holds a mutable borrow of the window.
pub(crate) fn try_with_app<T>(read: impl FnOnce(&App) -> T) -> Option<T> {
    APP.with(|slot| slot.try_borrow().ok()?.as_ref().map(read))
}

pub(crate) fn try_with_app_mut<T>(update: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|slot| slot.try_borrow_mut().ok()?.as_mut().map(update))
}

fn release_app() {
    // Destruction may reenter the window procedure. Release the guard first.
    let app = APP.with(|slot| slot.try_borrow_mut().ok()?.take());
    drop(app);
}

// Win32 can synchronously send WM_PAINT from ShowWindow, SetWindowPos or
// a nested message pump. BeginPaint validates the region even if the action
// currently owns App. Retry only that surface once the outer message returns.
// Re-invalidating inside WM_PAINT could spin inside a modal message loop.
pub(crate) fn paint_with_app(hwnd: HWND, draw: impl FnOnce(&mut App)) {
    APP.with(|d| match d.try_borrow_mut() {
        Ok(mut data) => {
            if let Some(app) = data.as_mut() {
                draw(app);
            }
        }
        Err(_) => MISSED_PAINTS.with_borrow_mut(|pending| {
            if !pending.contains(&hwnd) {
                pending.push(hwnd);
            }
        }),
    });
}

fn retry_missed_paints() {
    MISSED_PAINTS.with_borrow_mut(|pending| {
        if pending.is_empty() {
            return;
        }
        APP.with_borrow(|d| {
            let Some(app) = d else {
                pending.clear();
                return;
            };
            // A dialog or fullscreen strip may have closed during the action.
            let current = [
                Some(app.hwnd),
                app.settings.as_ref().map(|w| w.hwnd),
                app.popup.as_ref().map(|w| w.hwnd),
                app.fullscreen.as_ref().map(|w| w.exit_control()),
            ];
            for hwnd in pending.drain(..) {
                if current.contains(&Some(hwnd)) {
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
            }
        });
    });
}

pub(crate) fn post(hwnd: HWND, event: Event) {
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
pub(crate) fn shortcut(key: u32) -> Option<Action> {
    try_with_app(|app| {
        if key == 0x1b {
            return (app.panel.floating()
                || app.fullscreen.is_some() && !app.video
                || app.on_canvas() && app.canvas.moving())
            .then_some(Action::ExitPanel);
        }
        app.prefs
            .key_action(keys::Chord::read(key))
            .filter(|action| match action {
                Action::JumpTab(_) => !app.isolated && app.player.is_none(),
                Action::CyclePane(_) => app.can_cycle_panes(),
                _ => !action.requires_standalone_play() || app.afk_available(),
            })
    })
    .flatten()
}

fn dispatch_next(hwnd: HWND) {
    try_with_app_mut(|app| {
        let event = EVENTS.with_borrow_mut(VecDeque::pop_front);
        if let Some(event) = event {
            app.event(event);
        }
    });
    QUEUED.with(|q| q.set(false));
    if EVENTS.with(|q| !q.borrow().is_empty()) {
        request_dispatch(hwnd);
    }
}

fn shutdown() {
    release_app();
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

pub(crate) fn run() {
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
        if let Err(err) = startup::init() {
            MessageBoxW(None, &HSTRING::from(err), w!("Sable"), MB_OK | MB_ICONERROR);
        }
        paint::release_tab_fonts();
        if entered {
            OleUninitialize();
        }
        GdiplusShutdown(token);
    }
}
