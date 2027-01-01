//! Shared floating surface, dismissal affordance and panel dispatch.
mod sound;
mod vault;
use super::*;
impl App {
    pub(crate) fn notice_width(&self, room: i32) -> i32 {
        let count = self
            .toast
            .as_ref()
            .map_or(0, |(msg, _)| msg.chars().take(90).count() as i32);
        (count * 9 + 61).clamp(234, 668).min((room - 20).max(1))
    }
    pub(crate) fn notice_ui(&mut self, p: &mut Canvas, r: Area) {
        let Some((text, _)) = &self.toast else {
            return;
        };
        let hot = self.hover == Some(Action::Dismiss);
        self.hits.push((r, Action::Dismiss));
        p.rounded(r, 13, self.colors.border);
        p.rounded(
            r.inner(1),
            12,
            if hot {
                self.colors.hover
            } else {
                self.colors.surface
            },
        );
        p.control_label(bx(r.x + 16, r.y, r.w - 49, r.h), text, 13, false, self.fg());
        p.icon("close", r.x + r.w - 18, r.cy(), self.colors.muted);
    }
    pub(crate) fn floating_ui(&mut self, p: &mut Canvas, width: i32, height: i32, dragging: bool) {
        let area = bx(0, 0, width + 1, height + 1);
        p.fill(area, self.bg());
        // A loaded extension covers the body with its own child HWND.
        // Keep only our own header in the optical cache.
        let glass_h = if self.panel == Panel::Vault && self.extensions.vault.is_some() {
            height.min(58)
        } else {
            height
        };
        if !p.artwork(&self.glass, Art::Popup, bx(0, 0, width, glass_h), self.bg()) {
            p.backdrop(area, width / 2, height * 2 / 5);
        }
        p.lens(
            bx(1, 1, width - 2, glass_h - 2),
            14,
            if self.prefs.oled {
                self.colors.surface_or(0x091012)
            } else {
                self.colors.surface_or(0x121e25)
            },
        );
        self.icon_button(
            p,
            bx(width - 41, 6, 33, 33),
            "close",
            Action::ExitPanel,
            false,
        );
        if self.panel == Panel::Profiles {
            self.profile_ui(p, width, height);
        } else if self.panel == Panel::FindTabs {
            self.finder_ui(p, width, height);
        } else if self.panel == Panel::GameUsage {
            self.usage_ui(p, width, height);
        } else if self.panel == Panel::Split {
            self.split_menu(p, width, height);
        } else if self.panel.organizer() {
            self.organizer_ui(p, width, height);
        } else if self.panel.engine_menu() {
            self.engine_menu_ui(p, width, height);
        } else if self.panel.tool_menu() {
            self.tools_menu(p, width, height);
        } else if matches!(self.panel, Panel::Music | Panel::Volume) {
            self.sound_ui(p, width, height, dragging);
        } else {
            self.bitwarden_ui(p, width, height);
        }
        if self.toast.is_some()
            && !self.panel.organizer()
            && self.panel != Panel::Vault
            && height > 100
        {
            self.notice_ui(p, bx(8, height - 48, width - 16, 41));
        }
    }
}
