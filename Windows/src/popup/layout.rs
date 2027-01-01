//! Position one child surface for a panel, address list, rail or notice.
//! No page resizes, and focus belongs to the editor or page until requested.
use super::*;

impl App {
    // The native address editor sits above the parent bitmap. A live
    // page's temporary notices use the existing popup instead, without
    // moving the editor, stealing focus or touching a WebView controller.
    pub(crate) fn live_notice(&self) -> bool {
        self.toast.is_some()
            && self.panel == Panel::Page
            && !self.minimized
            && !self.peek_rail
            && (self.splitting() || self.current().live() && !self.resting())
            && self.w >= 160
            && self.h >= 104
    }
    pub(crate) fn dismiss_notice(&mut self) {
        self.toast = None;
        if let Some(pop) = self.popup.as_mut().filter(|p| p.layer == Layer::Notice) {
            pop.position(Area::default(), self.scale, Layer::Hidden);
        }
    }

    pub fn position_popup(&mut self) {
        if self.panel != Panel::Page || self.minimized || self.rail_width() != 56 {
            self.peek_rail = false;
        }
        let notice = self.live_notice();
        let address = self.address_menu_rect();
        if !self.panel.floating() && !self.peek_rail && !notice && address.is_none()
            || self.minimized
            || self.panel == Panel::Profiles && self.compact_dock()
        {
            if let Some(v) = self.popup.as_mut() {
                v.position(Area::default(), self.scale, Layer::Hidden);
            }
            return;
        }
        if self.popup.is_none() {
            match Popup::new(self.hwnd) {
                Ok(v) => self.popup = Some(v),
                Err(_) => {
                    self.panel = Panel::Page;
                    self.profiles_pinned = false;
                    // Avoid trying to reopen a failed child window for this error.
                    if !notice {
                        self.toast = Some((
                            "Could not open the floating window.".into(),
                            std::time::Instant::now() + std::time::Duration::from_secs(4),
                        ));
                    }
                    return;
                }
            }
        }
        if let Some(area) = address {
            if let Some(pop) = self.popup.as_mut() {
                pop.name_entry(None, self.prefs.oled, self.prefs.large_text, self.colors);
                pop.position(area, self.scale, Layer::Address);
            }
            return;
        }
        if notice {
            let left = self.rail_width();
            let room = self.w - left;
            let width = self.notice_width(room);
            let area = bx(left + (room - width) / 2, self.h - 56, width, 42);
            if let Some(pop) = self.popup.as_mut() {
                pop.name_entry(None, self.prefs.oled, self.prefs.large_text, self.colors);
                pop.position(area, self.scale, Layer::Notice);
            }
            return;
        }
        if self.peek_rail {
            // Cover the page with the expanded rail, never resize the page.
            let area = bx(
                0,
                self.header(),
                self.expanded_rail_width(),
                self.h - self.header(),
            );
            if let Some(pop) = self.popup.as_mut() {
                pop.name_entry(None, self.prefs.oled, self.prefs.large_text, self.colors);
                pop.position(area, self.scale, Layer::Rail);
                unsafe {
                    let mut cursor = POINT::default();
                    if GetCursorPos(&mut cursor).is_ok() && WindowFromPoint(cursor) == pop.hwnd {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: pop.hwnd,
                            ..Default::default()
                        };
                        let _ = TrackMouseEvent(&mut track);
                    }
                }
            }
            return;
        }
        if self.panel == Panel::Profiles {
            let area = self.profile_rect();
            if let Some(pop) = self.popup.as_mut() {
                pop.name_entry(None, self.prefs.oled, self.prefs.large_text, self.colors);
                pop.position(area, self.scale, Layer::Panel);
            }
            return;
        }
        let top = if self.panel == Panel::GameUsage {
            self.usage_top()
        } else if self.panel.engine_menu()
            || self.panel.organizer()
            || matches!(self.panel, Panel::Split | Panel::FindTabs)
        {
            state::HEADER + 5
        } else {
            self.header() + 7
        };
        let (w, h) = match self.panel {
            _ if self.panel.organizer() => (436, self.organizer_height()),
            Panel::FindTabs => (554, self.finder_height()),
            Panel::GameUsage => (460, self.usage_height()),
            Panel::Split => (422, self.split_menu_height()),
            Panel::Engines => (390, 345),
            Panel::SiteRules | Panel::EngineDefaults => (390, 303),
            Panel::ConfirmTab(..) => (410, 245),
            Panel::ConfirmSite(..) | Panel::Confirm(_) => (390, 188),
            Panel::Music => (468, 364),
            Panel::Volume => (456, 292),
            Panel::Vault => (414, 678),
            _ if self.panel.tool_menu() => (430, self.menu_height()),
            _ => (628, 336),
        };
        let h = h.min(self.h - top - 11);
        let w = w.min(self.w - 24);
        let right = if self.panel == Panel::FindTabs {
            (w + self.w) / 2
        } else if self.panel.organizer() || self.panel == Panel::Split {
            w + 12
        } else if self.panel.engine_menu() {
            self.hits
                .iter()
                .find_map(|(area, action)| {
                    (*action == Action::Show(Panel::Engines)).then_some(area.x + area.w)
                })
                .unwrap_or(self.w - 12)
        } else {
            self.w - 12
        };
        // Stay beside the subject row. The same popup also serves the
        // temporary expanded rail, whose main-window anchor is the icon.
        let anchor = if self.panel.tab_menu() {
            self.organizing_tab.and_then(|id| {
                self.hits
                    .iter()
                    .find_map(|(r, a)| (*a == Action::Select(id)).then_some(*r))
            })
        } else {
            None
        };
        let left = anchor.map_or(right - w, |r| r.x + r.w + 8);
        let y = anchor.map_or(top, |r| {
            (r.cy() - 30).clamp(top, (self.h - h - 11).max(top))
        });
        let area = bx(left.clamp(12, (self.w - w - 12).max(12)), y, w, h);
        let field = self.name_field(w);
        if let Some(pop) = self.popup.as_mut() {
            pop.position(area, self.scale, Layer::Panel);
            pop.name_entry(field, self.prefs.oled, self.prefs.large_text, self.colors);
        }
        if let Some(v) = &self.extensions.vault {
            v.position(bx(3, 46, w - 6, (h - 49).max(1)).pixels(self.scale), true);
        }
    }
}
