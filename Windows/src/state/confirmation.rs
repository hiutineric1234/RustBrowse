//! User-confirmed actions revalidate their target before changing data.
use super::*;

impl App {
    pub(super) fn confirm_panel(&mut self) {
        match self.panel.clone() {
            Panel::Bitwarden if !self.private && self.prefs.bitwarden_id.is_some() => {
                if let Some(ext) = self
                    .extensions
                    .installed
                    .iter()
                    .find(|e| !e.enabled && self.prefs.bitwarden_id.as_ref() == Some(&e.id))
                {
                    if let Err(e) = ext.change(self.hwnd, false) {
                        self.notice(e.to_string());
                    }
                } else {
                    self.query_extensions();
                }
            }
            Panel::Bitwarden if !self.private => {
                if self.extensions.bitwarden_job.is_some() || self.extensions.adding_bitwarden {
                    self.notice("The previous download is still finishing.");
                } else {
                    match bitwarden::download(self.base.clone()) {
                        Ok(job) => {
                            self.extensions.bitwarden_job = Some(job);
                            self.set_panel(Panel::DownloadBitwarden);
                        }
                        Err(_) => self.notice("Cannot start the Bitwarden download."),
                    }
                }
            }
            Panel::ReloadForPlay => self.enter_play(true),
            Panel::LeavePlay if !self.isolated => {
                self.player = None;
                self.close_tab(self.sel);
            }
            Panel::LeavePlay if self.game.docked() => self.close_dock(),
            Panel::LeavePlay => {
                if let Some(p) = self.player.as_mut() {
                    p.manual(Profile::Focus);
                }
                self.tabs = vec![Tab::home()];
                self.sel = 0;
                self.select(0);
            }
            Panel::ClearVisits if !self.private && self.player.is_none() => {
                let cleared = self.suggestions.clear().is_ok();
                for t in &mut self.tabs {
                    t.remember_visit = false;
                }
                self.set_panel(Panel::Page);
                self.notice(if cleared {
                    "Recent addresses cleared."
                } else {
                    "Could not clear recent addresses. Original file preserved."
                });
            }
            Panel::ClearArchive => {
                if let Err(e) = self.imports.archive.clear(&self.base) {
                    self.notice(e);
                } else {
                    self.suggestions.invalidate_imports();
                    self.set_panel(Panel::Archive);
                }
            }
            Panel::Preview => {
                let applied = self.store.apply_import(
                    &self.base,
                    &mut self.imports.archive,
                    &mut self.library.lock().unwrap(),
                );
                match applied {
                    Ok(summary) => {
                        self.suggestions.invalidate_imports();
                        self.imports.archive = Default::default();
                        if let Err(e) = self.imports.archive.load(&self.base) {
                            self.set_panel(Panel::Tools);
                            self.notice(e);
                        } else {
                            self.set_panel(Panel::Archive);
                            match summary.shared {
                                    Some(shared) => self.notice(format!("Imported {} links   ·   {} saved groups   ·   {shared} bookmarks in Library",summary.links,summary.groups)),
                                    None => self.notice("Imported locally. Bookmarks could not be copied to the sync library."),
                                }
                        }
                    }
                    Err(e) => self.notice(e),
                }
            }
            Panel::Install(dir) => {
                self.set_panel(Panel::Extensions);
                if let Some(p) = self.extension_page() {
                    if let Err(e) = p.install(self.hwnd, &dir) {
                        self.notice(e.to_string());
                    }
                }
            }
            Panel::RemoveSite(i) => {
                if i < self.prefs.sites.len() {
                    self.prefs.sites.remove(i);
                    self.save_prefs();
                }
                self.set_panel(Panel::Sites);
                self.scroll = i.min(self.prefs.sites.len().saturating_sub(self.rows()));
            }
            Panel::RemoveExt(id) => {
                if let Some(ext) = self.extensions.installed.iter().find(|e| e.id == id) {
                    if let Err(e) = ext.change(self.hwnd, true) {
                        self.notice(e.to_string());
                    }
                }
                self.set_panel(Panel::Extensions);
            }
            Panel::CloseGroup(g) => self.close_group(&g),
            Panel::RemoveSpace(id) => self.remove_space(id),
            Panel::DeleteSaved(i) => {
                self.store.remove(i);
                self.set_panel(Panel::Groups(true));
            }
            Panel::Confirm(mode) => self.route_change(mode, None),
            Panel::ConfirmTab(id, url, engine) => {
                if self.current().id == id && self.current().url == url {
                    self.choose_tab_engine(engine, true);
                } else {
                    self.set_panel(Panel::Engines);
                    self.notice("The tab changed. Check the address before switching engines.");
                }
            }
            Panel::ConfirmSite(site, engine) => {
                if !site.is_empty() && host(&self.current().url) == site {
                    self.route_change(Mode::Auto, Some(engine));
                } else {
                    self.set_panel(Panel::Engines);
                    self.notice("The site changed. Review its engine setting again.");
                }
            }
            Panel::Remove(item) => {
                let result = self.library.lock().unwrap().remove_if_current(&item);
                self.set_panel(Panel::Library(self.was_tabs));
                if let Err(e) = result {
                    self.notice(e);
                }
            }
            Panel::Discard => {
                let mut n = 0;
                let opener = self.current().opener;
                let split = self.splits.get(&self.current().space);
                for (i, t) in self.tabs.iter_mut().enumerate() {
                    if i != self.sel
                        && !split.is_some_and(|tree| tree.contains(split::Pane::Tab(t.id)))
                        && t.ticket != 0
                        && opener != Some(t.ticket)
                        && t.url != "about:blank"
                        && t.parked.is_none()
                        && !t.page.as_ref().is_some_and(|p| p.busy_audio())
                    {
                        t.off();
                        n += 1;
                    }
                }
                self.set_panel(Panel::Page);
                self.notice(format!("Unloaded {n} tabs. Select one to reload it."));
            }
            _ => {}
        }
    }
}
