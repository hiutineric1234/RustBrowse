//! User-confirmed actions revalidate their target before changing data.
use super::*;

impl App {
    pub(super) fn confirm_panel(&mut self) {
        match self.panel.clone() {
            Panel::ResetKeys => {
                self.prefs.keys.clear();
                self.set_panel(Panel::Keys);
                self.save_prefs();
            }
            Panel::Bitwarden if !self.private && !self.isolated => {
                if self.bitwarden_job.is_some() || self.adding_bitwarden {
                    self.notice("The previous download is still finishing.");
                } else {
                    match bitwarden::download(self.base.clone()) {
                        Ok(job) => {
                            self.bitwarden_job = Some(job);
                            self.set_panel(Panel::DownloadBitwarden);
                        }
                        Err(_) => self.notice("Cannot start the Bitwarden download."),
                    }
                }
            }
            Panel::LaunchPlay => self.open_isolated_player(),
            Panel::ReloadForPlay => self.enter_play(true),
            Panel::LeavePlay if !self.isolated => {
                self.player = None;
                self.close_tab(self.sel);
            }
            Panel::LeavePlay => {
                if let Some(p) = self.player.as_mut() {
                    p.manual(Profile::Focus);
                }
                self.tabs = vec![Tab::home()];
                self.sel = 0;
                self.select(0);
            }
            Panel::ClearArchive => {
                if let Err(e) = self.archive.clear(&self.base) {
                    self.notice(e);
                } else {
                    self.set_panel(Panel::Archive);
                }
            }
            Panel::Preview => {
                let existing = self.saved.len();
                let applied = self.archive.apply(
                    &self.base,
                    &mut self.library.lock().unwrap(),
                    &mut self.saved,
                );
                if self.saved.len() > existing {
                    self.groups_staged = true;
                }
                match applied {
                    Ok(summary) => {
                        self.archive = Default::default();
                        if let Err(e) = self.archive.load(&self.base) {
                            self.set_panel(Panel::Settings);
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
                if let Some(ext) = self.extensions.iter().find(|e| e.id == id) {
                    if let Err(e) = ext.change(self.hwnd, true) {
                        self.notice(e.to_string());
                    }
                }
                self.set_panel(Panel::Extensions);
            }
            Panel::CloseGroup(g) => {
                let active = self.current().group.clone();
                let current = self.sel;
                let prior_count = self.tabs[..current].iter().filter(|t| t.group != g).count();
                self.tabs.retain(|t| t.group != g);
                if self.tabs.is_empty() {
                    self.tabs.push(Tab::home());
                }
                self.sel = if active == g {
                    0
                } else {
                    prior_count.min(self.tabs.len() - 1)
                };
                self.select(self.sel);
            }
            Panel::DeleteSaved(i) => {
                if i < self.saved.len() {
                    self.saved.remove(i);
                }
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
                for (i, t) in self.tabs.iter_mut().enumerate() {
                    if i != self.sel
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
