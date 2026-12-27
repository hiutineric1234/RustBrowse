//! The ordinary window and the Play window keep separate UI threads,
//! Chromium data directories, jobs and renderers. Only the game process
//! changes its own parent. Messages carry window identities, never pointers.
use super::*;
use crate::split::{Axis, Node, Pane, Plan};
use std::process::{Child, Command};
use windows::{core::PWSTR, Win32::System::Threading::*};

pub const MESSAGE: u32 = WM_APP + 76;
pub const USAGE_REPORT: u32 = WM_APP + 78;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Signal {
    Ready,
    Failed,
    Attach,
    Attached,
    Detach,
    Detached,
    Closed,
    Focused,
    Background,
    Hidden,
    Refused,
    Standalone,
    ReloadOptions,
    Usage,
}
impl Signal {
    pub fn from_word(value: usize) -> Option<Self> {
        use Signal::*;
        [
            Ready,
            Failed,
            Attach,
            Attached,
            Detach,
            Detached,
            Closed,
            Focused,
            Background,
            Hidden,
            Refused,
            Standalone,
            ReloadOptions,
            Usage,
        ]
        .get(value)
        .copied()
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Peer {
    pub hwnd: HWND,
    pub pid: u32,
}
impl Peer {
    fn check(window: HWND, game: bool, test: bool) -> Option<Self> {
        if window.is_invalid() {
            return None;
        }
        unsafe {
            let class = match (test, game) {
                (false, false) => "Sable.Window",
                (false, true) => "Sable.Play",
                (true, false) => "Sable.Probe",
                (true, true) => "Sable.ProbePlay",
            };
            let mut name = [0u16; 64];
            let n = GetClassNameW(window, &mut name);
            if n <= 0 || String::from_utf16_lossy(&name[..n as usize]) != class {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&mut pid));
            if pid == std::process::id() || pid == 0 {
                return None;
            }
            // A different executable cannot become the game or browser host by
            // choosing the same window class or sending a launch flag.
            fn image(handle: HANDLE) -> Option<Vec<u16>> {
                let mut path = vec![0u16; 32768];
                let mut n = path.len() as u32;
                unsafe {
                    QueryFullProcessImageNameW(
                        handle,
                        PROCESS_NAME_WIN32,
                        PWSTR(path.as_mut_ptr()),
                        &mut n,
                    )
                    .ok()?;
                }
                path.truncate(n as usize);
                Some(path)
            }
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let other = image(handle);
            let _ = CloseHandle(handle);
            if other? != image(GetCurrentProcess())? {
                return None;
            }
            Some(Self { hwnd: window, pid })
        }
    }
    pub fn alive(self) -> bool {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(self.hwnd, Some(&mut pid));
        }
        pid == self.pid
    }
    pub(super) fn send(self, from: HWND, signal: Signal) -> bool {
        self.alive()
            && unsafe {
                PostMessageW(
                    Some(self.hwnd),
                    MESSAGE,
                    WPARAM(signal as usize),
                    LPARAM(from.0 as isize),
                )
                .is_ok()
            }
    }
    fn focus(self) {
        if !self.alive() {
            return;
        }
        unsafe {
            if IsIconic(self.hwnd).as_bool() {
                let _ = ShowWindowAsync(self.hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
}
struct Pending {
    child: Child,
    source_id: Option<u64>,
    ticket: u64,
    url: String,
    left: bool,
    since: Instant,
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
    attach: Option<(u32, Instant)>,
    pub paired: bool,
    last_rect: Option<RECT>,
    last_signal: Option<Signal>,
    closing: Option<Instant>,
    detaching: Option<Instant>,
    // Play side
    initial: Option<Peer>,
    owner: Option<Peer>,
    start_borderless: bool,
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
        self.start_borderless =
            self.initial.is_some() && !argv.iter().any(|arg| arg == "--dock-play");
        self.staged = self.wants_dock().then(Instant::now);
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
        self.initial.is_some() && !self.start_borderless
    }
    pub(super) fn source_navigated(&mut self, ticket: u64) {
        if let Some(request) = self.pending.as_mut().filter(|p| p.ticket == ticket) {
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
        let hwnd = unsafe { FindWindowW(w!("Sable.Play"), PCWSTR::null()).ok()? };
        Peer::check(hwnd, true, false)
    }
}
impl App {
    pub(super) fn start_game(&mut self, left: bool) {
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
                self.request_dock(peer);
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
        if !self.home() && (!web(&source.url) || sensitive(&source.url)) {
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
        if !source.url.is_empty() {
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
                    since: Instant::now(),
                });
                self.notice("Opening Play with its own sign-in…");
            }
            Err(e) => self.notice(format!("Could not start Play. {e}")),
        }
    }
    pub(super) fn game_loaded(&mut self, ok: bool) {
        if !self.isolated {
            return;
        }
        if let Some(owner) = self.game.initial.take() {
            if !owner.send(self.hwnd, if ok { Signal::Ready } else { Signal::Failed }) || !ok {
                self.reveal_game();
            }
        }
        if ok
            && !self.home()
            && std::mem::take(&mut self.game.start_borderless)
            && self.fullscreen.is_none()
            && !self.game.docked()
            && self.panel == Panel::Page
        {
            self.enter_screen(true);
        }
    }
    // A direct dock starts hidden. Always give it a usable standalone
    // window if loading, the browser or the docking handshake fails.
    fn reveal_game(&mut self) {
        if self.game.staged.take().is_some() && !self.game.docked() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.layout();
        }
    }
    fn accept_launch(&mut self, peer: Peer, success: bool) {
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
            || current.ticket != pending.ticket
            || current.url != pending.url
            || edit::modified(self.edit)
        {
            peer.send(self.hwnd, Signal::Standalone);
            self.notice("Play is ready in its own window.");
            return;
        }
        if !current.url.is_empty() {
            let space = current.space;
            let group = current.group.clone();
            let t = &mut self.tabs[self.sel];
            if let Some(page) = &mut t.page {
                let _ = page.mute(true);
                t.parked = Some(Profile::Pause);
                t.held_for_game = true;
            }
            let next = self
                .tabs
                .iter()
                .enumerate()
                .filter(|(i, t)| *i != self.sel && t.space == space && t.parked.is_none())
                .min_by_key(|(i, t)| (t.group != group, i.abs_diff(self.sel)))
                .map(|(i, _)| i);
            if let Some(i) = next {
                self.select(i);
            } else {
                self.new_tab();
            }
            self.store_tabs();
        }
        if pending.left {
            self.request_dock(peer);
        } else {
            self.notice("Play opened separately. Select the original tab to return to it.");
        }
    }
    fn request_dock(&mut self, peer: Peer) {
        if peer.send(self.hwnd, Signal::Attach) {
            self.game.attach = Some((self.current().space, Instant::now()));
        } else {
            self.notice("The Play window is no longer available.");
        }
    }
    fn request_popout(&mut self) {
        if self.game.detaching.is_some() {
            return;
        }
        if let Some(peer) = self.game.peer.filter(|p| p.alive()) {
            self.game.detaching = peer.send(self.hwnd, Signal::Detach).then(Instant::now);
        }
    }
    fn finish_dock(&mut self, peer: Peer) {
        let Some((space, _)) = self.game.attach.take() else {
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
        let right = self
            .splits
            .remove(&space)
            .unwrap_or(Node::Leaf(Pane::Tab(self.current().id)));
        self.splits.insert(
            space,
            Node::pair(Axis::Across, Node::Leaf(Pane::Play), right),
        );
        self.game.paired = true;
        self.game.detaching = None;
        self.game.last_rect = None;
        self.game.last_signal = None;
        self.toast = None;
        self.layout();
        self.store_tabs();
    }
    fn forget_dock(&mut self) {
        self.game.paired = false;
        self.game.attach = None;
        self.game.detaching = None;
        self.game.last_rect = None;
        self.game.last_signal = None;
        self.splits.retain(|_, tree| {
            if tree.contains(Pane::Play) {
                let Some(rest) = tree.remap(&|p| (p != Pane::Play).then_some(p)) else {
                    return false;
                };
                *tree = rest;
            }
            tree.count() > 1
        });
        self.layout();
        self.store_tabs();
        if self.game.closing.take().is_some() {
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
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
            .is_some_and(|(_, at)| now.duration_since(at) > Duration::from_secs(8))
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
}
impl App {
    fn attach_to(&mut self, parent: Peer) -> bool {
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
            self.game.dock = Some(Dock {
                parent,
                previous,
                style,
                was_borderless,
                hidden: true,
            });
            self.game.owner = Some(parent);
            self.game.start_borderless = false;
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
    pub(super) fn pop_out(&mut self) -> bool {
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
    pub(super) fn place_game(&mut self, plan: Option<&Plan>, visible: bool) {
        if !self.game.paired || self.game.detaching.is_some() {
            return;
        }
        let Some(peer) = self.game.peer.filter(|p| p.alive()) else {
            return;
        };
        if !self.splits.values().any(|tree| tree.contains(Pane::Play)) {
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
    pub(super) fn activate_game(&mut self, yes: bool) {
        if self.game.paired && self.game.last_rect.is_some() && !yes {
            self.game_visibility(Signal::Background);
        }
    }
    pub(super) fn game_focus(&mut self, ticket: u64) {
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
    pub(crate) fn notify_options_changed(&self) {
        let peer = if self.isolated {
            self.game.owner.filter(|p| p.alive()).or_else(|| {
                if self.game.test {
                    return None;
                }
                let hwnd = unsafe { FindWindowW(w!("Sable.Window"), PCWSTR::null()).ok()? };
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
                self.prefs.read_play_appearance(&self.base);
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
                    Focused | Hidden | Background => {
                        dock.hidden = signal == Hidden;
                        self.active = signal == Focused;
                        self.layout();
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
            Focused if self.game.paired && self.game.last_rect.is_some() => {
                self.game.last_signal = Some(Focused);
                if self.panel.floating() {
                    self.set_panel(Panel::Page);
                }
            }
            _ => {}
        }
    }
}
