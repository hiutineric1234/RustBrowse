//! Tab lifecycle, engine changes and navigation completion.
//! A view ticket identifies a control. A navigation ID identifies a document
//! request within the control. Neither is an index in the tab strip.
use super::*;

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
            error: None,
            hidden: None,
            parked: None,
            parked_timer: None,
            held_for_game: false,
            volume: Default::default(),
            boost_id: 0,
            applied: 100,
            retry_volume: None,
        }
    }
    pub fn live(&self) -> bool {
        self.page.is_some() || self.servo.as_ref().is_some_and(|s| s.attached())
    }
    pub(super) fn reset_volume(&mut self) {
        self.volume = Default::default();
        self.applied = 100;
        self.boost_id = self.boost_id.wrapping_add(1);
        self.retry_volume = None;
    }
    pub(super) fn begin_navigation(&mut self, navigation: u64) {
        if self.navigation != Some(navigation) {
            self.reset_volume();
            if let Some(p) = &mut self.page {
                p.icon.reset();
            }
            self.navigation = Some(navigation);
        }
        self.loading = true;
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
        self.reset_volume();
        self.ticket = 0;
        self.opener = None;
        self.page = None;
        self.servo = None;
        self.loading = false;
        self.hidden = None;
        self.parked = None;
        self.parked_timer = None;
        self.held_for_game = false;
        self.error = None;
    }
    pub(super) fn fail(&mut self, msg: String) {
        self.off();
        self.error = Some(msg);
    }
}

impl App {
    pub(super) fn init_edge(&mut self, id: u64) {
        if self.prefs.mode == Mode::Lite {
            return;
        }
        let err = if let Some(env) = &self.env {
            chromium::create(env, self.hwnd, id, self.private).err()
        } else if !self.starting {
            self.starting = true;
            self.epoch += 1;
            chromium::start(
                self.hwnd,
                &self.base.join("WebView2"),
                self.epoch,
                !self.isolated && !self.private,
            )
            .err()
        } else {
            None
        };
        if let Some(e) = err {
            self.starting = false;
            if id == self.host_ticket {
                self.extension_host_error(e.to_string());
                return;
            }
            if let Some(i) = self.tab_index(id) {
                self.tabs[i].fail(format!("WebView2 could not start. {e}"));
            }
        }
    }
    pub fn decision_for(&self, tab: &Tab, url: &str, mode: Mode) -> router::Decision {
        let site = host(url);
        router::for_tab(
            &self.prefs,
            mode,
            &site,
            tab.engine_choice,
            self.servo_failed.contains(&site),
            tab.servo_fallback,
        )
    }
    /// A fresh manual selection retries a failed per-tab launch. Resetting
    /// to the default still honors a previous failure on this host.
    pub(crate) fn requested_engine(&self, url: &str, choice: Option<Engine>) -> router::Decision {
        let site = host(url);
        router::for_tab(
            &self.prefs,
            self.prefs.mode,
            &site,
            choice,
            self.servo_failed.contains(&site),
            false,
        )
    }
    pub(super) fn choose_tab_engine(&mut self, choice: Option<Engine>, confirmed: bool) {
        if self.private || self.isolated {
            return;
        }
        if self.prefs.mode == Mode::Lite && choice == Some(Engine::Chromium) {
            self.set_panel(Panel::EngineDefaults);
            self.notice("Chromium is off. Choose Auto to enable it.");
            return;
        }
        let t = self.current();
        let next = self.requested_engine(&t.url, choice);
        let reload = !t.url.is_empty() && t.engine != Some(next.engine);
        if reload && (!navigable(&t.url) || sensitive(&t.url)) {
            self.notice("Finish signing in or open a regular page before changing engines.");
            return;
        }
        if reload && !confirmed && t.ticket != 0 {
            self.set_panel(Panel::ConfirmTab(t.id, t.url.clone(), choice));
            return;
        }
        let t = &mut self.tabs[self.sel];
        t.engine_choice = choice;
        t.servo_fallback = false;
        t.why = next.reason;
        if reload {
            let ticket = t.ticket;
            t.off();
            self.cancel_windows(ticket);
            self.select(self.sel);
        } else {
            self.set_panel(Panel::Page);
            if self.home() {
                self.focus_edit();
            } else {
                self.focus_web();
            }
        }
        self.store_tabs();
    }
    pub(super) fn load(&mut self, url: String) {
        if !navigable(&url) {
            self.notice("Only ordinary HTTP and HTTPS links can open.");
            return;
        }
        let opening = self.current().ticket == 0;
        self.cancel_windows(self.current().ticket);
        self.tabs[self.sel].opener = None;
        if let Some(player) = self.player.as_mut() {
            player.pending_full = opening
                && player.options.fullscreen_on_start
                && !self.game.docked()
                && !self.game.wants_dock();
        }
        let choice = if self.player.is_some() {
            router::Decision {
                engine: Engine::Chromium,
                reason: "Play uses Chromium for game compatibility.",
            }
        } else {
            self.decision_for(self.current(), &url, self.prefs.mode)
        };
        let engine = choice.engine;
        self.tabs[self.sel].why = choice.reason;
        self.set_panel(Panel::Page);
        self.focus_web();
        let i = self.sel;
        if engine == Engine::Chromium && self.tabs[i].page.is_some() {
            let t = &mut self.tabs[i];
            t.url = url.clone();
            t.navigation = None;
            t.loading = true;
            if let Err(e) = t.page.as_ref().unwrap().open(&url) {
                t.fail(e.to_string());
            }
            self.update_address();
            self.layout();
            return;
        }
        self.start_view(i, url, engine);
        self.update_address();
        self.layout();
    }
    /// Opening another visible pane must not focus it or change the
    /// foreground tab's engine, group, audio or navigation history.
    pub(super) fn start_view(&mut self, i: usize, url: String, engine: Engine) {
        self.tabs[i].off();
        self.serial += 1;
        let id = self.serial;
        let t = &mut self.tabs[i];
        t.url = url.clone();
        t.ticket = id;
        t.title = host(&url);
        t.loading = true;
        t.engine = Some(engine);
        match engine {
            Engine::Chromium => self.init_edge(id),
            Engine::Servo => {
                match servo::Servo::start(&url, &self.base, self.prefs.oled, self.w, self.h - TOP) {
                    Ok(s) => self.tabs[i].servo = Some(s),
                    Err(e) => {
                        if self.tabs[i].engine_choice == Some(Engine::Servo) {
                            self.tabs[i].servo_fallback = true;
                        } else {
                            self.servo_failed.insert(host(&url));
                        }
                        self.tabs[i].fail(e);
                        if self.prefs.mode != Mode::Lite {
                            self.tabs[i].why = "Servo could not start. Using Chromium.";
                            self.start_view(i, url, Engine::Chromium);
                            self.notice("Servo could not start. Using Chromium.");
                        }
                    }
                }
            }
        }
    }
    pub(super) fn select(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.set_full(false);
        self.select_in_split(i);
        if self.current().space != self.tabs[i].space {
            self.first = 0;
        }
        self.sel = i;
        self.remember_tab();
        self.manual_scroll = false;
        self.top_edit = false;
        if std::mem::take(&mut self.tabs[i].held_for_game) {
            self.tabs[i].parked = None;
            self.tabs[i].parked_timer = None;
            if let Some(page) = self.tabs[i].page.as_mut() {
                page.resume();
                let _ = page.mute(false);
            }
        } else if let Some(mode) = self.tabs[i].parked.take() {
            let mut player = Player::new(&self.base);
            player.manual(mode);
            player.countdown = self.tabs[i].parked_timer.take();
            self.player = Some(player);
        }
        self.set_panel(Panel::Page);
        self.update_address();
        if self.current().ticket == 0 && !self.home() && self.current().error.is_none() {
            self.load(self.current().url.clone());
        } else if self.home() {
            self.focus_edit()
        } else {
            self.focus_web()
        }
        self.restore_visible_panes();
        self.layout();
    }
    pub(super) fn new_tab(&mut self) {
        self.new_tab_in_group(session::DEFAULT.into());
    }
    pub(super) fn new_tab_in_group(&mut self, group: String) {
        self.expand_group(&group);
        self.tabs.push(Tab {
            group,
            space: self.current().space,
            return_to: Some(self.current().id),
            ..Tab::home()
        });
        self.select(self.tabs.len() - 1);
    }
    pub(super) fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.private && self.tabs.len() == 1 {
            self.do_action(Action::EndPrivate);
            return;
        }
        self.cancel_rail_drag();
        let space = self.current().space;
        let previous = self.current().group.clone();
        let opener = self.tabs[i].opener;
        let return_to = self.tabs[i].return_to;
        let pane_sibling = self
            .splits
            .get(&space)
            .filter(|tree| tree.contains(split::Pane::Tab(self.tabs[i].id)))
            .and_then(|tree| {
                tree.panes().into_iter().find_map(|p| match p {
                    split::Pane::Tab(id) if id != self.tabs[i].id => Some(id),
                    _ => None,
                })
            });
        self.cancel_windows(self.tabs[i].ticket);
        self.tabs.remove(i);
        if i != self.sel {
            if i < self.sel {
                self.sel -= 1;
            }
            // Closing a background tab must not end fullscreen, reset the
            // current panel or discard an in-progress address edit.
            self.layout();
            return;
        }
        // Prefer another visible pane, then the opening tab, even if it
        // belongs to a different group. Never wake a parked game on close.
        let available = |t: &Tab| t.space == space && t.parked.is_none() && !t.held_for_game;
        let by_id = |id| self.tabs.iter().position(|t| t.id == id && available(t));
        let next = pane_sibling
            .and_then(by_id)
            .or_else(|| {
                opener
                    .and_then(|source| self.tab_index(source))
                    .filter(|&j| available(&self.tabs[j]))
            })
            .or_else(|| return_to.and_then(by_id))
            .unwrap_or_else(|| self.sibling_or_home(space, &previous, i));
        self.sel = next;
        self.select(next);
    }
    pub(super) fn route_change(&mut self, mode: Mode, site: Option<Option<Engine>>) {
        let url = self.current().url.clone();
        let id = host(&url);
        let switched = self.current().engine_choice.is_none()
            && self.current().engine == Some(Engine::Servo)
            && (mode == Mode::Chromium || site == Some(Some(Engine::Chromium)));
        if let Some(engine) = site {
            self.prefs.set_rule(&id, engine);
            self.servo_failed.remove(&id);
        }
        // Learn only from the foreground tab the user was looking at. A
        // global toggle is not a verdict on every background tab.
        if switched {
            self.prefs.prefer_after_switch(&url);
        }
        self.prefs.mode = mode;
        if mode == Mode::Lite {
            self.epoch += 1;
            self.extension_query = None;
            self.pending_windows.clear();
            self.starting = false;
        }
        for index in 0..self.tabs.len() {
            let t = &self.tabs[index];
            let choice = self.decision_for(t, &t.url, mode);
            let t = &mut self.tabs[index];
            if t.url == "about:blank" && mode == Mode::Lite {
                t.off();
                t.url.clear();
                t.title = "New tab".into();
                t.engine = None;
            }
            if t.url.is_empty() {
                continue;
            }
            // A site rule affects this page and future navigations, not another live tab.
            if site.is_some() && index != self.sel {
                continue;
            }
            if mode == Mode::Auto && index != self.sel && site.is_none() {
                continue;
            }
            let engine = choice.engine;
            if t.engine != Some(engine) {
                t.off();
                t.engine = Some(engine);
            }
            if index == self.sel {
                t.why = choice.reason;
            }
        }
        self.select(self.sel);
        self.save_prefs();
    }

    pub(super) fn sync_servo(&mut self) {
        let mut changed = false;
        let mut selected_address = false;
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let Some((url, title)) = t
                .servo
                .as_ref()
                .and_then(|s| s.bar.as_ref())
                .and_then(|b| b.take())
            {
                if t.url != url || t.title != title {
                    if host(&t.url) != host(&url) {
                        t.why = "The existing tab kept its engine during navigation.";
                    }
                    selected_address |= i == self.sel && t.url != url;
                    t.url = url;
                    t.title = title;
                    changed = true;
                }
            }
        }
        if selected_address
            && self.splitting()
            && !edit::modified(self.edit)
            && unsafe { GetFocus() } != self.edit
        {
            self.update_address();
        }
        if changed {
            self.pending_save
                .get_or_insert_with(|| Instant::now() + Duration::from_millis(600));
            self.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
