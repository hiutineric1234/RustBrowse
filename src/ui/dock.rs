use super::*;

impl App {
    /// Compact controls run in the game process itself. The browser only
    /// allocates the outer rectangle and cannot trigger game navigation.
    pub(super) fn dock_header(&mut self, p: &mut Canvas) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        let mode = player.mode;
        let w = self.w;
        p.band(bx(0, 0, w + 1, self.header()), 0x211e32, 0x0b131a);
        let done = self.timer_badge_until.is_some();
        if w >= 375 {
            if done {
                p.icon("timer", 20, 21, MINT);
                p.text(bx(35, 3, 48, 35), "Done", 14, true, MINT, false);
            } else {
                p.icon("game", 23, 21, 0xcbbdff);
                p.text(bx(40, 3, 43, 35), "Play", 14, true, 0xe4deff, false);
            }
        }
        let start = if w >= 375 { 84 } else { 4 };
        let usage_width = if self.prefs.tool_names && w >= 512 {
            94
        } else {
            31
        };
        let step = ((w - start - 111 - usage_width) / 3).clamp(36, 87);
        for (i, profile) in [Profile::Focus, Profile::Afk, Profile::Pause]
            .into_iter()
            .enumerate()
        {
            let rect = bx(start + i as i32 * step, 5, step - 3, 32);
            self.btn(
                p,
                rect,
                profile.name(),
                Action::SetProfile(profile),
                if mode == profile { 2 } else { 0 },
            );
        }
        self.usage_button(p, bx(w - 107 - usage_width, 4, usage_width, 33));
        let timer = matches!(self.panel, Panel::AfkTimer(_));
        self.icon_button(
            p,
            bx(w - 104, 4, 31, 33),
            if timer { "close" } else { "timer" },
            if timer {
                Action::ExitPanel
            } else {
                Action::Timer(crate::player::TimerCommand::Open)
            },
            timer,
        );
        if done {
            p.circle((w - 78) as f32, 10., 3., MINT);
        }
        let settings = self.panel == Panel::Profiles;
        self.icon_button(
            p,
            bx(w - 70, 4, 31, 33),
            if settings { "close" } else { "settings" },
            Action::Show(Panel::Profiles),
            settings,
        );
        self.icon_button(p, bx(w - 36, 4, 32, 33), "popout", Action::PopOut, false);
        if self.panel.shows_page() && !self.resting() {
            self.icon_button(p, bx(4, 44, 33, 31), "back", Action::Back, false);
            let r = self.address_rect();
            let hot = self.target(r, Action::PlaceEdit(true));
            p.field(
                r,
                9,
                self.field(),
                hot || unsafe { GetFocus() == self.edit },
            );
            p.icon("globe", r.x + 18, r.cy(), SOFT);
            if self.sel > 0 {
                self.icon_button(
                    p,
                    bx(w - 39, 44, 34, 31),
                    "close",
                    Action::CloseCurrent,
                    false,
                );
            } else {
                self.icon_button(p, bx(w - 39, 44, 34, 31), "reload", Action::Reload, false);
            }
        }
    }
    pub(super) fn dock_body(&mut self, p: &mut Canvas) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        let y = self.header();
        let (w, h) = (self.w, self.h - y);
        let col = (w - 24) / 2;
        let mid = y + h / 2;
        if self.panel == Panel::Profiles {
            let cpu = if self.game_job.is_some() {
                player.options.cpu.label()
            } else {
                "Unavailable"
            };
            let on = |value| if value { "On" } else { "Off" };
            let controls = [
                ("CPU limit", cpu, Action::GameCpu),
                (
                    "Auto AFK",
                    player.options.trigger.name(),
                    Action::AfkTrigger,
                ),
                ("Mute in AFK", on(player.options.mute), Action::AfkSound),
                (
                    "Start full screen",
                    on(player.options.fullscreen_on_start),
                    Action::AutoFull,
                ),
                (
                    "Keep screen on",
                    on(player.options.keep_screen_on),
                    Action::KeepScreenOn,
                ),
            ];
            let rh = ((h - 26) / 3).clamp(30, 67);
            let start = if h > 276 {
                mid - (3 * rh + 14) / 2 + 8
            } else {
                y + 6
            };
            if h > 276 {
                p.text(
                    bx(12, start - 45, w - 24, 42),
                    "Play settings",
                    21,
                    true,
                    self.fg(),
                    true,
                );
            }
            for (i, (title, label, action)) in controls.into_iter().enumerate() {
                let r = bx(
                    8 + (i % 2) as i32 * (col + 8),
                    start + (i / 2) as i32 * (rh + 7),
                    col,
                    rh,
                );
                let hot = self.target(r, action);
                p.glass(r, 10, if hot { HOT } else { CARD });
                p.text(
                    bx(r.x + 3, r.cy() - 18, r.w - 6, 17),
                    title,
                    12,
                    false,
                    SOFT,
                    true,
                );
                p.text(
                    bx(r.x + 3, r.cy() - 1, r.w - 6, 20),
                    label,
                    14,
                    true,
                    MINT,
                    true,
                );
            }
            let timer = bx(16 + col, start + 2 * (rh + 7), col, rh);
            if col >= 131 {
                self.timer_button(p, timer);
            } else {
                self.btn(
                    p,
                    timer,
                    "AFK timer",
                    Action::Timer(crate::player::TimerCommand::Open),
                    0,
                );
            }
            if h > 316 {
                p.text(
                    bx(6, start + 3 * rh + 20, w - 12, 25),
                    "CPU limits apply only to Play.",
                    12,
                    false,
                    SOFT,
                    true,
                );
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
            let label = if player.mode == Profile::Pause {
                if self.current().page.as_ref().is_some_and(|p| p.suspended) {
                    "Game paused"
                } else {
                    "Pausing game…"
                }
            } else {
                "AFK mode"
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
                SOFT,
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
            p.icon("game", w / 2, mid - 14, 0xcbbdff);
            p.text(bx(7, mid + 3, w - 14, 28), title, 14, true, SOFT, true);
        }
    }
}
