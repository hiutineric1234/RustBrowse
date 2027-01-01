//! Live Play controls, drawn in the existing native popup above the game.
//! A pin lasts for this popup only. A game never starts with a settings column.
use super::*;
use crate::player::TimerCommand;

const TITLE: i32 = 44;
const MODES: i32 = 46;
const ROW: i32 = 40;
const FOOT: i32 = 39;

fn frame(w: i32, h: i32, header: i32, modes: bool, rows: usize) -> Area {
    let width = (w - 20).clamp(1, 354);
    let heading = TITLE + if modes { MODES } else { 0 };
    let ideal = heading + ROW * rows as i32 + FOOT;
    let min = heading + 29 * rows as i32 + 5;
    let top = (header + 6).min(h - min - 6).max(5);
    let height = (h - top - 6).clamp(1, ideal);
    bx((w - width - 10).max(0), top, width, height)
}
struct OptionRow(&'static str, &'static str, Action);
impl App {
    fn profile_options(&self) -> Vec<OptionRow> {
        let mut list = Vec::with_capacity(7);
        let Some(play) = &self.player else {
            return list;
        };
        let options = play.options;
        let on = |ok| if ok { "On" } else { "Off" };
        if self.isolated {
            let value = if self.game_job.is_some() {
                options.cpu.label()
            } else {
                "Unavailable"
            };
            list.push(OptionRow("CPU limit", value, Action::GameCpu));
        }
        list.push(OptionRow(
            "Keep screen on",
            on(options.keep_screen_on),
            Action::KeepScreenOn,
        ));
        list.push(OptionRow(
            "Start full screen",
            on(options.fullscreen_on_start),
            Action::AutoFull,
        ));
        if self.afk_available() {
            list.push(OptionRow(
                "AFK timer",
                if play.countdown.is_some() {
                    "Edit"
                } else {
                    "Set timer"
                },
                Action::Timer(TimerCommand::Open),
            ));
            list.push(OptionRow(
                "Auto AFK",
                options.trigger.name(),
                Action::AfkTrigger,
            ));
            list.push(OptionRow("Mute in AFK", on(options.mute), Action::AfkSound));
        }
        if !self.game.docked() {
            if self.fullscreen.is_some() {
                list.push(OptionRow("Back to game", "", Action::ExitPanel));
            } else if self.current().live() && !self.resting() {
                list.push(OptionRow("Full screen", "", Action::Full));
            }
        }
        list
    }

    pub(crate) fn profile_rect(&self) -> Area {
        frame(
            self.w,
            self.h,
            self.header(),
            !self.game.docked(),
            self.profile_options().len(),
        )
    }

    pub(super) fn mode_button(
        &mut self,
        p: &mut Canvas,
        area: Area,
        choice: Profile,
        mode: Profile,
    ) {
        let selected = mode == choice;
        let hot = self.target(area, Action::SetProfile(choice));
        if selected || hot {
            p.rounded(
                area,
                8,
                if selected {
                    self.colors.selected
                } else {
                    self.colors.hover
                },
            );
        }
        p.text(
            area,
            choice.name(),
            13,
            selected,
            if selected {
                self.colors.on_selection
            } else if hot {
                self.fg()
            } else {
                self.colors.muted
            },
            true,
        );
    }

    pub(super) fn profile_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let Some(mode) = self.player.as_ref().map(|p| p.mode) else {
            return;
        };
        let pinned = self.profiles_pinned;
        let wide = w >= 310;
        let pin = bx(
            w - if wide { 131 } else { 79 },
            6,
            if wide { 86 } else { 33 },
            33,
        );
        p.control_label(
            bx(17, 3, pin.x - 20, 38),
            "Play settings",
            15,
            true,
            self.fg(),
        );
        let over = self.target(pin, Action::PinProfiles);
        if pinned || over {
            p.rounded(
                pin,
                8,
                if pinned {
                    self.colors.selected
                } else {
                    self.colors.hover
                },
            );
        }
        let ink = if pinned {
            self.colors.on_selection
        } else {
            self.colors.muted
        };
        p.icon("pin", pin.x + 16, pin.cy(), ink);
        if wide {
            p.control_label(
                bx(pin.x + 32, pin.y, 50, pin.h),
                if pinned { "Unpin" } else { "Pin" },
                12,
                pinned,
                ink,
            );
        }
        let mut top = TITLE;
        // In a split these commands already have permanent hit areas on the
        // Play toolbar. Only standalone Play can ever expose AFK or a timer.
        if !self.game.docked() {
            let afk = self.afk_available();
            let n = if afk { 3 } else { 2 };
            let step = (w - 20) / n;
            p.rounded(bx(9, top, w - 18, 38), 10, self.field());
            for (i, choice) in [Profile::Focus, Profile::Afk, Profile::Pause]
                .into_iter()
                .filter(|c| afk || *c != Profile::Afk)
                .enumerate()
            {
                self.mode_button(
                    p,
                    bx(12 + i as i32 * step, top + 3, step - 4, 32),
                    choice,
                    mode,
                );
            }
            top += MODES;
        }
        let options = self.profile_options();
        let step = ((h - top - 5) / options.len().max(1) as i32).min(ROW);
        for OptionRow(name, value, action) in options {
            let r = bx(9, top, w - 18, step - 1);
            let active = self.target(r, action);
            if active {
                p.rounded(r, 7, self.colors.hover);
            }
            let end = r.x + r.w;
            let width = p.measure(value, 13, true) + 6;
            let left = end - 26 - width;
            p.control_label(
                bx(r.x + 10, r.y, left - r.x - 13, r.h),
                name,
                13,
                false,
                self.fg(),
            );
            if !value.is_empty() {
                p.control_label(
                    bx(left, r.y, width, r.h),
                    value,
                    13,
                    false,
                    self.colors.accent,
                );
            }
            p.icon("next", end - 13, r.cy(), self.colors.muted);
            top += step;
        }
        if h - top >= 34 {
            p.fill(
                bx(17, top, w - 34, 1),
                self.colors.rule(self.colors.surface),
            );
            let hint = if pinned {
                "Settings stay open while playing."
            } else if self.game.docked() {
                "CPU limits apply only to Play."
            } else {
                "Pausing can disconnect online games."
            };
            p.control_label(
                bx(18, top + 1, w - 36, h - top - 4),
                hint,
                12,
                false,
                self.colors.muted,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn play_panel_keeps_every_option_visible_on_a_small_dock() {
        for (w, h, head) in [
            (280, 148, 82),
            (320, 197, 82),
            (520, 412, 44),
            (690, 520, 44),
        ] {
            let r = frame(w, h, head, false, 3);
            assert!(r.x >= 0 && r.x + r.w <= w && r.y >= 0 && r.y + r.h <= h);
            assert!((r.h - TITLE - 5) / 3 >= 29);
        }
        let r = frame(700, 516, 60, true, 7);
        assert!(r.y >= 60 && r.y + r.h <= 516 && (r.h - TITLE - MODES - 5) / 7 >= 36);
    }
}
