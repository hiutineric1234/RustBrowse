//! Start a dedicated Play process and complete the handoff once the peer
//! confirms the source page loaded. The original tab remains available on failure.
use super::*;
use sable_core::split::Pane;
use std::process::Command;

impl App {
    pub(in crate::state) fn start_game(&mut self, left: bool) {
        self.launch_play(left, None);
    }

    /// Only an explicit Open from Saved may reuse the current or last Play
    /// window. Do not send the browsing tab's URL or suspend its controller.
    pub(in crate::state) fn resume_split_game(&mut self, layout: split::Node) {
        self.launch_play(true, Some(layout));
    }

    fn launch_play(&mut self, left: bool, layout: Option<split::Node>) {
        self.set_panel(Panel::Page);
        if self.private || self.isolated || self.player.is_some() {
            return;
        }
        if self.game.opening() {
            self.notice("Play is still starting.");
            return;
        }
        if self.game.paired {
            if !left {
                self.request_popout();
            } else if self.split_tree().is_some_and(|t| t.contains(Pane::Play)) {
                self.notice("Play is already in this split.");
            } else {
                self.notice("Pop Play out of its other space before docking it here.");
            }
            return;
        }
        if left
            && self
                .split_tree()
                .is_some_and(|tree| tree.count() >= split::MAX)
        {
            self.notice("Remove a pane before adding Play.");
            return;
        }
        if let Some(peer) = self.game.existing() {
            self.game.peer = Some(peer);
            if left {
                self.request_dock(peer, layout);
            } else {
                peer.focus();
                self.notice("Play is already running. Your game was kept open.");
            }
            return;
        }
        if self.prefs.mode == Mode::Lite {
            self.set_panel(Panel::EngineDefaults);
            self.notice("Play needs Chromium. Choose Auto to enable it.");
            return;
        }
        let source = self.current();
        if layout.is_none() && !self.home() && (!web(&source.url) || sensitive(&source.url)) {
            self.notice("Finish signing in and open the game's regular address first.");
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            self.notice("Sable could not locate the game executable.");
            return;
        };
        let mut command = Command::new(exe);
        command
            .arg("--play")
            .arg(format!("--browser-hwnd={}", self.hwnd.0 as usize));
        if left {
            command.arg("--dock-play");
        }
        #[cfg(debug_assertions)]
        if self.game.test {
            // Share the test profile's Play subfolder, just like the release.
            // Never open a personal profile from a debug probe.
            if let Some(id) = self
                .base
                .file_name()
                .and_then(|p| p.to_str())
                .and_then(|p| p.strip_prefix("profile-"))
                .and_then(|p| p.parse::<u64>().ok())
                .filter(|_| self.base.join("Session.json").is_file())
            {
                command.arg(format!("--sable-resume={id}"));
            }
            command.arg("--sable-probe").arg("--game-child");
        }
        if layout.is_none() && !source.url.is_empty() {
            command.arg(&source.url);
        }
        match command.spawn() {
            Ok(child) => {
                self.game.pending = Some(Pending {
                    child,
                    source_id: Some(source.id),
                    ticket: source.ticket,
                    url: source.url.clone(),
                    left,
                    layout,
                    since: Instant::now(),
                });
                self.notice("Opening Play with its own sign-in…");
            }
            Err(e) => self.notice(format!("Could not start Play. {e}")),
        }
    }
    pub(in crate::state) fn game_loaded(&mut self, ok: bool) {
        if !self.isolated {
            return;
        }
        if let Some(owner) = self.game.initial.take() {
            if !owner.send(self.hwnd, if ok { Signal::Ready } else { Signal::Failed }) || !ok {
                self.reveal_game();
            }
        }
        // document_loaded already honours the user's explicit full-screen
        // preference. A successful handoff must not change the window mode.
    }
    // A direct dock starts hidden. Always give it a usable standalone
    // window if loading, the browser or the docking handshake fails.
    pub(super) fn reveal_game(&mut self) {
        if self.game.staged.take().is_some() && !self.game.docked() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.layout();
        }
    }
    pub(super) fn accept_launch(&mut self, peer: Peer, success: bool) {
        let Some(pending) = self.game.pending.as_ref() else {
            return;
        };
        if pending.child.id() != peer.pid {
            return;
        }
        let pending = self.game.pending.take().unwrap();
        self.game.peer = Some(peer);
        if !success {
            self.notice("Play could not finish loading. Your original page is still open.");
            return;
        }
        // Do not disturb a page or selection that changed while Play started.
        let current = self.current();
        if self.player.is_some()
            || self.panel != Panel::Page
            || self.fullscreen.is_some()
            || Some(current.id) != pending.source_id
            || (pending.layout.is_none()
                && (current.ticket != pending.ticket || current.url != pending.url))
            || edit::modified(self.edit)
        {
            peer.send(self.hwnd, Signal::Standalone);
            self.notice("Play is ready in its own window.");
            return;
        }
        let mut layout = pending.layout;
        if layout.is_none() && !current.url.is_empty() {
            let space = current.space;
            let source = Pane::Tab(current.id);
            let group = &current.group;
            let existing = self.split_tree();
            let reserved = self.background_panes(space);
            // Keep the other half of this split in view. Never borrow an
            // unrelated saved/live set as the destination of a Play launch.
            let next = self
                .tabs
                .iter()
                .enumerate()
                .filter(|(i, t)| {
                    *i != self.sel && t.space == space && t.parked.is_none() && !t.held_for_game
                })
                .filter(|(_, t)| !reserved.contains(&t.id))
                .min_by_key(|(i, t)| {
                    (
                        !existing.is_some_and(|tree| tree.contains(Pane::Tab(t.id))),
                        &t.group != group,
                        i.abs_diff(self.sel),
                    )
                })
                .map(|(i, _)| i);
            // If Play takes over a page in Main + sides, retain the exact
            // geometry, including the name and the last two-pane divider.
            if pending.left && current.page.is_some() {
                if let Some(tree) = existing.filter(|t| t.follows_focus() && t.contains(source)) {
                    layout = tree.remap(&|p| Some(if p == source { Pane::Play } else { p }));
                }
            }
            let t = &mut self.tabs[self.sel];
            if let Some(page) = &mut t.page {
                let _ = page.mute(true);
                t.parked = Some(Profile::Pause);
                t.held_for_game = true;
            }
            if let Some(i) = next {
                self.select_restored(i);
            } else {
                self.new_tab();
            }
            self.store_tabs();
        }
        if pending.left {
            self.request_dock(peer, layout);
        } else {
            self.notice("Play opened separately. Select the original tab to return to it.");
        }
    }
}
