//! Controls for Play mode, profiles and the resting screen.
use super::*;

impl App {
    pub(super) fn usage_button(&mut self, p: &mut Canvas, r: Area) {
        let open = self.panel == Panel::GameUsage;
        let action = Action::Show(Panel::GameUsage);
        if r.w < 86 {
            self.icon_button(p, r, "usage", action, open);
            return;
        }
        let hot = self.target(r, action);
        if hot || open {
            p.rounded(
                r,
                8,
                if hot {
                    self.colors.hover
                } else {
                    self.colors.selected
                },
            );
        }
        p.icon("usage", r.x + 19, r.cy(), self.colors.accent);
        p.text(
            bx(r.x + 35, r.y, r.w - 38, r.h),
            if r.w >= 126 { "CPU / RAM" } else { "Usage" },
            13,
            false,
            self.fg(),
            false,
        );
    }
    pub(super) fn play_header(&mut self, p: &mut Canvas) {
        let w = self.w;
        let fg = self.fg();
        let resting = self.resting();
        let mode = self.player.as_ref().unwrap().mode;
        p.fill(bx(0, 0, w + 2, 60), self.colors.surface_or(0x090e13));
        p.fill(
            bx(0, 59, w + 2, 1),
            self.colors.or(0x2c3443, self.colors.hover),
        );
        if self.isolated && self.sel != 0 {
            self.btn(
                p,
                bx(12, 11, 119, 38),
                "Close link",
                Action::CloseCurrent,
                2,
            );
        } else if self.isolated {
            p.icon("game", 22, 30, self.colors.secondary_or(0xcbbdff));
            p.text(bx(40, 10, 99, 40), "Isolated Play", 15, true, fg, false);
        } else {
            let back = bx(12, 11, 119, 38);
            let hot = self.target(back, Action::Play);
            p.glass(back, 12, if hot { self.colors.hover } else { self.field() });
            p.icon("back", back.x + 21, 30, self.colors.accent);
            p.text(bx(back.x + 39, 11, 77, 38), "Browser", 15, true, fg, false);
        }
        if !self.panel.shows_page() {
            self.icon_button(p, bx(w - 55, 10, 40, 40), "close", Action::ExitPanel, false);
            return;
        }
        if !resting {
            self.icon_button(p, bx(141, 10, 38, 40), "back", Action::Back, false);
            self.icon_button(p, bx(181, 10, 38, 40), "reload", Action::Reload, false);
            let a = self.play_address();
            let hot = self.target(a, Action::PlaceEdit(true));
            p.field(
                a,
                14,
                self.field(),
                hot || ((!self.home() || self.top_edit) && unsafe { GetFocus() } == self.edit),
            );
            p.icon("globe", a.x + 20, 30, self.colors.muted);
            if self.home() && !self.top_edit {
                p.text(
                    bx(a.x + 38, a.y, a.w - 48, a.h),
                    "New game",
                    14,
                    false,
                    self.colors.muted,
                    false,
                );
            }
            self.icon_button(p, bx(w - 48, 10, 38, 40), "full", Action::Full, false);
            let start = self.play_address().x + self.play_address().w + 4;
            self.icon_button(
                p,
                bx(start, 10, 38, 40),
                "sound",
                Action::Show(Panel::Volume),
                self.panel == Panel::Volume,
            );
            self.icon_button(
                p,
                bx(start + 40, 10, 38, 40),
                "key",
                Action::Bitwarden,
                self.panel.bitwarden(),
            );
        } else {
            p.text(
                bx(158, 10, w - 348 - self.play_usage_width(), 40),
                &host(&self.current().url),
                14,
                false,
                self.colors.muted,
                false,
            );
            self.icon_button(p, bx(w - 48, 10, 38, 40), "house", Action::Home, false);
        }
        let usage_width = self.play_usage_width();
        self.usage_button(p, bx(w - 167 - usage_width, 11, usage_width, 38));
        let choice = bx(w - 159, 11, 103, 38);
        let hover = self.target(choice, Action::Show(Panel::Profiles));
        p.rounded(
            choice,
            8,
            if hover {
                self.colors.hover
            } else if self.panel == Panel::Profiles {
                self.colors.selected
            } else if resting {
                self.colors.or(
                    0x362a38,
                    crate::paint::mix(self.colors.surface, self.colors.secondary, 35),
                )
            } else {
                self.colors.selected
            },
        );
        p.text(
            bx(choice.x + 16, 11, 65, 38),
            mode.name(),
            14,
            true,
            if resting { PEACH } else { self.colors.accent },
            false,
        );
        p.icon("down", choice.x + 82, 30, fg);
    }
    pub(super) fn rest_ui(&mut self, p: &mut Canvas) {
        let Some(play) = self.player.as_ref() else {
            return;
        };
        let paused = play.mode == Profile::Pause;
        let sent = self.current().page.as_ref().is_some_and(|p| p.suspended);
        let w = (self.w - 80).min(610);
        let x = (self.w - w) / 2;
        let y = (self.h / 2 - 119).max(78);
        let status = if paused {
            if sent {
                "Game paused"
            } else {
                "Pausing game…"
            }
        } else {
            "AFK mode"
        };
        let message = if paused {
            "Resuming may require reconnecting to the game."
        } else if play.muted() {
            "The view is hidden and muted. The site controls game progress."
        } else {
            "The view is hidden. The site controls game progress."
        };
        p.glass(bx(x, y, w, 283), 24, self.colors.surface_or(0x111a23));
        p.icon(
            "game",
            self.w / 2,
            y + 42,
            self.colors.secondary_or(0xcbbdff),
        );
        p.text(
            bx(x + 24, y + 65, w - 48, 50),
            status,
            31,
            true,
            self.fg(),
            true,
        );
        p.text(
            bx(x + 24, y + 122, w - 48, 28),
            &self.current().title,
            15,
            true,
            self.colors.accent,
            true,
        );
        p.text(
            bx(x + 15, y + 150, w - 30, 30),
            message,
            14,
            false,
            self.colors.muted_or(0xc5cfcd),
            true,
        );
        self.btn(
            p,
            bx(
                self.w / 2 - if self.afk_available() { 239 } else { 165 },
                y + 206,
                158,
                45,
            ),
            if self.isolated {
                "Profiles"
            } else {
                "Browse other tabs"
            },
            if self.isolated {
                Action::Show(Panel::Profiles)
            } else {
                Action::Play
            },
            0,
        );
        if self.afk_available() {
            self.timer_button(p, bx(self.w / 2 - 70, y + 206, 140, 45));
        }
        self.btn(
            p,
            bx(
                self.w / 2 + if self.afk_available() { 81 } else { 7 },
                y + 206,
                158,
                45,
            ),
            "Resume game",
            Action::SetProfile(Profile::Focus),
            1,
        );
    }
}
