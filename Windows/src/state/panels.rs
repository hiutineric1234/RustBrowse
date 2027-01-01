//! Panel lifetime, back navigation and scrolling. Popup rendering belongs to the UI.
use super::*;

impl Panel {
    pub(crate) fn bitwarden(&self) -> bool {
        matches!(
            self,
            Self::Bitwarden | Self::DownloadBitwarden | Self::Vault
        )
    }
    pub(crate) fn play_overlay(&self) -> bool {
        self.bitwarden()
            || matches!(
                self,
                Self::Profiles | Self::AfkTimer(_) | Self::GameUsage | Self::Volume | Self::Music
            )
    }
    pub fn engine_menu(&self) -> bool {
        matches!(
            self,
            Self::Engines
                | Self::SiteRules
                | Self::EngineDefaults
                | Self::ConfirmTab(..)
                | Self::ConfirmSite(..)
                | Self::Confirm(_)
        )
    }
    pub fn tool_menu(&self) -> bool {
        matches!(self, Self::Tools | Self::Category(_) | Self::Addons)
    }
    pub fn floating(&self) -> bool {
        self.engine_menu()
            || self.organizer()
            || matches!(
                self,
                Self::Split
                    | Self::Profiles
                    | Self::FindTabs
                    | Self::GameUsage
                    | Self::Tools
                    | Self::Category(_)
                    | Self::Addons
                    | Self::Music
                    | Self::Volume
                    | Self::Vault
                    | Self::Bitwarden
                    | Self::DownloadBitwarden
            )
    }
    pub fn shows_page(&self) -> bool {
        self == &Self::Page || self.floating()
    }
}

impl App {
    pub(crate) fn set_panel(&mut self, p: Panel) {
        self.close_addresses();
        if p.floating() {
            self.sync_appearance(appearance::Trigger::Popup);
        }
        self.hints.hide();
        self.cancel_rail_drag();
        if matches!(self.panel, Panel::AfkTimer(_)) {
            self.timer_voice.stop_preview();
        }
        self.extensions.retain_for_panel(&p);
        if self.fullscreen.is_some()
            && p != Panel::Page
            && !(self.player.is_some() && p.play_overlay())
        {
            self.set_full(false);
        }
        if p != Panel::Sync {
            self.pairing = None;
        }
        if let Panel::Library(tabs) = p {
            self.was_tabs = tabs;
        }
        let was_group = self.panel.uses_edit();
        self.imports.retain_for_panel(&p);
        if p != Panel::Page {
            self.peek_rail = false;
        }
        if !p.organizer() {
            self.organizing_tab = None;
        } else if self.organizing_tab.is_none() || matches!(p, Panel::Groups(_) | Panel::Spaces) {
            // A window-wide command must never inherit an unrelated row's
            // context. Only the dedicated tab menus follow that background ID.
            self.organizing_tab = Some(self.current().id);
        }
        if let Panel::EditGroup(name) = &p {
            self.pending_color = name
                .as_ref()
                .map_or_else(|| self.next_group_color(), |n| self.group_style(n).color);
        }
        if let Panel::EditSpace(id) = &p {
            self.pending_color = self
                .spaces
                .iter()
                .find(|s| Some(s.id) == *id)
                .map(|s| s.color)
                .unwrap_or(self.spaces.len() as u8 % session::PALETTE_SIZE);
        }
        if self.panel == Panel::FindTabs || p == Panel::FindTabs {
            self.finder = Default::default();
        }
        if p != Panel::Profiles {
            self.profiles_pinned = false;
        }
        self.panel = p;
        if !self.panel.floating() {
            self.glass.forget(crate::paint::Art::Popup);
        }
        self.reset_shine();
        self.scroll = 0;
        if self.panel == Panel::FindTabs {
            self.rebuild_finder(false);
        }
        self.hover = None;
        self.toast = None;
        if self.panel == Panel::Archive {
            edit::set(
                self.edit,
                &self.imports.archive.query,
                "Search titles, folders or addresses",
            );
        } else if let Panel::SiteAddress(index) = self.panel {
            let start = index
                .and_then(|i| self.prefs.sites.get(i))
                .map(|s| s.url.as_str())
                .unwrap_or_else(|| {
                    if self.home() {
                        ""
                    } else {
                        self.current().url.as_str()
                    }
                });
            edit::set(self.edit, start, "example.com");
        } else if let Panel::SiteName(_, ref site) = self.panel {
            edit::set(self.edit, &site.title, "Website name");
        } else if was_group {
            self.update_address();
        }
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
        self.layout();
        if matches!(
            self.panel,
            Panel::Extensions | Panel::Addons | Panel::Vault | Panel::Bitwarden
        ) {
            self.query_extensions();
        }
        if self.panel.site_form() {
            self.focus_edit();
        } else if self.panel.has_name_field() {
            self.prepare_name_field();
        }
    }
    pub(super) fn close_panel(&mut self) {
        match self.panel {
            Panel::SiteName(..) | Panel::SiteAddress(Some(_)) | Panel::RemoveSite(_) => {
                self.set_panel(Panel::Sites)
            }
            Panel::ConfirmTab(..)
            | Panel::EngineDefaults
            | Panel::SiteRules
            | Panel::ConfirmSite(..) => self.set_panel(Panel::Engines),
            Panel::EditSpace(_) | Panel::RemoveSpace(_) => self.set_panel(Panel::Spaces),
            Panel::DeleteSaved(_) => self.set_panel(Panel::Groups(true)),
            Panel::CloseGroup(_) => self.set_panel(Panel::Groups(false)),
            Panel::Sources => self.set_panel(Panel::Import),
            Panel::Preview | Panel::Reading => self.review_back(),
            Panel::ClearArchive => self.set_panel(Panel::Archive),
            _ => {
                let preserve = self.panel.floating() && edit::modified(self.edit);
                if !(self.player.is_some() && self.panel.play_overlay()) {
                    self.set_full(false);
                }
                self.set_panel(Panel::Page);
                if preserve {
                    unsafe {
                        let _ = SetFocus(Some(self.edit));
                    }
                } else {
                    self.update_address();
                    self.focus_web();
                }
            }
        }
    }

    pub(super) fn scroll_panel(&mut self, change: i32) {
        let max = match self.panel {
            Panel::FindTabs => return self.scroll_finder(change),
            Panel::GameUsage => self.usage.rows.len().saturating_sub(self.usage_rows()),
            _ if self.panel.tool_menu() => self.menu_tools().len().saturating_sub(self.menu_rows()),
            _ => {
                let n = match self.panel {
                    Panel::Archive => self.imports.archive.visible.len(),
                    Panel::Sources => self.imports.sources.len(),
                    Panel::Extensions => self.extensions.installed.len(),
                    Panel::Sites => self.prefs.sites.len(),
                    Panel::Split => self.split_candidates().len(),
                    Panel::Spaces => self.spaces.len(),
                    Panel::TabSpaces => self.spaces.len().saturating_sub(1),
                    Panel::Groups(true) => self.saved().len(),
                    Panel::Groups(false) | Panel::TabGroups => self.group_choices().len(),
                    _ => self
                        .library
                        .lock()
                        .unwrap()
                        .data
                        .active(if self.was_tabs { "tab" } else { "bookmark" })
                        .len(),
                };
                n.saturating_sub(self.rows())
            }
        };
        self.scroll = self.scroll.saturating_add_signed(change as isize).min(max);
    }

    pub fn rows(&self) -> usize {
        if self.panel == Panel::Split {
            return self.split_rows();
        }
        if self.panel.organizer() {
            return self.organizer_rows();
        }
        ((self.h
            - HEADER
            - if self.panel == Panel::Archive {
                225
            } else {
                155
            })
            / 60)
            .max(1) as usize
    }
}
