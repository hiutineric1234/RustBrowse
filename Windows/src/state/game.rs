//! The ordinary window and the Play window keep separate UI threads,
//! Chromium data directories, jobs and renderers. Only the game process
//! changes its own parent. Messages carry window identities, never pointers.
mod docking;
mod launch;
mod peer;

use super::*;
pub use peer::{Peer, Signal, MESSAGE, USAGE_REPORT};
use std::process::Child;

struct Pending {
    child: Child,
    source_id: Option<u64>,
    ticket: u64,
    url: String,
    left: bool,
    layout: Option<split::Node>,
    since: Instant,
}
struct Attachment {
    space: u32,
    since: Instant,
    layout: Option<split::Node>,
}
struct Dock {
    parent: Peer,
    previous: WINDOWPLACEMENT,
    style: isize,
    was_borderless: bool,
    hidden: bool,
}
#[derive(Default)]
pub struct Bridge {
    pub test: bool,
    // Browser side
    pending: Option<Pending>,
    pub peer: Option<Peer>,
    attach: Option<Attachment>,
    pub paired: bool,
    last_rect: Option<RECT>,
    last_signal: Option<Signal>,
    closing: Option<Instant>,
    detaching: Option<Instant>,
    // Play side
    initial: Option<Peer>,
    owner: Option<Peer>,
    staged: Option<Instant>,
    dock: Option<Dock>,
}
impl Bridge {
    pub fn docked(&self) -> bool {
        self.dock.is_some()
    }
    pub fn hidden(&self) -> bool {
        self.dock.as_ref().is_some_and(|d| d.hidden)
    }
    pub fn init(&mut self, test: bool, play: bool, argv: &[String]) {
        self.test = test;
        if !play {
            return;
        }
        self.initial = argv
            .iter()
            .find_map(|a| a.strip_prefix("--browser-hwnd=")?.parse::<usize>().ok())
            .and_then(|v| Peer::check(HWND(v as _), false, test));
        self.owner = self.initial;
        // Only a direct dock needs to start hidden. A browser handoff by
        // itself is a normal resizable window, including its first load.
        self.staged = (self.initial.is_some() && argv.iter().any(|arg| arg == "--dock-play"))
            .then(Instant::now);
    }
    pub fn poll_delay(&self) -> Option<u32> {
        #[cfg(debug_assertions)]
        if self.test && self.owner.is_some() {
            return Some(1000);
        }
        if self.pending.is_some()
            || self.attach.is_some()
            || self.closing.is_some()
            || self.staged.is_some()
            || self.detaching.is_some()
        {
            Some(300)
        } else if self.paired {
            Some(1900)
        } else {
            None
        }
    }
    pub fn wants_dock(&self) -> bool {
        self.staged.is_some()
    }
    pub(super) fn source_navigated(&mut self, ticket: u64) {
        if let Some(request) = self
            .pending
            .as_mut()
            .filter(|p| p.ticket == ticket && p.layout.is_none())
        {
            // A reload can keep both its URL and WebView ticket.
            request.source_id = None;
        }
    }
    pub fn opening(&self) -> bool {
        self.pending.is_some() || self.attach.is_some()
    }
    pub(super) fn existing(&self) -> Option<Peer> {
        if let Some(peer) = self.peer.filter(|p| p.alive()) {
            return Some(peer);
        }
        if self.test {
            return None;
        }
        let hwnd = unsafe { FindWindowW(w!("SableCanvas.Play"), PCWSTR::null()).ok()? };
        Peer::check(hwnd, true, false)
    }
}

impl App {
    pub(crate) fn afk_available(&self) -> bool {
        self.isolated && !self.game.docked() && self.game.staged.is_none()
    }

    pub fn wait_for_game(&mut self) -> bool {
        if (self.game.paired || self.game.attach.is_some())
            && self.game.peer.is_some_and(|peer| peer.alive())
        {
            self.game.closing.get_or_insert_with(Instant::now);
            if self.game.paired {
                self.request_popout();
            }
            self.schedule();
            return true;
        }
        false
    }
    pub(super) fn poll_game(&mut self, now: Instant) {
        #[cfg(debug_assertions)]
        if self.game.test && self.isolated && self.game.owner.is_some_and(|p| !p.alive()) {
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        if self.game.staged.is_some_and(|at| {
            now.saturating_duration_since(at) > Duration::from_secs(8)
                || self.game.owner.is_none_or(|p| !p.alive())
        }) {
            self.reveal_game();
        }
        if let Some(pending) = &mut self.game.pending {
            if pending.child.try_wait().ok().flatten().is_some()
                || now.duration_since(pending.since) > Duration::from_secs(60)
            {
                self.game.pending = None;
                self.notice("Could not confirm the Play window. Your original page was kept.");
                self.refresh();
            }
        }
        if self
            .game
            .attach
            .as_ref()
            .is_some_and(|request| now.duration_since(request.since) > Duration::from_secs(8))
        {
            self.game.attach = None;
            if let Some(peer) = self.game.peer {
                peer.send(self.hwnd, Signal::Standalone);
                peer.send(self.hwnd, Signal::Detach);
            }
            self.notice("Docking did not finish. Play will stay separate.");
            self.refresh();
        }
        if (self.game.paired || self.game.closing.is_some())
            && self.game.peer.is_none_or(|peer| !peer.alive())
        {
            self.game.peer = None;
            self.forget_dock();
        } else if self
            .game
            .closing
            .or(self.game.detaching)
            .is_some_and(|at| now.saturating_duration_since(at) > Duration::from_secs(6))
        {
            self.game.closing = None;
            self.game.detaching = None;
            self.notice("Play is busy. Try popping it out again.");
            self.refresh();
        }
    }
    pub(super) fn notify_game_close(&mut self) {
        if let Some(owner) = self.game.owner {
            owner.send(self.hwnd, Signal::Closed);
        }
    }
    pub(crate) fn notify_options_changed(&self) {
        let peer = if self.isolated {
            self.game.owner.filter(|p| p.alive()).or_else(|| {
                if self.game.test {
                    return None;
                }
                let hwnd = unsafe { FindWindowW(w!("SableCanvas.Window"), PCWSTR::null()).ok()? };
                Peer::check(hwnd, false, false)
            })
        } else {
            self.game.existing()
        };
        if let Some(peer) = peer {
            peer.send(self.hwnd, Signal::ReloadOptions);
        }
    }
    pub(super) fn game_signal(&mut self, signal: Signal, other: HWND) {
        use Signal::*;
        if self.private {
            return;
        }
        if signal == Usage {
            if self.isolated {
                if let Some(peer) = Peer::check(other, false, self.game.test) {
                    let report = self.play_report();
                    let word = usage::pack(report, self.player.as_ref().map(|p| p.mode));
                    unsafe {
                        let _ = PostMessageW(
                            Some(peer.hwnd),
                            USAGE_REPORT,
                            WPARAM(word),
                            LPARAM(self.hwnd.0 as isize),
                        );
                    }
                }
            }
            return;
        }
        if signal == ReloadOptions {
            // Only a notification, never accept settings bytes over IPC.
            if Peer::check(other, !self.isolated, self.game.test).is_none() {
                return;
            }
            if self.isolated {
                self.prefs.read_play_interface(&self.base);
                if let Some(player) = &mut self.player {
                    if let Err(e) = player.reload_options(&self.base) {
                        self.notice(e);
                    }
                    self.layout();
                }
            } else if let Some(w) = &mut self.settings {
                w.refresh_play(&self.base);
            }
            return;
        }
        if self.isolated {
            if signal == Standalone
                && self
                    .game
                    .owner
                    .is_some_and(|p| p.hwnd == other && p.alive())
            {
                self.reveal_game();
            } else if signal == Attach {
                if let Some(peer) = Peer::check(other, false, self.game.test) {
                    let result = if self.attach_to(peer) {
                        Attached
                    } else {
                        self.reveal_game();
                        Refused
                    };
                    if !peer.send(self.hwnd, result) && result == Attached {
                        self.pop_out();
                    }
                }
            } else if let Some(dock) = self
                .game
                .dock
                .as_mut()
                .filter(|d| d.parent.hwnd == other && d.parent.alive())
            {
                match signal {
                    Detach => {
                        self.pop_out();
                    }
                    ConfirmClose if !dock.hidden => {
                        // The host can ask, never silently close a game.
                        self.set_panel(Panel::LeavePlay);
                    }
                    Focused | Hidden | Background => {
                        dock.hidden = signal == Hidden;
                        self.active = signal == Focused;
                        self.layout();
                        if self.active {
                            self.focus_web();
                        }
                    }
                    _ => {}
                }
            }
            return;
        }
        if matches!(signal, Ready | Failed) {
            if let Some(peer) = Peer::check(other, true, self.game.test) {
                self.accept_launch(peer, signal == Ready);
            }
            self.refresh();
            return;
        }
        let Some(peer) = self.game.peer.filter(|p| p.hwnd == other) else {
            return;
        };
        match signal {
            Attached if peer.alive() => self.finish_dock(peer),
            Detached => self.forget_dock(),
            Closed => {
                self.game.peer = None;
                self.forget_dock();
            }
            Refused if self.game.paired => {
                self.game.closing = None;
                self.game.detaching = None;
                self.notice("Windows could not separate Play. Your game is still open.");
                self.refresh();
            }
            Refused => {
                self.game.attach = None;
                if self.game.closing.take().is_some() {
                    unsafe {
                        let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                    return;
                }
                self.notice("Play could not dock safely. Your game is still in its own window.");
                self.refresh();
            }
            NextPane | PreviousPane
                if self.game.paired
                    && self.game.detaching.is_none()
                    && self.game.last_rect.is_some()
                    && peer.alive()
                    && self.can_cycle_panes() =>
            {
                self.cycle_pane(split::Pane::Play, signal == NextPane);
            }
            Focused if self.game.paired && self.game.last_rect.is_some() => {
                self.game.last_signal = Some(Focused);
                let moved = self.promote_pane(split::Pane::Play);
                if self.panel.floating() {
                    self.set_panel(Panel::Page);
                } else if moved {
                    self.layout();
                }
            }
            _ => {}
        }
    }
}
