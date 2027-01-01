//! Dispatch callbacks on the UI thread. Only accepted events reach the common
//! origin check, finder refresh, session bookkeeping and timer scheduling.
use super::*;

impl App {
    pub fn event(&mut self, event: Event) {
        #[cfg(debug_assertions)]
        if let Some(runner) = self.probe.as_ref() {
            runner.trace_travel(self, &event);
        }
        let check_origin = self.fullscreen.is_some()
            && matches!(
                &event,
                Event::Location(..)
                    | Event::ServoLocation
                    | Event::Action(_)
                    | Event::Failed(_)
                    | Event::Exited(_)
            );
        let persist = event.affects_session(self.player.is_some() && !self.isolated);
        let refresh_finder = self.panel == Panel::FindTabs
            && (persist
                || matches!(
                    &event,
                    Event::Created(..)
                        | Event::Layout
                        | Event::Location(..)
                        | Event::ServoLocation
                        | Event::External(_)
                ));
        match event {
            #[cfg(debug_assertions)]
            Event::GameSample(phase) if self.game.test && self.isolated && self.probe.is_none() => {
                probe::game::sample(self, phase)
            }
            #[cfg(debug_assertions)]
            Event::GameSample(_) => {}
            Event::Game(signal, other) => self.game_signal(signal, other),
            Event::PlayUsage(from, value) => self.receive_play_usage(from, value),
            Event::Renderers(id, result) => self.receive_renderers(id, result),
            Event::SplitChanged => {}
            Event::Preference(action) => self.setting_action(action),
            Event::RailPeek(_) if self.tab_drag.is_some() => {}
            Event::RailPeek(open) => {
                let open = open
                    && !self.suggestions.visible()
                    && self.prefs.hover_tabs
                    && self.panel == Panel::Page
                    && self.rail_width() == 56
                    && !self.minimized;
                if self.peek_rail != open {
                    self.peek_rail = open;
                    self.position_popup();
                }
            }
            Event::BrowserFocus => self.activate_game(false),
            Event::Address(change) => self.address_change(change),
            Event::FindQuery => {
                self.read_finder();
            }
            Event::CanvasPress(id) => self.activate_canvas_body(id),
            Event::PageFocus(ticket) => {
                if self.splitting()
                    && self.current().ticket != ticket
                    && self
                        .tab_index(ticket)
                        .and_then(|i| self.tabs[i].page.as_ref())
                        .is_some_and(|p| {
                            !p.owns_focus() || self.on_canvas() && self.canvas.moving()
                        })
                {
                    return;
                }
                // WebView2 focus notifications are queued. A more recent
                // command may already have put the caret in a popup or the
                // address bar. Never dismiss that editor with a stale event.
                let focus = unsafe { GetFocus() };
                let popup_focus = self.popup.as_ref().is_some_and(|p| p.owns_input(focus));
                if self
                    .tab_index(ticket)
                    .is_some_and(|i| self.tabs[i].page.is_some())
                    && (focus == self.edit
                        || popup_focus
                        || (self.panel.floating() && focus == self.hwnd))
                {
                    return;
                }
                self.game_focus(ticket);
                self.focus_pane(ticket);
                // A renderer is a separate child window. Pointer messages over
                // its surface never reach the browser's own WM_LBUTTONDOWN.
                if self.current().ticket == ticket
                    && (self.panel.engine_menu()
                        || self.panel.organizer()
                        || self.panel == Panel::Split
                        || (self.panel == Panel::Profiles && !self.profiles_pinned))
                {
                    self.set_panel(Panel::Page);
                    self.focus_web();
                }
            }
            Event::ExtensionAction(id, entry) => self.extension_action_found(id, entry),
            Event::BitwardenAdded(result) => self.bitwarden_added(result),
            Event::VaultReady(id, result) => self.vault_ready(id, result),
            Event::VaultClosed(id, failed)
                if id == self.extensions.vault_ticket && self.panel == Panel::Vault =>
            {
                if failed {
                    self.extension_problem("WebView2 could not open this extension page.");
                    self.refresh();
                } else {
                    self.do_action(Action::ExitPanel);
                }
            }
            Event::VaultClosed(..) => {}
            Event::Extensions(request, result) => self.receive_extensions(request, result),
            Event::Updated(r) => {
                if let Err(e) = r {
                    self.notice(format!("Extension change failed. {e}"));
                } else {
                    self.notice("Extensions updated. Reload your page to apply changes.");
                }
                self.query_extensions();
                self.refresh();
            }
            Event::ServoLocation => self.sync_servo(),
            Event::Restore => {
                self.select_restored(self.sel);
                if self.home() {
                    self.game_loaded(true);
                }
            }
            Event::External(url) => {
                if !self.private && !self.isolated && navigable(&url) {
                    if self.player.is_some() {
                        self.back_to_browser(true);
                    } else if !self.home() || edit::modified(self.edit) {
                        self.new_tab();
                    }
                    self.load(url);
                    self.store_tabs();
                }
            }
            Event::Action(a) => self.do_action(a),
            Event::Appearance(trigger) => {
                self.sync_appearance(trigger);
                return;
            }
            Event::Activate(yes) => {
                if yes {
                    self.sync_appearance(appearance::Trigger::Refresh);
                }
                self.active = yes;
                if !yes {
                    self.close_addresses();
                    self.end_canvas_motion();
                    self.reset_shine();
                }
                self.activate_game(yes);
                if !yes {
                    self.cancel_rail_drag();
                }
                if !yes && self.peek_rail {
                    self.peek_rail = false;
                    self.position_popup();
                }
                self.update_full_exit();
                if self.player.is_some() {
                    self.layout();
                } else {
                    self.refresh();
                }
            }
            Event::WindowVisibility => self.update_display_request(),
            Event::ParentMoved => {
                if !self.minimized {
                    for page in self.tabs.iter().filter_map(|t| t.page.as_ref()) {
                        page.parent_moved();
                    }
                }
                return;
            }
            Event::SystemSleep(sleeping) => {
                self.display.suspend(sleeping);
                if !sleeping {
                    self.update_display_request();
                }
            }
            Event::Layout => self.layout(),
            Event::Environment(epoch, res) => {
                if self.environment_ready(epoch, res).is_break() {
                    return;
                }
            }
            Event::Created(id, res) => {
                if self.page_created(id, res).is_break() {
                    return;
                }
            }
            Event::Exited(pid) => self.renderer_exited(pid),
            Event::IconChanged(id) => {
                if let Some(i) = self.tab_index(id) {
                    if !self.tabs[i].loading {
                        if let Some(page) = &self.tabs[i].page {
                            page.request_icon(self.hwnd, id);
                        }
                    }
                }
            }
            Event::SiteIcon(id, version, image) => {
                if let Some(i) = self.tab_index(id) {
                    if self.tabs[i]
                        .page
                        .as_mut()
                        .is_some_and(|p| p.icon.accept(version, image))
                        && (self.panel == Panel::FindTabs
                            || self.tabs[i].space == self.current().space && self.rail_width() > 0)
                    {
                        self.refresh();
                    }
                }
            }
            Event::Title(id, title) => self.document_title(id, title),
            Event::Location(id, url) => self.document_location(id, url),
            Event::Loading(id, navigation, user, eligible) => {
                self.game.source_navigated(id);
                self.cancel_windows(id);
                if let Some(i) = self.tab_index(id) {
                    let remember = self.remember_addresses() && i == self.sel;
                    // A new link followed in the opener supersedes a return
                    // path to a child. Keep it during a lazy session restore.
                    if user && !(self.tabs[i].loading && self.tabs[i].navigation.is_none()) {
                        self.stacks.clear_forward(self.tabs[i].id);
                    }
                    self.tabs[i].track_visit(navigation, user, remember && eligible);
                    self.tabs[i].begin_navigation(navigation);
                    self.refresh();
                }
            }
            Event::NewDocument(id, navigation) => {
                if let Some(i) = self.tab_index(id) {
                    self.tabs[i].new_document(navigation);
                    if i == self.sel && self.panel == Panel::Volume {
                        self.refresh();
                    }
                }
            }
            Event::Loaded(id, navigation, ok) => {
                if let Some(i) = self.tab_index(id) {
                    if !self.tabs[i].finish_navigation(navigation) {
                        return;
                    }
                    self.document_loaded(i, id, ok);
                }
            }
            Event::Volume(ticket, token, result) => {
                if let Some(i) = self.tab_index(ticket) {
                    if self.tabs[i].boost_id != token {
                        return;
                    }
                    self.volume_result(i, token, result);
                }
            }
            Event::Suspended(id, ok) => self.page_suspended(id, ok),
            Event::NewWindow(id, request) => self.request_window(id, request),
            Event::WindowClosed(id) => self.window_closed(id),
            Event::ExtensionLink(id, url) => self.offer_extension_link(id, url),
            Event::AudioStarted(ticket) => self.detect_video(ticket),
            Event::DetectedVideo(ticket, generation) => self.detected_video(ticket, generation),
            Event::VideoFeedback(ticket, result) => self.video_feedback(ticket, result),
            Event::Video(id, full) => {
                if self.tab_index(id) == Some(self.sel)
                    && self.panel == Panel::Page
                    && !self.resting()
                {
                    if full {
                        if self.game.docked() && !self.pop_out() {
                            return;
                        }
                        if self.fullscreen.as_ref().is_some_and(|s| s.borderless) {
                            self.set_full(false);
                        }
                        if self.fullscreen.is_none() {
                            self.set_full(true);
                            self.video = self.fullscreen.is_some();
                        }
                    } else if self.video {
                        self.set_full(false);
                    }
                }
            }
            Event::Unresponsive(id) => {
                // WebView2 may repeat this notification while a script is
                // busy. Don't discard the page or interrupt an active edit.
                if self.on_canvas()
                    && self.panel == Panel::Page
                    && !self.minimized
                    && self.current().ticket == id
                    && !self.current().reported_stall
                    && self
                        .current()
                        .page
                        .as_ref()
                        .is_some_and(|p| p.visible && !p.suspended)
                    && !self.suggestions.visible()
                    && unsafe { GetFocus() } != self.edit
                {
                    self.tabs[self.sel].reported_stall = true;
                    self.notice(
                        "Page not responding. Wait or select its title again to restore focus.",
                    );
                    self.refresh();
                }
            }
            Event::Failed(id) => {
                self.cancel_windows(id);
                if let Some(i) = self.tab_index(id) {
                    self.tabs[i].fail("The web process stopped. Reload to continue.".into());
                    self.layout();
                }
            }
            Event::Tick => {
                self.tick();
                #[cfg(debug_assertions)]
                if let Some(mut p) = self.probe.take() {
                    p.run(self);
                    self.probe = Some(p);
                }
            }
        }
        if check_origin || (self.fullscreen.is_some() && !self.current().live()) {
            self.check_full_origin();
        }
        if refresh_finder && self.panel == Panel::FindTabs {
            self.rebuild_finder(true);
        }
        if persist {
            self.store_tabs();
        }
        self.schedule();
    }
}
