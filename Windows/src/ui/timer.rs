//! AFK timer editor for standalone Play and its stored defaults.
use super::*;
use crate::paint::ToPixels;
use crate::player::{Countdown, Part, Timer, TimerCommand as C, Tone};
use std::time::Instant;
use windows::Win32::Graphics::Gdi::InvalidateRect;

struct CountdownLayout {
    card: Area,
    clock: Area,
    large: bool,
}

impl App {
    pub(super) fn timer_button(&mut self, p: &mut Canvas, r: Area) {
        let hot = self.target(r, Action::Timer(C::Open));
        p.glass(
            r,
            10,
            if hot {
                self.colors.or(0x37425b, self.colors.hover)
            } else {
                self.colors.or(
                    0x25273e,
                    crate::paint::mix(self.colors.surface, self.colors.secondary, 35),
                )
            },
        );
        p.icon(
            "timer",
            r.x + 22,
            r.cy(),
            self.colors.secondary_or(0xd3c8ff),
        );
        p.text(
            bx(r.x + 40, r.y, r.w - 45, r.h),
            "AFK timer",
            14,
            true,
            self.colors.secondary_or(0xe4deff),
            false,
        );
    }

    pub(super) fn timer_ui(&mut self, p: &mut Canvas, area: Area, timer: Timer, settings: bool) {
        let running = !settings && self.player.as_ref().is_some_and(|p| p.countdown.is_some());
        let w = if settings {
            area.w
        } else {
            (area.w - 24).min(536)
        };
        let x = area.x + (area.w - w) / 2;
        let compact = w < 380 || area.h < 367;
        let tall = area.h >= 428 && !compact;
        let title = !settings && area.h >= 310;
        let duration_h = if compact {
            57
        } else if tall {
            86
        } else {
            70
        };
        let sound = area.h >= 274 && w >= 240;
        let hint = !compact;
        let header_h = i32::from(title) * 42 + i32::from(hint) * 35;
        let sound_h = if !sound {
            0
        } else if tall {
            153
        } else {
            117
        };
        let presets = area.h >= 167;
        let preset_h = if presets {
            if tall {
                60
            } else {
                45
            }
        } else {
            0
        };
        let total = header_h + duration_h + preset_h + sound_h + 50;
        let mut y = area.y + ((area.h - total) / 2).max(0);
        if title {
            p.icon("timer", x + 12, y + 20, self.colors.secondary_or(0xd0c6ff));
            p.text(
                bx(x + 33, y, w - 33, 40),
                "AFK timer",
                24,
                true,
                self.fg(),
                false,
            );
            y += 42;
        }
        if hint {
            let help = if settings {
                "Defaults apply only to standalone Play."
            } else if running {
                "Your current timer runs until you restart it."
            } else {
                "Start AFK now and return to Focus when time runs out."
            };
            p.text(
                bx(x, y, w, 25),
                help,
                14,
                false,
                self.colors.muted_or(0xb5c4c7),
                false,
            );
            y += 35;
        }
        let gap = if compact { 4 } else { 10 };
        let col = (w - 2 * gap) / 3;
        for (i, part) in Part::ALL.into_iter().enumerate() {
            let a = bx(x + i as i32 * (col + gap), y, col, duration_h - 7);
            p.glass(a, 12, self.colors.card);
            let small = col < 123;
            let btn = if small {
                ((col - 31) / 2).clamp(16, 28)
            } else {
                36
            };
            for delta in [-1, 1] {
                let b = bx(
                    if delta < 0 {
                        a.x + 1
                    } else {
                        a.x + a.w - btn - 1
                    },
                    a.y + 2,
                    btn,
                    a.h - 4,
                );
                let hot = self.target(b, Action::Timer(C::Step(part, delta)));
                if hot {
                    p.glass(b, 9, self.colors.hover);
                }
                p.text(
                    b,
                    if delta < 0 { "−" } else { "+" },
                    19,
                    false,
                    if hot {
                        self.colors.accent
                    } else {
                        self.colors.muted
                    },
                    true,
                );
            }
            let label = if small {
                ["HR", "MIN", "SEC"]
            } else {
                ["Hours", "Minutes", "Seconds"]
            };
            let font = if compact { 18 } else { 25 };
            p.text(
                bx(a.x + btn, a.cy() - font / 2 - 12, col - 2 * btn, font + 6),
                &format!("{:02}", part.value(timer.seconds)),
                font,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(a.x + btn, a.cy() + 4, col - 2 * btn, 19),
                label[i],
                if small { 10 } else { 12 },
                false,
                self.colors.muted,
                true,
            );
        }
        y += duration_h;
        if presets {
            let col = (w - 4 * gap) / 5;
            for (i, (minutes, name)) in [
                (5, "5m"),
                (15, "15m"),
                (30, "30m"),
                (60, "1h"),
                (0, "Clear"),
            ]
            .into_iter()
            .enumerate()
            {
                self.btn(
                    p,
                    bx(
                        x + i as i32 * (col + gap),
                        y,
                        col,
                        if compact { 30 } else { 35 },
                    ),
                    name,
                    Action::Timer(C::Preset(minutes * 60)),
                    if minutes * 60 == timer.seconds && minutes != 0 {
                        2
                    } else {
                        0
                    },
                );
            }
            y += preset_h;
        }
        if sound {
            let alarm = timer.alarm;
            let start = y;
            if tall {
                p.text(bx(x, y, w, 28), "Timer sound", 15, true, self.fg(), false);
                y += 34;
            }
            let preview = if compact { 62 } else { 94 };
            let col = (w - 3 * gap - preview) / 3;
            for (i, (tone, name)) in [
                (Tone::Wood, "Wood"),
                (Tone::Glass, "Glass"),
                (Tone::Off, "Off"),
            ]
            .into_iter()
            .enumerate()
            {
                self.btn(
                    p,
                    bx(x + i as i32 * (col + gap), y, col, 35),
                    name,
                    Action::Timer(C::Tone(tone)),
                    if tone == alarm.tone { 2 } else { 0 },
                );
            }
            let r = bx(x + w - preview, y, preview, 35);
            if alarm.enabled() {
                self.btn(
                    p,
                    r,
                    if self.timer_voice.previewing() {
                        "Stop"
                    } else if compact {
                        "Test"
                    } else {
                        "Preview"
                    },
                    Action::Timer(C::Preview),
                    0,
                );
            } else {
                p.text(r, "Silent", 13, false, self.colors.muted, true);
            }
            y += 44;
            let repeats = if compact { 68 } else { 142 };
            let volume = bx(x, y, w - repeats - gap, 38);
            p.glass(volume, 10, self.colors.card);
            let level = if compact {
                format!("{}%", alarm.level)
            } else {
                format!("Volume    {}%", alarm.level)
            };
            p.text(
                bx(x + 37, y, volume.w - 74, 38),
                &level,
                14,
                true,
                self.fg(),
                true,
            );
            for delta in [-5, 5] {
                let r = bx(if delta < 0 { x } else { x + volume.w - 36 }, y, 36, 38);
                self.btn(
                    p,
                    r,
                    if delta < 0 { "−" } else { "+" },
                    Action::Timer(C::Volume(delta)),
                    0,
                );
            }
            let repeat_label = if compact {
                format!("{}×", alarm.plays)
            } else {
                format!("Repeat    {}×", alarm.plays)
            };
            self.btn(
                p,
                bx(x + w - repeats, y, repeats, 38),
                &repeat_label,
                Action::Timer(C::Repeats),
                0,
            );
            y = start + sound_h;
        }
        let half = (w - gap) / 2;
        self.btn(
            p,
            bx(x, y, half, 39),
            if running { "Keep timer" } else { "Cancel" },
            if settings {
                Action::Configure(crate::settings::Section::Play)
            } else {
                Action::ExitPanel
            },
            0,
        );
        let save = bx(x + half + gap, y, w - half - gap, 39);
        if timer.seconds == 0 {
            p.glass(save, 10, self.colors.card);
            p.text(save, "Set time", 14, true, self.colors.muted, true);
        } else {
            let label = if settings {
                "Save defaults"
            } else if running {
                "Restart timer"
            } else {
                "Start AFK"
            };
            self.btn(p, save, label, Action::Timer(C::Save), 1);
        }
    }

    fn countdown_layout(&self) -> CountdownLayout {
        let h = self.h - self.header();
        let w = (self.w - 28).min(540);
        let x = (self.w - w) / 2;
        let large = h >= 306 && w >= 410;
        let height = if large { 282 } else { 127 };
        let top = self.header() + ((h - height) / 2).max(0);
        CountdownLayout {
            card: bx(x, top, w, height),
            clock: bx(
                x + 20,
                top + if large { 73 } else { 22 },
                w - 40,
                if large { 77 } else { 48 },
            ),
            large,
        }
    }

    pub(crate) fn invalidate_clock(&self) {
        let CountdownLayout { clock, large, .. } = self.countdown_layout();
        if large && self.toast.is_none() {
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), Some(&clock.pixels(self.scale)), false);
            }
        } else {
            self.refresh();
        }
    }

    // A normal second tick only changes the digits and progress bar. Retain
    // the existing hit targets and avoid allocating a whole-monitor buffer.
    pub(super) fn paint_clock_tick(&self, dc: HDC, damage: RECT) -> bool {
        let Some(timer) = self.player.as_ref().and_then(|p| p.countdown) else {
            return false;
        };
        let CountdownLayout { card, clock, large } = self.countdown_layout();
        if !large
            || self.minimized
            || self.panel != Panel::Page
            || self.toast.is_some()
            || damage != clock.pixels(self.scale)
        {
            return false;
        }
        let mut p = Canvas::region(dc, clock, self.scale)
            .with_appearance(self.prefs.large_text, self.colors);
        p.glass(
            bx(card.x - clock.x, card.y - clock.y, card.w, card.h),
            23,
            self.colors.surface_or(0x111a23),
        );
        self.clock_face(&mut p, bx(0, 0, clock.w, clock.h), timer, large);
        true
    }

    fn clock_face(&self, p: &mut Canvas, area: Area, timer: Countdown, large: bool) {
        let now = Instant::now();
        p.text(
            bx(area.x, area.y, area.w, if large { 63 } else { 43 }),
            &timer.display(now),
            if large { 41 } else { 27 },
            true,
            self.fg(),
            true,
        );
        let track = bx(area.x, area.y + area.h - 3, area.w, 3);
        p.fill(track, self.colors.or(0x293743, self.colors.border));
        let fraction = timer.remaining(now) as f32 / timer.settings.seconds as f32;
        p.fill(
            bx(
                track.x,
                track.y,
                (track.w as f32 * fraction) as i32,
                track.h,
            ),
            self.colors.accent,
        );
    }

    pub(super) fn countdown_ui(&mut self, p: &mut Canvas, timer: Countdown) {
        let CountdownLayout { card, clock, large } = self.countdown_layout();
        let (x, top, w) = (card.x, card.y, card.w);
        if large {
            p.glass(card, 23, self.colors.surface_or(0x111a23));
            p.icon(
                "timer",
                x + w / 2,
                top + 32,
                self.colors.secondary_or(0xd0c6ff),
            );
        }
        let y = top + if large { 51 } else { 0 };
        p.text(
            bx(x, y, w, 24),
            "AFK   ·   Focus resumes in",
            14,
            true,
            self.colors.secondary_or(0xc8bdf7),
            true,
        );
        self.clock_face(p, clock, timer, large);
        if large {
            p.text(
                bx(x + 20, y + 111, w - 40, 28),
                &self.current().title,
                14,
                false,
                self.colors.muted,
                true,
            );
        }
        let gap = if large { 9 } else { 4 };
        let inset = if large { 18 } else { 0 };
        let col = (w - 2 * gap - 2 * inset) / 3;
        let y = y + if large { 157 } else { 80 };
        for (i, (label, action)) in [
            (
                if large { "Edit timer" } else { "Edit" },
                Action::Timer(C::Open),
            ),
            ("Stay AFK", Action::SetProfile(Profile::Afk)),
            (
                if large { "Resume now" } else { "Resume" },
                Action::SetProfile(Profile::Focus),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.btn(
                p,
                bx(
                    x + inset + i as i32 * (col + gap),
                    y,
                    col,
                    if large { 43 } else { 34 },
                ),
                label,
                action,
                u8::from(i == 2),
            );
        }
    }
}
