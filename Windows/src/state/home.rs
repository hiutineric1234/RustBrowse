use super::*;

impl Panel {
    pub fn site_form(&self) -> bool {
        matches!(self, Self::SiteAddress(_) | Self::SiteName(..))
    }
    pub fn uses_edit(&self) -> bool {
        self.site_form() || matches!(self, Self::Archive)
    }
}
impl App {
    /// The first blank tab keeps the native start page and search field.
    /// No browser engine is started until a real address is submitted.
    pub(crate) fn canvas_start(&self) -> bool {
        self.on_canvas()
            && self.canvas.ids.len() == 1
            && self.stacks.count(self.current().id) == 1
            && self.home()
            && !self.current().live()
    }
    pub(crate) fn home_bottom(&self) -> i32 {
        self.h - if self.canvas_start() { canvas::DOCK } else { 0 }
    }
    pub fn rail_width(&self) -> i32 {
        if self.fullscreen.is_some()
            || self.player.is_some()
            || !self.panel.shows_page()
            || self.on_canvas()
        {
            0
        } else if self.prefs.compact_tabs || self.w < 820 {
            56
        } else {
            self.expanded_rail_width()
        }
    }
    pub(crate) fn expanded_rail_width(&self) -> i32 {
        (self.w * 21 / 100).clamp(226, MAX_RAIL_WIDTH)
    }
    pub(crate) fn rail_footer(&self) -> i32 {
        if self.private {
            64
        } else {
            drag::FOOTER
        }
    }
    pub fn rail_slots(&self) -> usize {
        ((self.h - self.header() - drag::FIRST - self.rail_footer()) / drag::STEP).max(1) as usize
    }
    pub fn site_field(&self) -> Area {
        let w = (self.w - 120).min(566);
        bx((self.w - w) / 2, HEADER + 151, w, 46)
    }
    pub fn home_capacity(&self) -> (usize, usize) {
        let cols = if self.search_rect().w >= 590 { 5 } else { 4 };
        let rows = if self.home_bottom() - self.home_y() >= 331 {
            2
        } else {
            1
        };
        (cols, cols * rows - 1)
    }
    pub(super) fn move_site(&mut self, index: usize, by: i32) {
        let other = index.saturating_add_signed(by as isize);
        if self.panel != Panel::Sites
            || index >= self.prefs.sites.len()
            || other >= self.prefs.sites.len()
        {
            return;
        }
        self.prefs.sites.swap(index, other);
        let first = (other + 1).saturating_sub(self.rows());
        self.scroll = self.scroll.min(other).max(first);
        self.save_prefs();
    }
    pub(super) fn save_site_form(&mut self) {
        let Some(input) = edit::submitted_text(self.edit) else {
            return;
        };
        match self.panel.clone() {
            Panel::SiteAddress(index) => match HomeSite::from_address(&input) {
                Ok(mut site) => {
                    if let Some(existing) = self.prefs.sites.iter().position(|s| s.url == site.url)
                    {
                        if Some(existing) != index {
                            self.notice("This address is already on your home page.");
                            return;
                        }
                    }
                    if let Some(old) = index.and_then(|i| self.prefs.sites.get(i)) {
                        site.title = old.title.clone();
                    }
                    self.set_panel(Panel::SiteName(index, site));
                }
                Err(e) => self.notice(e),
            },
            Panel::SiteName(index, site) => {
                let site = site.named(&input);
                let i = index.unwrap_or(self.prefs.sites.len());
                if index.is_none() {
                    self.prefs.sites.push(site);
                } else if let Some(old) = self.prefs.sites.get_mut(i) {
                    *old = site;
                } else {
                    return;
                }
                self.set_panel(Panel::Page);
                self.save_prefs();
                self.site_page = i / self.home_capacity().1;
                self.notice("Home shortcut saved.");
            }
            _ => {}
        }
    }
}
