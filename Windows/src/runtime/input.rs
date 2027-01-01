//! Route native keyboard and pointer input. Composition is delivered before
//! browser shortcuts so that a commit cannot also submit an old address.
use super::{post, retry_missed_paints, shortcut, try_with_app, try_with_app_mut, WM_MOUSELEAVE};
use crate::{edit, hints, paint, settings, state, Action, Event, Panel};
mod pointer;
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(super) unsafe fn message_loop(hwnd: HWND, edit: HWND) {
    let mut msg = MSG::default();
    let mut pointer_state = pointer::Router::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        // Leave the entire floating subtree alone, including nested extension
        // controllers, wheel input and releases on the edge of a preview.
        let pointer = matches!(
            msg.message,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MBUTTONDOWN | WM_RBUTTONDOWN | WM_NCLBUTTONDOWN
        );
        let in_popup = msg.hwnd != hwnd
            && ((WM_MOUSEFIRST..=WM_MOUSELAST).contains(&msg.message)
                || msg.message == WM_NCLBUTTONDOWN)
            && try_with_app(|a| a.popup.as_ref().is_some_and(|p| p.owns_input(msg.hwnd)))
                .unwrap_or(false);
        if pointer && !in_popup && msg.hwnd != edit {
            try_with_app_mut(|a| a.close_addresses());
        }
        if !in_popup && pointer_state.route(hwnd, edit, &mut msg) {
            continue;
        }
        hints::relay(&msg);
        if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
            let key = msg.wParam.0 as u32;
            // The settings window captures only its own keys. A selected
            // shortcut must never intercept input sent to the address bar.
            if settings::key_event(hwnd, &msg, key) {
                continue;
            }
            let form = msg.hwnd != edit
                && try_with_app(|a| {
                    a.panel.has_name_field()
                        && a.popup.as_ref().and_then(|p| p.entry) == Some(msg.hwnd)
                })
                .unwrap_or(false);
            if (msg.hwnd == edit || form) && edit::composing() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                retry_missed_paints();
                continue;
            }
            if msg.hwnd == edit
                && matches!(key, 9 | 27 | 38 | 40 | 46)
                && GetKeyState(VK_CONTROL.0 as i32) >= 0
                && GetKeyState(VK_MENU.0 as i32) >= 0
                && GetKeyState(VK_LWIN.0 as i32) >= 0
                && GetKeyState(VK_RWIN.0 as i32) >= 0
                && try_with_app_mut(|a| a.address_key(key, GetKeyState(VK_SHIFT.0 as i32) < 0))
                    .unwrap_or(false)
            {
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
                && try_with_app(|a| a.panel == Panel::FindTabs).unwrap_or(false);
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
                13 if form => try_with_app(|a| match a.panel {
                    Panel::FindTabs => Action::Find(state::finder::Command::Enter),
                    Panel::EditSpace(_) => Action::Organize(state::Organize::SaveSpace),
                    Panel::EditGroup(_) => Action::Organize(state::Organize::CommitGroup),
                    Panel::SaveSplit => Action::SaveGroup,
                    _ => Action::NewGroup,
                }),
                13 if msg.hwnd == edit => Some(Action::Submit),
                // A modal dialog inside a document owns Escape. Browser
                // popups, Canvas gestures and fullscreen have priority in
                // shortcut(), including when a child still has focus.
                27 if msg.hwnd == hwnd || msg.hwnd == edit || form => Some(Action::ExitPanel),
                _ => shortcut(key),
            };
            if let Some(a) = action {
                post(hwnd, Event::Action(a));
                continue;
            }
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
        retry_missed_paints();
    }
}

pub(super) unsafe fn mouse(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
    try_with_app_mut(|a| {
        // Losing the final up must not leave a dock/tab drag or divider
        // capturing all subsequent clicks. A fresh down starts a new gesture.
        if a.canvas.dragging_controls() && pointer::interrupted(msg, wp) {
            a.cancel_canvas_drag();
        }
        if matches!(msg, WM_MOUSEWHEEL | WM_MOUSEHWHEEL) && a.scroll_canvas(msg, wp, lp) {
            return;
        }
        if msg == WM_MOUSEHWHEEL {
            return;
        }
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
                } else if point.y >= 0 && point.y < (state::HEADER as f32 * a.scale) as i32 {
                    post(hwnd, Event::Action(Action::Cycle(step > 0)));
                }
            }
            return;
        }
        let (x, y) = if a.on_canvas() {
            a.canvas_pointer(lp)
        } else {
            (
                (lp.0 as i16 as f32 / a.scale) as i32,
                ((lp.0 >> 16) as i16 as f32 / a.scale) as i32,
            )
        };
        let hit = if msg == WM_MOUSELEAVE {
            None
        } else {
            a.hits
                .iter()
                .rev()
                .find(|(r, _)| r.has(x, y))
                .map(|(_, action)| action.clone())
        };
        if a.canvas_input(msg, x, y, hit.as_ref()) {
            return;
        }
        #[cfg(debug_assertions)]
        if msg == WM_MOUSEMOVE {
            if let Some(probe) = &mut a.probe {
                probe.check_grip_hint(&a.hints, a.canvas.highlighted_grip(x));
            }
        }
        if a.tab_drag.is_some() || matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONUP) {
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
        if matches!(
            msg,
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP
        ) {
            let down = msg == WM_LBUTTONDOWN || msg == WM_MOUSEMOVE && wp.0 & 1 != 0;
            a.move_light((msg != WM_MOUSELEAVE).then_some((x, y)), down);
        }
        if hit != a.hover {
            let toolbar = |item: &Option<Action>| {
                item.as_ref().is_none_or(|act| {
                    a.hits
                        .iter()
                        .rev()
                        .find(|(_, id)| id == act)
                        .is_some_and(|(r, _)| r.y >= 0 && r.y + r.h <= state::HEADER)
                })
            };
            let only_top =
                a.player.is_none() && a.fullscreen.is_none() && toolbar(&a.hover) && toolbar(&hit);
            a.hover = hit.clone();
            if only_top {
                a.refresh_toolbar(0, a.w + 2);
            } else {
                a.refresh();
            }
        }
        if msg == WM_LBUTTONDOWN && a.panel.floating() && !a.profiles_pinned && hit.is_none() {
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
}
