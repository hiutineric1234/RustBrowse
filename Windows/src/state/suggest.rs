//! Small local address menu. The existing RichEdit owns all text, selection
//! and IME composition. Only explicit Tab completion edits an address.
use super::*;
mod index;
mod input;
mod store;
#[cfg(test)]
mod tests;
use index::{Candidate, Row};
use std::{collections::HashSet, path::Path, thread::JoinHandle};

pub(crate) fn eligible(url: &str) -> bool {
    store::allowed(url)
}

pub const TOP: i32 = 40;
pub const ROW: i32 = 54;
const FOOT: i32 = 9;
const MAX_ROWS: usize = 7;
const MAX_RESULTS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Recent,
    Search,
    Tab(u64),
    Bookmark,
    Shortcut,
    Popular,
    Imported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Pick(u64, usize),
    Hide(u64, usize),
    Toggle,
    TogglePopular,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Focus,
    Candidates,
    Open,
    Edit,
    Leave,
    Composition,
}

#[derive(Default)]
struct SessionList {
    tab: Option<u64>,
    input: edit::preedit::Query,
    next_preview: Option<Instant>,
    preview_idle: bool,
    current: Vec<Candidate>,
    hidden: HashSet<[u8; 32]>,
    pub rows: Vec<Row>,
    pub cursor: Option<usize>,
    first: usize,
}

impl SessionList {
    fn viewport(&self, visible: usize) -> std::ops::Range<usize> {
        let visible = visible.min(self.rows.len());
        let mut first = self.first.min(self.rows.len() - visible);
        if let Some(at) = self.cursor.filter(|&n| n < self.rows.len() && visible != 0) {
            first = first.min(at).max((at + 1).saturating_sub(visible));
        }
        first..first + visible
    }
}

pub(crate) struct Suggestions {
    history: store::History,
    watch: Option<edit::preedit::Watch>,
    // Keep the expensive import decode off the UI thread and out of startup.
    archive: Option<Vec<Candidate>>,
    worker: Option<JoinHandle<Vec<Candidate>>>,
    list: SessionList,
    pub revision: u64,
}

impl Suggestions {
    pub(super) fn new(base: &Path, regular: bool) -> Self {
        Self {
            history: store::History::open(base, regular),
            watch: None,
            archive: None,
            worker: None,
            list: SessionList::default(),
            revision: 0,
        }
    }
    pub fn enabled(&self) -> bool {
        self.history.enabled()
    }
    pub fn popular(&self) -> bool {
        self.history.popular()
    }
    pub fn unreadable(&self) -> bool {
        self.history.unreadable
    }
    pub fn count(&self) -> usize {
        self.history.records().len()
    }
    pub fn rows(&self) -> &[Row] {
        &self.list.rows
    }
    pub fn cursor(&self) -> Option<usize> {
        self.list.cursor
    }
    pub fn recent(&self) -> bool {
        self.list.input.text.is_empty()
    }
    pub fn previewing(&self) -> bool {
        self.list.input.composing
    }
    pub fn preview_word(&self) -> Option<&str> {
        let value = &self.list.input.text;
        (self.list.input.has_candidates
            && !value.is_empty()
            && value.chars().count() <= 12
            && value.chars().all(char::is_alphanumeric))
        .then_some(value)
    }
    pub fn visible(&self) -> bool {
        !self.list.rows.is_empty()
    }
    pub(super) fn invalidate_imports(&mut self) {
        self.worker = None;
        self.archive = None;
        self.close();
    }
    fn load_imports(&mut self, base: &Path) {
        if self.worker.is_some() || self.archive.is_some() || !self.enabled() {
            return;
        }
        let base = base.to_owned();
        if !base.join("Imported.json").is_file() {
            self.archive = Some(vec![]);
            return;
        }
        self.worker = std::thread::Builder::new()
            .name("address-imports".into())
            .spawn(move || index::imported(&base))
            .ok();
    }
    pub(super) fn wants_tick(&self) -> Option<u32> {
        if self.worker.is_some() {
            Some(55)
        } else if self.list.next_preview.is_some() {
            Some(if self.list.preview_idle { 500 } else { 100 })
        } else if self.history.due.is_some() {
            Some(800)
        } else {
            None
        }
    }
    pub(super) fn flush(&mut self) -> std::io::Result<()> {
        self.history.flush()
    }
    pub(super) fn accept(&mut self, url: &str, title: &str) {
        self.history.visit(url, title)
    }
    pub(super) fn late_title(&mut self, url: &str, title: &str) {
        self.history.title(url, title)
    }
    pub(super) fn clear(&mut self) -> std::io::Result<()> {
        self.history.clear()
    }
    pub(super) fn close(&mut self) {
        if self.list.tab.is_some() {
            self.list = SessionList::default();
            self.revision = self.revision.wrapping_add(1);
        }
    }
    fn filter(&mut self, input: edit::preedit::Query) {
        self.list.preview_idle = false;
        self.list.next_preview = input
            .composing
            .then(|| Instant::now() + Duration::from_millis(90));
        self.list.input = input;
        self.list.cursor = None;
        self.list.first = 0;
        self.revision = self.revision.wrapping_add(1);
        self.list.rows = index::matching(
            self.list
                .current
                .iter()
                .chain(self.archive.iter().flatten()),
            &self.list.input,
            &self.list.hidden,
            MAX_RESULTS,
            self.popular(),
        );
    }
}
impl App {
    pub(crate) fn remember_addresses(&self) -> bool {
        !self.private && !self.isolated && self.player.is_none() && self.suggestions.enabled()
    }
    fn address_ready(&self) -> bool {
        self.remember_addresses()
            && self.active
            && !self.minimized
            && self.fullscreen.is_none()
            && self.panel == Panel::Page
            && !self.peek_rail
            && !self.canvas.moving()
            && unsafe { GetFocus() == self.edit && IsWindowVisible(self.edit).as_bool() }
    }
    fn address_top(&self) -> i32 {
        let field = self.address_rect();
        let y = field.y + field.h + 6;
        // Leave room for the IME's own horizontal candidate strip, while
        // keeping at least one full result reachable on compact screens.
        let room = (self.h - y - 12 - TOP - FOOT - ROW).max(0);
        y + if self.suggestions.list.input.has_candidates {
            room.min(if self.home() && !self.top_edit {
                36
            } else {
                46
            })
        } else {
            0
        }
    }
    pub(crate) fn address_rows(&self) -> usize {
        let height = self.h - self.address_top() - 12;
        self.suggestions
            .rows()
            .len()
            .min(MAX_ROWS)
            .min(((height - TOP - FOOT) / ROW).max(0) as usize)
    }
    pub(crate) fn address_range(&self) -> std::ops::Range<usize> {
        self.suggestions.list.viewport(self.address_rows())
    }
    pub(crate) fn scroll_addresses(&mut self, delta: i32) -> bool {
        if self.address_menu_rect().is_none() {
            return false;
        }
        let range = self.address_range();
        let next = range
            .start
            .saturating_add_signed(delta as isize)
            .min(self.suggestions.rows().len() - range.len());
        if next != range.start {
            self.suggestions.list.first = next;
            self.suggestions.list.cursor = None;
            self.suggestions.revision = self.suggestions.revision.wrapping_add(1);
            if let Some(menu) = &self.popup {
                menu.refresh()
            }
        }
        true
    }
    pub(crate) fn address_menu_rect(&self) -> Option<Area> {
        if !self.suggestions.visible()
            || !self.address_ready()
            || edit::composing() != self.suggestions.previewing()
            || self.suggestions.list.tab != Some(self.current().id)
        {
            return None;
        }
        let field = self.address_rect();
        let count = self.address_rows() as i32;
        let width = field.w.clamp(408, 710).min(self.w - 20);
        if count == 0 || width < 220 {
            return None;
        }
        let x = field.x.clamp(10, self.w - width - 10);
        Some(bx(x, self.address_top(), width, TOP + ROW * count + FOOT))
    }

    fn address_sources(&self) -> Vec<Candidate> {
        let mut list = Vec::new();
        for v in self.suggestions.history.records() {
            list.extend(Candidate::new(
                &v.url,
                &v.title,
                Kind::Recent,
                v.stamp,
                v.visits.into(),
            ));
        }
        let tab = self.current();
        for t in self
            .tabs
            .iter()
            .filter(|t| {
                t.id != tab.id
                    && t.space == tab.space
                    && !t.held_for_game
                    && t.parked.is_none()
                    && t.error.is_none()
            })
            .take(512)
        {
            list.extend(Candidate::new(&t.url, &t.title, Kind::Tab(t.id), 0, 0));
        }
        // The library may be busy committing a phone sync. Typing never
        // waits on that transaction or starts a new network request.
        let bookmarks = self.library.try_lock().ok().map(|l| {
            l.data
                .items
                .iter()
                .filter(|e| !e.deleted && e.kind == "bookmark")
                .take(index::IMPORT_LIMIT)
                .cloned()
                .collect::<Vec<_>>()
        });
        for b in bookmarks.into_iter().flatten() {
            list.extend(Candidate::new(&b.url, &b.title, Kind::Bookmark, b.stamp, 0));
        }
        for s in &self.prefs.sites {
            list.extend(Candidate::new(&s.url, &s.title, Kind::Shortcut, 0, 0));
        }
        // Resolve all built-in search providers from the existing catalog.
        // This also works on first launch with no visits or bookmarks.
        list.extend(index::providers());
        list
    }
    pub(super) fn poll_suggestions(&mut self, now: Instant) {
        if self.suggestions.list.next_preview.is_some_and(|t| now >= t) {
            // Some text services update their own candidate UI without
            // changing the Rich Edit text. Only sample the active preedit.
            // Notifications update immediately. Back off the safety check
            // once the current text is stable and the TSF sink is available.
            self.suggestions.list.preview_idle = self.suggestions.watch.is_some();
            self.suggestions.list.next_preview = Some(
                now + Duration::from_millis(if self.suggestions.list.preview_idle {
                    450
                } else {
                    90
                }),
            );
            self.show_addresses(false);
        }
        if self.suggestions.history.due.is_some_and(|t| now >= t)
            && self.suggestions.flush().is_err()
        {
            self.notice("Could not save recent addresses on this PC.");
        }
        if self
            .suggestions
            .worker
            .as_ref()
            .is_some_and(|job| job.is_finished())
        {
            self.suggestions.archive = self
                .suggestions
                .worker
                .take()
                .and_then(|j| j.join().ok())
                .or(Some(vec![]));
            // Never replace an entry that the user already picked with arrows.
            if self.suggestions.list.tab.is_some() && self.suggestions.cursor().is_none() {
                self.show_addresses(true);
            }
        }
    }
}
