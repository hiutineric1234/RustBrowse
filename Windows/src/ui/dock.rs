use super::*;

impl App {
    /// The game owns its buttons, WebView and any popups. The host only
    /// positions this child and responds to a validated focus notification.
    pub(super) fn dock_header(&mut self, p: &mut Canvas) {
        let Some(mode) = self.player.as_ref().map(|player| player.mode) else {
            return;
        };
        let w = self.w;
        let h = self.header();
        let base = self.colors.surface_or(0x0b131a);
        p.fill(bx(0, 0, w + 1, h), base);
        p.fill(bx(0, h - 1, w + 1, 1), self.colors.rule(base));
        if self.compact_dock() {
            self.compact_dock_header(p, mode);
            return;
        }
        let bar = crate::state::bar::DockBar::for_app(self);
        self.dock_badge(p, bar.badge);
        for (rect, choice) in bar.modes.into_iter().zip([Profile::Focus, Profile::Pause]) {
            self.mode_button(p, rect, choice, mode);
        }
        self.usage_button(p, bar.usage);
        self.icon_button(p, bar.actions[0], "close", Action::CloseCurrent, false);
        self.icon_button(p, bar.actions[1], "popout", Action::PopOut, false);
        self.icon_button(
            p,
            bar.actions[2],
            "settings",
            Action::Show(Panel::Profiles),
            self.panel == Panel::Profiles,
        );
        if self.panel.shows_page() && !self.resting() {
            self.icon_button(p, bar.back, "back", Action::Back, false);
            let r = bar.address;
            let hot = self.target(r, Action::PlaceEdit(true));
            if hot || unsafe { GetFocus() == self.edit } || self.colors.high() {
                p.field(r, 9, self.field(), unsafe { GetFocus() == self.edit });
            } else {
                p.rounded(r, 9, self.field());
            }
            if r.w >= 158 {
                p.icon("globe", r.x + 18, r.cy(), self.colors.muted);
            }
            self.icon_button(p, bar.web[0], "reload", Action::Reload, false);
            self.icon_button(
                p,
                bar.web[1],
                "sound",
                Action::Show(Panel::Volume),
                self.panel == Panel::Volume,
            );
            self.icon_button(
                p,
                bar.web[2],
                "key",
                Action::Bitwarden,
                self.panel.bitwarden(),
            );
        }
    }

    fn dock_badge(&mut self, p: &mut Canvas, r: Area) {
        let hot = self.target(r, Action::FocusDock);
        if hot {
            p.glass(r, 8, self.colors.hover);
        }
        let ink = self.colors.accent;
        if r.w >= 72 {
            p.icon("game", r.x + 18, r.cy(), ink);
            p.text(
                bx(r.x + 35, r.y, r.w - 36, r.h),
                "Play",
                14,
                true,
                ink,
                false,
            );
        } else if r.w >= 20 && r.h >= 19 {
            p.icon("game", r.mid(), r.cy(), ink);
        }
    }

    fn compact_dock_header(&mut self, p: &mut Canvas, mode: Profile) {
        let w = self.w;
        let h = self.header();
        let row = |x, width| bx(x, 1, width, (h - 2).max(1));
        if self.panel == Panel::LeavePlay {
            if w >= 166 {
                self.btn(p, row(2, w / 2 - 4), "Cancel", Action::ExitPanel, 0);
                self.btn(
                    p,
                    row(w / 2 + 2, w - w / 2 - 4),
                    "Close game",
                    Action::Apply,
                    3,
                );
            } else {
                // Do not put a destructive confirmation under the old X.
                self.icon_button(p, row(0, w / 2), "check", Action::Apply, true);
                self.icon_button(p, row(w / 2, w - w / 2), "close", Action::ExitPanel, false);
            }
            return;
        }
        let mut right = w;
        if w >= 70 {
            right -= 34;
            self.icon_button(p, row(right, 32), "close", Action::CloseCurrent, false);
        }
        if w >= 104 {
            right -= 34;
            self.icon_button(p, row(right, 32), "popout", Action::PopOut, false);
        }
        if self.panel != Panel::Page {
            self.icon_button(p, row(0, right), "back", Action::ExitPanel, true);
            return;
        }
        if right >= 111 {
            right -= 75;
            let next = if mode == Profile::Pause {
                Profile::Focus
            } else {
                Profile::Pause
            };
            self.mode_button(p, row(right, 71), next, mode);
        }
        self.dock_badge(p, row(0, right));
    }

    pub(super) fn dock_body(&mut self, p: &mut Canvas) {
        let y = self.header();
        let (w, h) = (self.w, self.h - y);
        let col = (w - 24) / 2;
        let mid = y + h / 2;
        if self.compact_dock() {
            if w >= 135 && h >= 32 && self.panel != Panel::LeavePlay {
                let text = if self.resting() {
                    "Paused"
                } else {
                    "Enlarge to see controls"
                };
                p.text(bx(4, y, w - 8, h), text, 13, true, self.colors.muted, true);
            }
            return;
        }
        if self.panel == Panel::LeavePlay {
            p.text(
                bx(8, mid - 56, w - 16, 39),
                "Close this game?",
                17,
                true,
                self.fg(),
                true,
            );
            self.btn(p, bx(8, mid, col, 36), "Cancel", Action::ExitPanel, 0);
            self.btn(
                p,
                bx(16 + col, mid, col, 36),
                "Close game",
                Action::Apply,
                3,
            );
            return;
        }
        if self.resting() {
            let label = if self.current().page.as_ref().is_some_and(|p| p.suspended) {
                "Game paused"
            } else {
                "Pausing game…"
            };
            p.text(
                bx(7, mid - 59, w - 14, 37),
                label,
                19,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(9, mid - 25, w - 18, 23),
                &self.current().title,
                13,
                false,
                self.colors.muted,
                true,
            );
            self.btn(
                p,
                bx((w - 144) / 2, mid + 9, 144, 37),
                "Resume game",
                Action::SetProfile(Profile::Focus),
                1,
            );
        } else {
            let title = if self.home() {
                "Enter a game address above"
            } else if self.current().error.is_some() {
                "Could not load this game"
            } else {
                "Loading game…"
            };
            p.icon("game", w / 2, mid - 14, self.colors.secondary_or(0xcbbdff));
            p.text(
                bx(7, mid + 3, w - 14, 28),
                title,
                14,
                true,
                self.colors.muted,
                true,
            );
        }
    }
}
