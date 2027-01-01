//! Update accepted document callbacks without replacing the tab or its renderer.
use super::*;

impl App {
    pub(super) fn document_title(&mut self, id: u64, title: String) {
        if let Some(i) = self.tab_index(id) {
            let title = clean_title(&title);
            if self.tabs[i].loading {
                self.tabs[i].received_title = !title.is_empty();
            }
            if !title.is_empty() && title != self.tabs[i].title {
                if self.remember_addresses() && !self.tabs[i].loading && self.sel == i {
                    self.suggestions.late_title(&self.tabs[i].url, &title);
                }
                let old_title = std::mem::replace(&mut self.tabs[i].title, title);
                // Coalesce frequent title updates on streaming and messaging sites.
                self.pending_save
                    .get_or_insert_with(|| Instant::now() + Duration::from_secs(2));
                if self.panel == Panel::FindTabs {
                    self.finder_title_changed(i, &old_title);
                }
                // Active Play has no title in its header. Usage rows get
                // a fresh title on the next sample, never at frame rate.
                if !self.minimized
                    && self.tabs[i].space == self.current().space
                    && ((self.player.is_none() && self.fullscreen.is_none()) || self.resting())
                {
                    self.refresh_chrome();
                    if self.peek_rail {
                        if let Some(pop) = &self.popup {
                            pop.refresh();
                        }
                    }
                }
            }
        }
    }

    pub(super) fn document_location(&mut self, id: u64, url: String) {
        if let Some(i) = self.tab_index(id) {
            if self.tabs[i].url != url {
                if host(&self.tabs[i].url) != host(&url) {
                    self.tabs[i].why = "The existing tab kept its engine during navigation.";
                }
                self.tabs[i].url = url;
                self.pending_save
                    .get_or_insert_with(|| Instant::now() + Duration::from_millis(600));
            }
            if i == self.sel
                && !self.panel.uses_edit()
                && !edit::modified(self.edit)
                && unsafe { GetFocus() } != self.edit
            {
                self.update_address();
            }
            self.refresh();
        }
    }

    pub(super) fn document_loaded(&mut self, i: usize, id: u64, ok: bool) {
        if ok && i == self.sel {
            self.detect_video(id);
        }
        if std::mem::take(&mut self.tabs[i].remember_visit)
            && ok
            && i == self.sel
            && self.remember_addresses()
        {
            let t = &self.tabs[i];
            let title = if !t.received_title
                || t.title == host(&t.url)
                || t.title == t.url
                || t.title == "New tab"
            {
                ""
            } else {
                &t.title
            };
            self.suggestions.accept(&t.url, title);
        }
        if ok && !self.isolated {
            if let Some(page) = &self.tabs[i].page {
                page.request_icon(self.hwnd, id);
            }
        }
        if let Some(p) = self.player.as_mut().filter(|_| i == self.sel) {
            let launch = std::mem::take(&mut p.pending_full);
            if launch && ok && i == self.sel && self.active && self.panel == Panel::Page {
                self.set_full(true);
            }
            self.layout();
        }
        if self.isolated && i == self.sel {
            self.game_loaded(ok);
        }
        if !ok && i == self.sel {
            self.notice("Page could not finish loading. Check your connection.");
        }
        self.refresh();
    }

    pub(super) fn volume_result(&mut self, i: usize, token: u64, result: i32) {
        let t = &mut self.tabs[i];
        if matches!(result, 1 | 2) {
            if t.volume.level > 0 && t.page.as_mut().is_some_and(|p| !p.mute_tab(false)) {
                t.volume.level = t.applied;
                self.notice("This runtime could not unmute the tab.");
            } else {
                t.applied = t.volume.level;
                if result == 2 && i == self.sel && self.panel == Panel::Volume {
                    self.notice("Ready for game audio in this tab.");
                }
            }
        } else if result == -2 && token & 1 == 0 {
            t.boost_id |= 1;
            t.retry_volume = Some(Instant::now() + Duration::from_millis(250));
        } else {
            t.volume.level = t.applied;
            t.volume.boost |= t.applied > 100;
            if i == self.sel && self.panel == Panel::Volume {
                self.notice(match result {
                    -2 => "Click Play on the video, then try again.",
                    -1 => "Protected or cross-site audio cannot be adjusted.",
                    _ => "Play audio or video on this page first.",
                });
            }
        }
        self.refresh();
    }

    pub(super) fn page_suspended(&mut self, id: u64, ok: bool) {
        if let Some(i) = self.tab_index(id) {
            if let Some(p) = &mut self.tabs[i].page {
                p.pending = false;
                p.suspended = ok;
                if !ok {
                    // Do not immediately issue another TrySuspend if the
                    // runtime has just declined to pause a parked page.
                    if self.tabs[i].parked == Some(Profile::Pause) {
                        self.tabs[i].parked = Some(Profile::Focus);
                        self.notice("The original tab is hidden. Windows could not pause it.");
                    } else if (self.isolated || i == self.sel)
                        && self
                            .player
                            .as_ref()
                            .is_some_and(|v| v.mode == Profile::Pause)
                    {
                        self.player.as_mut().unwrap().manual(Profile::Focus);
                        self.notice("Pause unavailable. Returned to Focus.");
                    }
                }
                self.layout();
            }
            self.refresh();
        }
    }
}
