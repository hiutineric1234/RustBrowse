//! Select, close, navigate or change the engine for a tab.
use super::*;

impl App {
    pub fn decision_for(&self, tab: &Tab, url: &str, mode: Mode) -> router::Decision {
        let site = host(url);
        self.prefs
            .policy_for(&site, self.renderer.servo_failed.contains(&site))
            .for_tab(mode, tab.engine_choice, tab.servo_fallback)
    }
    /// A fresh manual selection retries a failed per-tab launch. Resetting
    /// to the default still honors a previous failure on this host.
    pub(crate) fn requested_engine(&self, url: &str, choice: Option<Engine>) -> router::Decision {
        let site = host(url);
        self.prefs
            .policy_for(&site, self.renderer.servo_failed.contains(&site))
            .for_tab(self.prefs.mode, choice, false)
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
        if !opening {
            self.stacks.clear_forward(self.current().id);
        }
        let remember = self.remember_addresses() && suggest::eligible(&url);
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
            t.remember_visit = remember;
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
        self.tabs[i].remember_visit = remember && self.tabs[i].ticket != 0;
        self.update_address();
        self.layout();
    }
    /// Opening another visible pane must not focus it or change the
    /// foreground tab's engine, group, audio or navigation history.
    pub(super) fn start_view(&mut self, i: usize, url: String, engine: Engine) {
        self.tabs[i].off();
        let id = self.renderer.tickets.issue();
        let t = &mut self.tabs[i];
        t.url = url.clone();
        t.ticket = id;
        t.title = host(&url);
        t.loading = true;
        t.engine = Some(engine);
        match engine {
            Engine::Chromium => self.init_edge(id),
            Engine::Servo => {
                match servo::Servo::start(
                    &url,
                    &self.base,
                    self.prefs.oled,
                    self.w,
                    self.h - HEADER,
                ) {
                    Ok(s) => self.tabs[i].servo = Some(s),
                    Err(e) => {
                        if self.tabs[i].engine_choice == Some(Engine::Servo) {
                            self.tabs[i].servo_fallback = true;
                        } else {
                            self.renderer.servo_failed.insert(host(&url));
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
        self.select_tab(i, true);
    }
    pub(super) fn select_restored(&mut self, i: usize) {
        self.select_tab(i, false);
    }
    fn select_tab(&mut self, i: usize, promote: bool) {
        if i >= self.tabs.len() {
            return;
        }
        self.set_full(false);
        self.select_in_split(i);
        if self.current().space != self.tabs[i].space {
            self.first = 0;
        }
        self.sel = i;
        if promote {
            self.promote_pane(split::Pane::Tab(self.current().id));
        }
        self.remember_tab();
        self.manual_scroll = false;
        self.top_edit = false;
        if std::mem::take(&mut self.tabs[i].held_for_game) {
            self.tabs[i].parked = None;
            if let Some(page) = self.tabs[i].page.as_mut() {
                page.resume();
                let _ = page.mute(false);
            }
        } else if let Some(mode) = self.tabs[i].parked.take() {
            let mut player = Player::new(&self.base);
            player.manual(mode);
            self.player = Some(player);
        }
        self.set_panel(Panel::Page);
        self.update_address();
        if self.current().ticket == 0 && !self.home() && self.current().error.is_none() {
            self.load(self.current().url.clone());
            // Restoring a session or waking a sleeping tab is not a new visit.
            self.tabs[i].remember_visit = false;
        } else if self.home() {
            self.focus_edit()
        } else {
            self.focus_web()
        }
        self.restore_visible_panes();
        self.layout();
        self.detect_video(self.current().ticket);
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
        let adjacent = if i == self.sel && self.on_canvas() && self.canvas.ids.len() > 1 {
            if self.tabs[i].url.is_empty()
                && return_to.is_some_and(|id| self.canvas.ids.contains(&id))
            {
                return_to
            } else {
                self.canvas
                    .index(self.tabs[i].id)
                    .map(|at| self.canvas.ids[self.canvas.strip.at(at, 1)])
            }
        } else {
            None
        };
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
        let within = self.stacks.unlink(self.tabs[i].id);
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
        let next = within
            .and_then(by_id)
            .or_else(|| adjacent.or(pane_sibling).and_then(by_id))
            .or_else(|| {
                opener
                    .and_then(|source| self.tab_index(source))
                    .filter(|&j| available(&self.tabs[j]))
            })
            .or_else(|| return_to.and_then(by_id))
            .unwrap_or_else(|| self.sibling_or_home(space, &previous, i));
        self.sel = next;
        // A close is not an explicit promotion. Trim the departed ID
        // before changing focus so the same tree can be undone exactly.
        self.select_restored(next);
    }
    pub(super) fn route_change(&mut self, mode: Mode, site: Option<Option<Engine>>) {
        let url = self.current().url.clone();
        let id = host(&url);
        let switched = self.current().engine_choice.is_none()
            && self.current().engine == Some(Engine::Servo)
            && (mode == Mode::Chromium || site == Some(Some(Engine::Chromium)));
        if let Some(engine) = site {
            self.prefs.set_rule(&id, engine);
            self.renderer.servo_failed.remove(&id);
        }
        // Learn only from the foreground tab the user was looking at. A
        // global toggle is not a verdict on every background tab.
        if switched {
            self.prefs.prefer_after_switch(&url);
        }
        self.prefs.mode = mode;
        if mode == Mode::Lite {
            self.extensions.query = None;
            self.renderer.cancel_pending();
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
        let remember = self.remember_addresses();
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let Some((url, title)) = t
                .servo
                .as_ref()
                .and_then(|s| s.bar.as_ref())
                .and_then(|b| b.take())
            {
                if std::mem::take(&mut t.remember_visit) && i == self.sel && remember {
                    self.suggestions.accept(&url, &title);
                }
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

impl App {
    pub(super) fn try_engine(&mut self) {
        if let Panel::ConfirmTab(id, url, choice) = self.panel.clone() {
            // Open only a regular URL. Leave the original document and
            // its opener, forms and authentication state intact.
            if self.current().id == id && self.current().url == url && web(&url) && !sensitive(&url)
            {
                self.new_tab();
                self.tabs[self.sel].engine_choice = choice;
                self.load(url);
            } else {
                self.set_panel(Panel::Engines);
                self.notice("The page has changed. Review its address first.");
            }
        }
    }
    pub(super) fn request_mode(&mut self, mode: Mode) {
        let will_close = self.tabs.iter().enumerate().any(|(i, t)| {
            t.ticket != 0
                && (mode != Mode::Auto || i == self.sel)
                && t.engine != Some(self.decision_for(t, &t.url, mode).engine)
        });
        if will_close {
            self.set_panel(Panel::Confirm(mode));
        } else {
            self.route_change(mode, None);
        }
    }
}
