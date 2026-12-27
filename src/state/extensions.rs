//! Extension discovery and action views belong to the current WebView2 profile.
use super::*;

impl App {
    pub fn extension_page(&self) -> Option<&chromium::Page> {
        self.tabs
            .iter()
            .find_map(|t| t.page.as_ref())
            .or(self.extension_host.as_ref())
    }
    pub(super) fn extension_host_error(&mut self, msg: String) {
        self.host_ticket = 0;
        self.set_panel(Panel::Page);
        self.notice(format!("Unable to start extensions. {msg}"));
        self.refresh();
    }
    pub(super) fn query_extensions(&mut self) {
        self.extension_query = None;
        if self.private || self.isolated || self.adding_bitwarden || self.prefs.mode == Mode::Lite {
            return;
        }
        if self.extension_page().is_none()
            && self.host_ticket == 0
            && matches!(
                self.panel,
                Panel::Vault
                    | Panel::Bitwarden
                    | Panel::DownloadBitwarden
                    | Panel::Extensions
                    | Panel::Addons
            )
        {
            // Start the profile without opening a website or adding a browser tab.
            self.serial += 1;
            self.host_ticket = self.serial;
            self.init_edge(self.serial);
            return;
        }
        self.serial += 1;
        let request = self.serial;
        if let Some(page) = self.extension_page() {
            match page.extensions(self.hwnd, request) {
                Ok(()) => self.extension_query = Some(request),
                Err(e) => self.handle_extension_error(e.to_string()),
            }
        }
    }
    fn handle_extension_error(&mut self, error: String) {
        if self.panel == Panel::Vault {
            self.set_panel(Panel::Extensions);
        }
        if matches!(
            self.panel,
            Panel::Extensions | Panel::Addons | Panel::Bitwarden
        ) {
            self.notice(error);
        }
    }
    #[cfg(debug_assertions)]
    pub fn pending_extension_query(&self) -> Option<u64> {
        self.extension_query
    }

    pub(super) fn bitwarden(&mut self) {
        if self.private || self.isolated {
            return;
        }
        self.extension_selected = None;
        if self.prefs.mode == Mode::Lite {
            self.set_panel(Panel::Engines);
            self.notice("Bitwarden needs Chromium. Choose Auto or Chromium.");
        } else if self.adding_bitwarden {
            self.set_panel(Panel::DownloadBitwarden);
        } else if self.prefs.bitwarden_id.is_some() {
            self.set_panel(Panel::Vault);
        } else {
            self.set_panel(Panel::Bitwarden);
        }
    }
    fn open_vault(&mut self, extensions: &[chromium::Extension]) {
        if self.vault_ticket != 0 || self.panel != Panel::Vault {
            return;
        }
        let expected = self
            .extension_selected
            .as_ref()
            .or(self.prefs.bitwarden_id.as_ref());
        let installed = extensions.iter().find(|ext| Some(&ext.id) == expected);
        let Some(ext) = installed else {
            if self.extension_selected.is_some() {
                self.set_panel(Panel::Addons);
                self.notice("That extension is no longer installed.");
                return;
            }
            self.prefs.bitwarden_id = None;
            self.save_prefs();
            self.set_panel(Panel::Bitwarden);
            return;
        };
        if !ext.enabled {
            self.set_panel(Panel::Extensions);
            self.notice("Enable the extension first.");
            return;
        }
        // Early packages stored only the managed ID. Recover its declared
        // document from the installed manifest without relying on a fixed path.
        if self.prefs.bitwarden_id.as_ref() == Some(&ext.id)
            && !self.prefs.extension_actions.contains_key(&ext.id)
        {
            if let Some(path) = tools::ExtensionAction::manifest(&bitwarden::folder(&self.base)) {
                self.prefs.extension_actions.insert(
                    ext.id.clone(),
                    tools::ExtensionAction {
                        label: "Bitwarden".into(),
                        path,
                    },
                );
                self.save_prefs();
            }
        }
        let url = self
            .prefs
            .extension_actions
            .get(&ext.id)
            .and_then(|entry| entry.url(&ext.id));
        let Some((env, page)) = self.env.as_ref().zip(url) else {
            self.set_panel(Panel::Extensions);
            self.notice("Could not open this extension in the current profile.");
            return;
        };
        self.serial += 1;
        self.vault_ticket = self.serial;
        let Some(parent) = self.popup.as_ref().map(|p| p.hwnd) else {
            return;
        };
        if let Err(e) = chromium::Vault::create(env, self.hwnd, parent, self.serial, page) {
            self.set_panel(Panel::Extensions);
            self.notice(e.to_string());
        }
    }
    pub(super) fn bitwarden_ready(&mut self) {
        let Some(job) = self.bitwarden_job.take() else {
            return;
        };
        let result = job
            .join()
            .unwrap_or_else(|_| Err("The download stopped.".into()));
        if self.panel != Panel::DownloadBitwarden {
            return;
        }
        let result = result.and_then(|folder| {
            let page = self
                .extension_page()
                .ok_or("Chromium could not load the extension.")?;
            page.install_bitwarden(self.hwnd, &folder)
                .map_err(|e| e.to_string())
        });
        match result {
            Ok(()) => {
                self.adding_bitwarden = true;
                self.extension_query = None;
            }
            Err(e) => {
                self.set_panel(Panel::Bitwarden);
                self.notice(e);
            }
        }
        self.refresh();
    }

    // A list requested before an install, a different panel or a change
    // of engine cannot be used to prune the current profile's actions.
    pub(super) fn receive_extensions(
        &mut self,
        request: u64,
        r: Result<Vec<chromium::Extension>, String>,
    ) {
        if self.extension_query != Some(request) {
            return;
        }
        self.extension_query = None;
        match r {
            Ok(v) => {
                let enabled = v.iter().any(|e| e.enabled);
                if enabled != self.prefs.has_extensions {
                    self.prefs.has_extensions = enabled;
                    self.save_prefs();
                }
                if self.panel == Panel::Vault {
                    self.open_vault(&v);
                } else if matches!(self.panel, Panel::Extensions | Panel::Addons) {
                    let keep = |id: &String| v.iter().any(|e| &e.id == id);
                    let old = self.prefs.extension_actions.len();
                    let pins = self.prefs.pinned.len();
                    self.prefs.extension_actions.retain(|id, _| keep(id));
                    self.prefs
                        .pinned
                        .retain(|tool| !matches!(tool,tools::Tool::Extension(id) if !keep(id)));
                    if self.prefs.bitwarden_id.as_ref().is_some_and(|id| !keep(id)) {
                        self.prefs.bitwarden_id = None;
                        self.save_prefs();
                    } else if old != self.prefs.extension_actions.len()
                        || pins != self.prefs.pinned.len()
                    {
                        self.save_prefs();
                    }
                    self.extensions = v;
                    if self.panel == Panel::Addons {
                        self.position_popup();
                    }
                }
            }
            Err(e) => self.handle_extension_error(e),
        }
        self.refresh();
    }
}
