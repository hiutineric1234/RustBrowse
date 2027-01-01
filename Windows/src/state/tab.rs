//! Tab lifecycle, engine changes and navigation completion.
//! A view ticket identifies a control. A navigation ID identifies a document
//! request within the control. Neither is an index in the tab strip.
use crate::{
    chromium,
    model::Engine,
    music,
    player::Profile,
    servo,
    session::{self, Link},
};
use std::time::Instant;

pub struct Tab {
    // Unlike a view ticket, this identity survives unloading or changing engines.
    pub id: u64,
    pub group: String,
    pub space: u32,
    pub pinned: bool,
    pub last_in_space: bool,
    pub engine_choice: Option<Engine>,
    pub(super) servo_fallback: bool,
    pub ticket: u64,
    pub opener: Option<u64>,
    // Session-local tab ID, independent of the live renderer's opener ticket.
    // Keep it through navigation and engine changes, never across a restart.
    pub return_to: Option<u64>,
    pub title: String,
    pub url: String,
    pub engine: Option<Engine>,
    pub why: &'static str,
    pub page: Option<chromium::Page>,
    pub servo: Option<servo::Servo>,
    pub loading: bool,
    pub(super) navigation: Option<u64>,
    pub(super) remember_visit: bool,
    pub(super) received_title: bool,
    pub error: Option<String>,
    pub hidden: Option<Instant>,
    pub parked: Option<Profile>,
    pub held_for_game: bool,
    pub volume: music::Volume,
    pub(super) video_bar: Option<bool>,
    pub(super) media_generation: u64,
    pub(super) reported_stall: bool,
    pub(super) boost_id: u64,
    pub applied: u16,
    pub(super) retry_volume: Option<Instant>,
}

impl Tab {
    pub(super) fn from_link(l: Link) -> Self {
        Self {
            url: l.url,
            title: l.title,
            group: l.group,
            space: l.space,
            pinned: l.pinned,
            last_in_space: l.last_in_space,
            engine_choice: l.engine_choice,
            ..Self::home()
        }
    }
    pub(super) fn home() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_TAB: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT_TAB.fetch_add(1, Ordering::Relaxed),
            engine_choice: None,
            servo_fallback: false,
            group: session::DEFAULT.into(),
            space: 0,
            pinned: false,
            last_in_space: false,
            ticket: 0,
            opener: None,
            return_to: None,
            title: "New tab".into(),
            url: String::new(),
            engine: None,
            why: "",
            page: None,
            servo: None,
            loading: false,
            navigation: None,
            remember_visit: false,
            received_title: false,
            error: None,
            hidden: None,
            parked: None,
            held_for_game: false,
            volume: Default::default(),
            video_bar: None,
            media_generation: 0,
            reported_stall: false,
            boost_id: 0,
            applied: 100,
            retry_volume: None,
        }
    }
    pub fn live(&self) -> bool {
        self.page.is_some() || self.servo.as_ref().is_some_and(|s| s.attached())
    }
    pub(super) fn reset_volume(&mut self) {
        self.video_bar = None;
        self.media_generation = self.media_generation.wrapping_add(1);
        self.volume = Default::default();
        self.applied = 100;
        self.boost_id = self.boost_id.wrapping_add(1);
        self.retry_volume = None;
    }
    pub(super) fn track_visit(&mut self, navigation: u64, user: bool, eligible: bool) {
        // WebView2 can report a host Navigate call as user initiated even
        // when Canvas is restoring a session. Before its first Starting
        // callback the pending host load already has an explicit decision.
        // Redirects may veto that decision, but cannot re-enable a visit.
        let host_load = self.loading && self.navigation.is_none();
        let redirect = self.navigation == Some(navigation);
        self.remember_visit = eligible
            && if host_load || redirect {
                self.remember_visit
            } else {
                user
            };
    }
    pub(super) fn begin_navigation(&mut self, navigation: u64) {
        if self.navigation != Some(navigation) {
            self.reported_stall = false;
            self.received_title = false;
            if let Some(p) = &mut self.page {
                p.icon.reset();
            }
            self.navigation = Some(navigation);
        }
        self.loading = true;
    }
    // NavigationStarting can be cancelled, redirect or start a download.
    // Keep the old document muted until WebView2 actually replaces it.
    pub(super) fn new_document(&mut self, navigation: u64) {
        if self.navigation != Some(navigation) {
            return;
        }
        self.reset_volume();
        if self.page.as_mut().is_some_and(|p| !p.mute_tab(false)) {
            self.volume.level = 0;
            self.applied = 0;
        }
    }
    pub(super) fn finish_navigation(&mut self, navigation: u64) -> bool {
        if self.navigation != Some(navigation) {
            return false;
        }
        self.navigation = None;
        self.loading = false;
        true
    }
    pub(super) fn off(&mut self) {
        self.navigation = None;
        self.remember_visit = false;
        self.reset_volume();
        self.ticket = 0;
        self.opener = None;
        self.page = None;
        self.servo = None;
        self.loading = false;
        self.hidden = None;
        self.parked = None;
        self.held_for_game = false;
        self.error = None;
    }
    pub(super) fn fail(&mut self, msg: String) {
        self.off();
        self.error = Some(msg);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_new_document_resets_the_muted_game() {
        let mut t = Tab::home();
        t.applied = 0;
        t.volume.level = 0;
        t.begin_navigation(1);
        assert!(t.finish_navigation(1)); // cancelled before ContentLoading
        assert_eq!(t.applied, 0);
        t.begin_navigation(2);
        t.new_document(1); // obsolete load
        assert_eq!(t.volume.level, 0);
        t.new_document(2);
        assert_eq!((t.applied, t.volume.level), (100, 100));
    }
    #[test]
    fn host_restore_and_preview_stay_passive_even_if_webview_reports_user() {
        let mut t = Tab::home();
        t.loading = true;
        t.track_visit(40, true, true);
        t.begin_navigation(40);
        t.track_visit(40, true, true);
        assert!(!t.remember_visit);
        assert!(t.finish_navigation(40));
        t.track_visit(41, true, true);
        assert!(t.remember_visit);
        t.begin_navigation(41);
        t.track_visit(42, false, true);
        assert!(!t.remember_visit);
    }

    #[test]
    fn explicit_address_survives_a_normal_redirect_but_sensitive_redirects_veto_it() {
        let mut t = Tab::home();
        t.loading = true;
        t.remember_visit = true;
        t.track_visit(70, false, true);
        t.begin_navigation(70);
        t.track_visit(70, false, true);
        assert!(t.remember_visit);
        t.track_visit(70, true, false);
        t.track_visit(70, true, true);
        assert!(!t.remember_visit);
    }
    #[test]
    fn late_navigation_completion_cannot_finish_a_newer_page() {
        let mut t = Tab::home();
        t.begin_navigation(20);
        t.begin_navigation(31);
        t.volume.level = 200;
        t.begin_navigation(31); // redirect of the same request
        assert_eq!(t.volume.level, 200);
        assert!(!t.finish_navigation(20));
        assert!(t.loading);
        assert!(t.finish_navigation(31));
        assert!(!t.loading);
        assert!(!t.finish_navigation(31));
        t.begin_navigation(45);
        t.off();
        assert!(!t.finish_navigation(45));
    }
}
