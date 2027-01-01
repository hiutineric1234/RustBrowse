//! Native address bar and form editor. Repositioning this existing control
//! must never replace pending input, its TSF composition or caret selection.
use super::*;

impl App {
    pub fn update_address(&self) {
        edit::set(
            self.edit,
            &self.current().url,
            if self.home() {
                "Search the web or type an address"
            } else {
                "Search or type an address"
            },
        );
    }
    pub(in crate::state) fn focus_edit(&self) {
        unsafe {
            let _ = SetFocus(Some(self.edit));
            edit::select_all(self.edit);
        }
    }
    pub(in crate::state) fn focus_web(&self) {
        if self.wait_for_canvas_focus() {
            return;
        }
        if let Some(page) = self
            .current()
            .page
            .as_ref()
            .filter(|_| !self.resting() && (self.panel == Panel::Page || self.profiles_pinned))
        {
            page.focus();
        } else {
            unsafe {
                let _ = SetFocus(Some(self.hwnd));
            }
        }
    }

    pub(in crate::state) fn place_edit(&mut self, a: Action) {
        if self.in_servo() && !self.splitting() {
            self.new_tab();
        }
        let select_all = a == Action::Focus;
        self.top_edit = self.home() && (select_all || a == Action::PlaceEdit(true));
        self.set_full(false);
        if self.panel != Panel::Page {
            self.set_panel(Panel::Page);
        } else {
            self.layout();
        }
        if select_all {
            self.focus_edit();
        } else {
            unsafe {
                let _ = SetFocus(Some(self.edit));
            }
        }
    }

    pub(super) fn position_editor(&mut self, show: bool) {
        unsafe {
            let groups = self.panel.uses_edit();
            let cover_home =
                self.panel.floating() && self.home() && !self.top_edit && !self.splitting();
            let need_edit = (show
                && !cover_home
                && !self.compact_dock()
                && self.fullscreen.is_none()
                && (!self.in_servo() || self.splitting()))
                || (groups && !self.minimized);
            if need_edit {
                let center = self.home()
                    && !groups
                    && !self.top_edit
                    && !self.splitting()
                    && !self.game.docked();
                let base = if center { 18. } else { 16. };
                let size = ((base + if self.prefs.large_text { 1. } else { 0. }) * self.scale)
                    .round() as i32;
                if size != self.font_size {
                    let f = paint::font(size, false);
                    SendMessageW(
                        self.edit,
                        WM_SETFONT,
                        Some(WPARAM(f.0 as usize)),
                        Some(LPARAM(1)),
                    );
                    if !self.edit_font.is_invalid() {
                        let _ = DeleteObject(self.edit_font.into());
                    }
                    self.edit_font = f;
                    self.font_size = size;
                    edit::colors(self.edit, self.prefs.oled, self.colors);
                }
                let a = if self.panel == Panel::Archive {
                    self.archive_field()
                } else if self.panel.site_form() {
                    self.site_field()
                } else {
                    self.address_rect()
                };
                let pad = if self.game.docked() && a.w < 158 {
                    10
                } else if groups {
                    14
                } else if center {
                    51
                } else {
                    39
                };
                let pos = bx(
                    a.x + pad,
                    a.cy() - 11,
                    a.w - pad - if center { 55 } else { 15 },
                    23,
                )
                .pixels(self.scale);
                if self.edit_pos != pos || !IsWindowVisible(self.edit).as_bool() {
                    let _ = SetWindowPos(
                        self.edit,
                        None,
                        pos.left,
                        pos.top,
                        (pos.right - pos.left).max(20),
                        pos.bottom - pos.top,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    self.edit_pos = pos;
                }
                let _ = InvalidateRect(Some(self.edit), None, false);
            } else if IsWindowVisible(self.edit).as_bool() {
                let _ = ShowWindow(self.edit, SW_HIDE);
            }
        }
    }
}
