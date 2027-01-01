//! Parent, position, and detach the Play window. These transitions are
//! coordinated with the owning process, including restoration on shutdown.
use super::*;
use crate::paint::ToPixels;
use sable_core::split::{Axis, Node, Pane, Plan};

impl App {
    pub(super) fn request_dock(&mut self, peer: Peer, layout: Option<Node>) {
        if peer.send(self.hwnd, Signal::Attach) {
            self.game.attach = Some(Attachment {
                space: self.current().space,
                since: Instant::now(),
                layout,
            });
        } else {
            self.notice("The Play window is no longer available.");
        }
    }
    pub(in crate::state) fn ask_to_close_play(&self, pid: u32) {
        if self.game.paired
            && self.game.last_rect.is_some()
            && self.game.detaching.is_none()
            && self.split_tree().is_some_and(|t| t.contains(Pane::Play))
        {
            if let Some(peer) = self.game.peer.filter(|p| p.pid == pid) {
                peer.send(self.hwnd, Signal::ConfirmClose);
            }
        }
    }
    pub(super) fn request_popout(&mut self) {
        if self.game.detaching.is_some() {
            return;
        }
        if let Some(peer) = self.game.peer.filter(|p| p.alive()) {
            self.game.detaching = peer.send(self.hwnd, Signal::Detach).then(Instant::now);
        }
    }
    pub(super) fn finish_dock(&mut self, peer: Peer) {
        let Some(Attachment { space, layout, .. }) = self.game.attach.take() else {
            peer.send(self.hwnd, Signal::Detach);
            return;
        };
        if self.game.closing.is_some()
            || self.current().space != space
            || self.split_tree().is_some_and(|t| t.count() >= split::MAX)
            || self.player.is_some()
        {
            peer.send(self.hwnd, Signal::Detach);
            return;
        }
        if unsafe { GetParent(peer.hwnd).ok() } != Some(self.hwnd) {
            return;
        }
        let tree = if let Some(desired) = layout {
            // A switch or close while the other process was starting must
            // never displace a different split or resurrect a removed tab.
            let previous = desired.remap(&|p| (p != Pane::Play).then_some(p));
            let current = self
                .split_tree()
                .cloned()
                .unwrap_or(Node::Leaf(Pane::Tab(self.current().id)));
            if previous.as_ref() != Some(&current) {
                peer.send(self.hwnd, Signal::Detach);
                return;
            }
            desired
        } else {
            let follow = self.main_split();
            let mut right = self
                .splits
                .remove(&space)
                .unwrap_or(Node::Leaf(Pane::Tab(self.current().id)));
            let title = right.title().map(str::to_owned);
            right.set_title(None);
            right.freeze(self.split_bounds());
            let mut tree = Node::pair(Axis::Across, Node::Leaf(Pane::Play), right);
            tree.set_title(title);
            if follow {
                tree.arrange_main(Pane::Play);
            }
            tree
        };
        self.pending_main_split = None;
        self.splits.insert(space, tree);
        self.game.paired = true;
        self.game.detaching = None;
        self.game.last_rect = None;
        self.game.last_signal = None;
        self.toast = None;
        self.layout();
        self.store_tabs();
    }
    pub(super) fn forget_dock(&mut self) {
        self.game.paired = false;
        self.game.attach = None;
        self.game.detaching = None;
        self.game.last_rect = None;
        self.game.last_signal = None;
        self.remove_play_pane();
        self.layout();
        self.store_tabs();
        if self.game.closing.take().is_some() {
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// Closing a docked game must release its child process and notify the
    /// host through the normal WM_CLOSE path. No browser tab is destroyed.
    pub(in crate::state) fn close_dock(&self) {
        if self.isolated && self.game.docked() {
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub(super) fn attach_to(&mut self, parent: Peer) -> bool {
        if !self.isolated || self.game.docked() || !parent.alive() {
            return false;
        }
        unsafe {
            if !AreDpiAwarenessContextsEqual(
                GetWindowDpiAwarenessContext(parent.hwnd),
                GetWindowDpiAwarenessContext(self.hwnd),
            )
            .as_bool()
            {
                return false;
            }
            let was_borderless = self.fullscreen.as_ref().is_some_and(|s| s.borderless);
            self.set_full(false);
            self.set_panel(Panel::Page);
            let mut previous = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if GetWindowPlacement(self.hwnd, &mut previous).is_err() {
                return false;
            }
            if IsIconic(self.hwnd).as_bool() || IsZoomed(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            SetWindowLongPtrW(
                self.hwnd,
                GWL_STYLE,
                (WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN).0 as isize,
            );
            // An unowned top level has a null previous parent even on success.
            let _ = SetParent(self.hwnd, Some(parent.hwnd));
            if GetParent(self.hwnd).ok() != Some(parent.hwnd) {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                let _ = SetWindowPlacement(self.hwnd, &previous);
                if was_borderless {
                    self.enter_screen(true);
                }
                return false;
            }
            if self.game.staged.take().is_some() {
                previous.showCmd = SW_SHOWNORMAL.0 as u32;
            }
            self.timer_voice.stop();
            self.game.dock = Some(Dock {
                parent,
                previous,
                style,
                was_borderless,
                hidden: true,
            });
            self.game.owner = Some(parent);
            self.active = false;
            let _ = SetWindowPos(
                self.hwnd,
                None,
                0,
                0,
                1,
                1,
                SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
            self.layout();
            true
        }
    }
    pub(in crate::state) fn pop_out(&mut self) -> bool {
        let Some(dock) = self.game.dock.take() else {
            return true;
        };
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = SetParent(self.hwnd, None);
            if GetParent(self.hwnd).ok() == Some(dock.parent.hwnd) {
                self.game.dock = Some(dock);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.notice("Windows could not separate the game.");
                if let Some(d) = &self.game.dock {
                    d.parent.send(self.hwnd, Signal::Refused);
                }
                return false;
            }
            SetWindowLongPtrW(self.hwnd, GWL_STYLE, dock.style);
            let _ = SetWindowPlacement(self.hwnd, &dock.previous);
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.active = true;
        self.set_panel(Panel::Page);
        self.update_address();
        if dock.was_borderless && self.current().live() {
            self.enter_screen(true);
        }
        self.focus_web();
        #[cfg(debug_assertions)]
        if self.game.test
            && unsafe { GetParent(self.hwnd).is_err() && IsWindowVisible(self.hwnd).as_bool() }
        {
            let _ = std::fs::write(
                self.base.join("detached.txt"),
                std::process::id().to_string(),
            );
        }
        dock.parent.send(self.hwnd, Signal::Detached);
        true
    }
    fn game_visibility(&mut self, signal: Signal) {
        if !self.game.paired || self.game.last_signal == Some(signal) {
            return;
        }
        if let Some(peer) = self.game.peer {
            if peer.send(self.hwnd, signal) {
                self.game.last_signal = Some(signal);
            }
        }
    }
    pub(in crate::state) fn place_game(&mut self, plan: Option<&Plan>, visible: bool) {
        if !self.game.paired || self.game.detaching.is_some() {
            return;
        }
        let Some(peer) = self.game.peer.filter(|p| p.alive()) else {
            return;
        };
        if !self.has_play_pane() {
            self.request_popout();
            return;
        }
        let Some(area) = plan.and_then(|p| p.cell(Pane::Play)).filter(|_| visible) else {
            if self.game.last_rect.take().is_some() {
                unsafe {
                    let _ = ShowWindowAsync(peer.hwnd, SW_HIDE);
                }
            }
            self.game_visibility(Signal::Hidden);
            return;
        };
        let bounds = area.pixels(self.scale);
        if self.game.last_rect != Some(bounds) {
            unsafe {
                if GetParent(peer.hwnd).ok() != Some(self.hwnd) {
                    return;
                }
                let _ = SetWindowPos(
                    peer.hwnd,
                    None,
                    bounds.left,
                    bounds.top,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
                );
            }
            self.game.last_rect = Some(bounds);
        }
        if self.game.last_signal.is_none() || self.game.last_signal == Some(Signal::Hidden) {
            self.game_visibility(Signal::Background);
        }
    }
    /// The child knows no browser tab IDs. Only a direction crosses the
    /// existing window pair. The browser resolves it in the current split.
    pub(in crate::state) fn leave_play_pane_by_key(&self, forward: bool) {
        if !self.can_cycle_panes() {
            return;
        }
        if let Some(dock) = self.game.dock.as_ref().filter(|dock| dock.parent.alive()) {
            let signal = if forward {
                Signal::NextPane
            } else {
                Signal::PreviousPane
            };
            dock.parent.send(self.hwnd, signal);
        }
    }
    pub(in crate::state) fn focus_play_pane(&mut self) {
        if self.game.paired && self.game.last_rect.is_some() {
            self.game_visibility(Signal::Focused);
        }
    }
    pub(in crate::state) fn activate_game(&mut self, yes: bool) {
        if self.game.paired && self.game.last_rect.is_some() && !yes {
            self.game_visibility(Signal::Background);
        }
    }
    pub(in crate::state) fn game_focus(&mut self, ticket: u64) {
        if self.game.paired && self.game.last_rect.is_some() && self.tab_index(ticket).is_some() {
            self.game_visibility(Signal::Background);
        } else if let Some(dock) = &self.game.dock {
            if !dock.hidden && self.current().ticket == ticket {
                dock.parent.send(self.hwnd, Signal::Focused);
                self.active = true;
                self.apply_game_budget();
            }
        }
    }
}
