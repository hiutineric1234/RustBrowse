//! Extension discovery and action views belong to the current WebView2 profile.
use super::*;

/// Controllers, asynchronous requests and selection for this window's profile.
#[derive(Default)]
pub(crate) struct ExtensionState {
    pub(crate) installed: Vec<chromium::Extension>,
    pub(super) bitwarden_job: Option<bitwarden::Job>,
    pub(super) host: Option<chromium::Page>,
    pub(super) host_ticket: u64,
    pub(super) query: Option<u64>,
    pub(super) adding_bitwarden: bool,
    pub(crate) vault: Option<chromium::Vault>,
    pub(super) vault_ticket: u64,
    pub(crate) selected: Option<String>,
}

impl ExtensionState {
    fn close_vault(&mut self) {
        self.vault = None;
        self.vault_ticket = 0;
    }

    pub(super) fn retain_for_panel(&mut self, panel: &Panel) {
        if *panel != Panel::Vault {
            self.selected = None;
            self.close_vault();
        }
        if !matches!(
            panel,
            Panel::Extensions
                | Panel::Addons
                | Panel::Vault
                | Panel::Bitwarden
                | Panel::DownloadBitwarden
                | Panel::Install(_)
                | Panel::RemoveExt(_)
        ) && !self.adding_bitwarden
        {
            self.host_ticket = 0;
            self.host = None;
        }
        if !matches!(
            panel,
            Panel::Extensions | Panel::Addons | Panel::RemoveExt(_) | Panel::Install(_)
        ) {
            self.installed.clear();
        }
    }
}

impl App {
    pub(super) fn open_extension_link(&mut self, url: String) {
        if self.panel == Panel::Vault
            && self
                .extensions
                .vault
                .as_ref()
                .and_then(|v| v.external_link.as_ref())
                == Some(&url)
            && model::web(&url)
            && url.starts_with("https://")
        {
            self.new_tab();
            self.load(url);
        }
    }
    pub(super) fn open_extension(&mut self, id: String) {
        if self.prefs.mode == Mode::Lite {
            self.set_panel(Panel::Engines);
            self.notice("Extensions require Chromium.");
        } else if self.prefs.extension_actions.contains_key(&id) {
            if self.panel == Panel::Vault && self.extensions.selected.as_deref() == Some(&id) {
                self.do_action(Action::ExitPanel);
            } else {
                self.extensions.close_vault();
                self.extensions.selected = Some(id);
                self.set_panel(Panel::Vault);
            }
        }
    }
    pub(super) fn toggle_bitwarden(&mut self) {
        if self.panel == Panel::Vault && self.extensions.selected.is_some() {
            self.extensions.close_vault();
            self.bitwarden();
        } else if matches!(
            self.panel,
            Panel::Bitwarden | Panel::Vault | Panel::DownloadBitwarden
        ) {
            self.do_action(Action::ExitPanel);
        } else {
            self.bitwarden();
        }
    }
    pub(super) fn choose_extension(&mut self) {
        if let Some(dir) = chromium::choose_extension(self.hwnd) {
            if std::path::Path::new(&dir).join("manifest.json").is_file() {
                self.set_panel(Panel::Install(dir));
            } else {
                self.notice("Select a folder containing manifest.json.");
            }
        }
    }
    pub(super) fn change_extension(&mut self, id: String) {
        if let Some(ext) = self.extensions.installed.iter().find(|e| e.id == id) {
            if let Err(e) = ext.change(self.hwnd, false) {
                self.notice(e.to_string());
            }
        }
    }
    pub(super) fn extension_action_found(&mut self, id: String, entry: tools::ExtensionAction) {
        self.extensions.query = None;
        if !self.private
            && !self.isolated
            && entry.url(&id).is_some()
            && self.prefs.bitwarden_id.as_ref() != Some(&id)
        {
            self.prefs.extension_actions.insert(id, entry);
            self.save_prefs();
        }
    }
    pub(super) fn bitwarden_added(
        &mut self,
        result: Result<(String, tools::ExtensionAction), String>,
    ) {
        self.extensions.adding_bitwarden = false;
        match result {
            Ok((id, action)) => {
                self.prefs.extension_actions.insert(id.clone(), action);
                self.prefs.bitwarden_id = Some(id);
                self.prefs.has_extensions = true;
                self.save_prefs();
                if self.panel == Panel::DownloadBitwarden {
                    self.bitwarden();
                } else {
                    self.query_extensions();
                    self.notice("Bitwarden installed. Open it with the key button.");
                }
            }
            Err(e) => {
                if self.panel == Panel::DownloadBitwarden {
                    self.set_panel(if self.player.is_some() {
                        Panel::Bitwarden
                    } else {
                        Panel::Extensions
                    });
                }
                self.notice(e);
            }
        }
        self.refresh();
    }
    pub(super) fn vault_ready(&mut self, id: u64, result: Result<chromium::Vault, String>) {
        if self.panel == Panel::Vault && id == self.extensions.vault_ticket {
            match result {
                Ok(v) => {
                    self.extensions.vault = Some(v);
                    self.layout();
                    if self.active {
                        if let Some(v) = self.extensions.vault.as_ref() {
                            v.focus();
                        }
                    }
                }
                Err(e) => {
                    self.extension_problem(e);
                }
            }
            self.refresh();
        }
    }
    pub(super) fn offer_extension_link(&mut self, id: u64, url: String) {
        if self.panel == Panel::Vault {
            // Extensions may start welcome links during setup. Keep these
            // separate from website requests and require a native click.
            if let Some(v) = self
                .extensions
                .vault
                .as_mut()
                .filter(|_| id == self.extensions.vault_ticket)
            {
                v.external_link = Some(url);
                self.refresh();
            }
        }
    }

    pub fn extension_page(&self) -> Option<&chromium::Page> {
        self.tabs
            .iter()
            .find_map(|t| t.page.as_ref())
            .or(self.extensions.host.as_ref())
    }
    pub(super) fn extension_host_error(&mut self, msg: String) {
        self.extensions.host_ticket = 0;
        self.set_panel(Panel::Page);
        self.notice(format!("Unable to start extensions. {msg}"));
        self.refresh();
    }
    pub(super) fn query_extensions(&mut self) {
        self.extensions.query = None;
        if self.private || self.extensions.adding_bitwarden || self.prefs.mode == Mode::Lite {
            return;
        }
        if self.isolated && !self.panel.bitwarden() {
            return;
        }
        if self.extension_page().is_none()
            && self.extensions.host_ticket == 0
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
            let ticket = self.renderer.tickets.issue();
            self.extensions.host_ticket = ticket;
            self.init_edge(ticket);
            return;
        }
        let request = self.renderer.tickets.issue();
        if let Some(page) = self.extension_page() {
            match page.extensions(self.hwnd, request) {
                Ok(()) => self.extensions.query = Some(request),
                Err(e) => self.handle_extension_error(e.to_string()),
            }
        }
    }
    pub(super) fn extension_problem(&mut self, error: impl Into<String>) {
        // The full extension manager has no navigation in the Play shell.
        self.set_panel(if self.player.is_some() {
            Panel::Page
        } else {
            Panel::Extensions
        });
        self.notice(error);
    }
    fn handle_extension_error(&mut self, error: String) {
        if self.panel == Panel::Vault {
            self.extension_problem(error);
            return;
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
        self.extensions.query
    }

    pub(super) fn bitwarden(&mut self) {
        if self.private {
            return;
        }
        self.extensions.selected = None;
        if self.prefs.mode == Mode::Lite {
            self.set_panel(Panel::Engines);
            self.notice("Bitwarden needs Chromium. Choose Auto or Chromium.");
        } else if self.extensions.adding_bitwarden {
            self.set_panel(Panel::DownloadBitwarden);
        } else if self.prefs.bitwarden_id.is_some() {
            self.set_panel(Panel::Vault);
        } else {
            self.set_panel(Panel::Bitwarden);
        }
    }
    fn open_vault(&mut self, extensions: &[chromium::Extension]) {
        if self.extensions.vault_ticket != 0 || self.panel != Panel::Vault {
            return;
        }
        let expected = self
            .extensions
            .selected
            .as_ref()
            .or(self.prefs.bitwarden_id.as_ref());
        let installed = extensions.iter().find(|ext| Some(&ext.id) == expected);
        let Some(ext) = installed else {
            if self.extensions.selected.is_some() {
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
            if self.player.is_some() && self.extensions.selected.is_none() {
                self.set_panel(Panel::Bitwarden);
            } else {
                self.extension_problem("Enable the extension first.");
            }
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
        let Some((env, page)) = self.renderer.env.as_ref().zip(url) else {
            self.extension_problem("Could not open this extension in the current profile.");
            return;
        };
        let ticket = self.renderer.tickets.issue();
        self.extensions.vault_ticket = ticket;
        let Some(parent) = self.popup.as_ref().map(|p| p.hwnd) else {
            self.extensions.vault_ticket = 0;
            self.set_panel(Panel::Page);
            self.notice("Could not open the Bitwarden window.");
            return;
        };
        if let Err(e) = chromium::Vault::create(env, self.hwnd, parent, ticket, page) {
            self.extension_problem(e.to_string());
        }
    }
    pub(super) fn bitwarden_ready(&mut self) {
        let Some(job) = self.extensions.bitwarden_job.take() else {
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
                self.extensions.adding_bitwarden = true;
                self.extensions.query = None;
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
        if self.extensions.query != Some(request) {
            return;
        }
        self.extensions.query = None;
        match r {
            Ok(v) => {
                let enabled = v.iter().any(|e| e.enabled);
                if enabled != self.prefs.has_extensions {
                    self.prefs.has_extensions = enabled;
                    self.save_prefs();
                }
                if self.panel == Panel::Vault {
                    self.open_vault(&v);
                } else if self.panel == Panel::Bitwarden && self.prefs.bitwarden_id.is_some() {
                    let managed = v
                        .iter()
                        .find(|e| Some(&e.id) == self.prefs.bitwarden_id.as_ref());
                    match managed {
                        Some(e) if e.enabled => self.bitwarden(),
                        Some(_) => self.extensions.installed = v,
                        None => {
                            self.prefs.bitwarden_id = None;
                            self.save_prefs();
                        }
                    }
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
                    self.extensions.installed = v;
                    if pins != self.prefs.pinned.len() {
                        self.layout();
                    } else if self.panel == Panel::Addons {
                        self.position_popup();
                    }
                }
            }
            Err(e) => self.handle_extension_error(e),
        }
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_a_vault_invalidates_its_callback_but_preserves_a_needed_host() {
        let mut state = ExtensionState {
            selected: Some("fixture".to_string()),
            host_ticket: 12,
            vault_ticket: 13,
            ..Default::default()
        };
        state.retain_for_panel(&Panel::Vault);
        assert_eq!(state.vault_ticket, 13);
        state.retain_for_panel(&Panel::Extensions);
        assert_eq!(state.vault_ticket, 0);
        assert!(state.selected.is_none());
        assert_eq!(state.host_ticket, 12);
        state.adding_bitwarden = true;
        state.retain_for_panel(&Panel::Page);
        assert_eq!(state.host_ticket, 12);
        state.adding_bitwarden = false;
        state.retain_for_panel(&Panel::Page);
        assert_eq!(state.host_ticket, 0);
    }
}
