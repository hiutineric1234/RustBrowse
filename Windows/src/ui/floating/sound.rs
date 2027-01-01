//! Volume and music controls share a native popup but have separate state.
use super::*;
impl App {
    pub(super) fn sound_ui(&mut self, p: &mut Canvas, width: i32, height: i32, dragging: bool) {
        use crate::music::{self, Control as C};
        let local = self.panel == Panel::Music;
        let mut v = if local {
            self.music.volume
        } else {
            self.current().volume
        };
        if dragging {
            if let Some(Action::Sound(C::Level(n))) = self.hover {
                v.level = n.min(v.max());
            }
        }
        let compact = width < 450;
        let x = if compact { 10 } else { 18 };
        let w = width - 2 * x;
        let tab_width = ((width - x - 54) / 2).clamp(1, 145);
        for (label, pos, active, mode) in [
            (
                if tab_width < 120 {
                    "Music"
                } else {
                    "Music player"
                },
                x,
                local,
                Panel::Music,
            ),
            (
                if tab_width < 100 {
                    "Volume"
                } else {
                    "Tab volume"
                },
                x + tab_width + 6,
                !local,
                Panel::Volume,
            ),
        ] {
            let r = bx(pos, 10, tab_width, 35);
            let hover = if active {
                false
            } else {
                self.target(r, Action::Show(mode))
            };
            if active || hover {
                p.glass(
                    r,
                    9,
                    if active {
                        self.colors.selected
                    } else {
                        self.colors.hover
                    },
                );
            }
            p.text(
                r,
                label,
                14,
                true,
                if active {
                    self.colors.accent
                } else {
                    self.colors.muted
                },
                true,
            );
        }
        if height < if local { 292 } else { 220 } {
            if self.game.docked() && height >= 79 {
                self.btn(
                    p,
                    bx(x, 49, w, (height - 54).min(38)),
                    "Pop out Play",
                    Action::PopOut,
                    2,
                );
            }
            return;
        }
        let y = 56;
        if local {
            let n = self.music.count();
            p.icon("music", x + 15, y + 26, self.colors.accent);
            p.text(
                bx(x + 39, y + 1, w - 164, 25),
                &self.music.name(),
                15,
                true,
                self.fg(),
                false,
            );
            let info = if n == 0 {
                "MP3, WAV, FLAC, M4A or OGG".to_owned()
            } else {
                format!(
                    "{} / {n}    ·    {}  /  {}",
                    self.music.index + 1,
                    music::time(self.music.position()),
                    self.music
                        .duration
                        .map(music::time)
                        .unwrap_or("--:--".into())
                )
            };
            p.text(
                bx(x + 39, y + 26, w - 164, 22),
                &info,
                12,
                false,
                self.colors.muted,
                false,
            );
            self.btn(
                p,
                bx(x + w - 118, y + 5, 118, 36),
                "Open files…",
                Action::Sound(C::Open),
                1,
            );
            let t = bx(x, y + 57, w, 3);
            p.rounded(t, 1, self.colors.border);
            if let Some(d) = self.music.duration.filter(|d| !d.is_zero()) {
                let ratio = (self.music.position().as_secs_f64() / d.as_secs_f64()).clamp(0., 1.);
                p.rounded(
                    bx(t.x, t.y, (f64::from(t.w) * ratio) as i32, 3),
                    1,
                    self.colors.accent,
                );
            }
            for (i, (text, c)) in [
                ("Prev", C::Step(-1)),
                ("−10 s", C::Seek(-10)),
                (
                    if self.music.playing() {
                        "Pause"
                    } else {
                        "Play"
                    },
                    C::Toggle,
                ),
                ("+10 s", C::Seek(10)),
                ("Next", C::Step(1)),
                ("Clear", C::Clear),
            ]
            .into_iter()
            .enumerate()
            {
                let cell = (w + 5) / 6;
                let r = bx(x + i as i32 * cell, y + 73, cell - 5, 34);
                if n > 0 {
                    self.btn(p, r, text, Action::Sound(c), if i == 2 { 2 } else { 0 });
                } else {
                    p.text(r, text, 13, false, self.colors.quiet, true);
                }
            }
        } else {
            let extra = if self.on_canvas() && self.current().page.is_some() && w >= 270 {
                132
            } else {
                0
            };
            p.icon("sound", x + 14, y + 17, self.colors.accent);
            p.text(
                bx(x + 35, y, w - 38 - extra, 35),
                if self.current().page.is_some() {
                    &self.current().title
                } else {
                    "Open a Chromium tab"
                },
                15,
                true,
                self.fg(),
                false,
            );
            if extra != 0 {
                let tab = self.current();
                let label = if tab.video_buttons() {
                    "Hide video bar"
                } else {
                    "Show video bar"
                };
                self.btn(
                    p,
                    bx(x + w - extra + 5, y, extra - 5, 35),
                    label,
                    Action::VideoButton(tab.ticket, crate::state::canvas::VideoCommand::Buttons),
                    1,
                );
            }
        }
        let by = if local { 180 } else { 108 };
        let highlight = if v.level > 100 {
            PEACH
        } else {
            self.colors.accent
        };
        p.text(
            bx(x, by, 82, 38),
            &format!("{}%", v.level),
            24,
            true,
            highlight,
            false,
        );
        if w >= 340 {
            for (i, (label, change)) in [("−10", -10), ("+10", 10)].into_iter().enumerate() {
                self.btn(
                    p,
                    bx(x + 84 + 53 * i as i32, by, 47, 34),
                    label,
                    Action::Sound(C::Adjust(change)),
                    0,
                );
            }
        }
        let reset = if w >= 340 { 190 } else { 78 };
        self.btn(
            p,
            bx(x + reset, by, 65, 34),
            "Reset",
            Action::Sound(C::Level(100)),
            0,
        );
        self.btn(
            p,
            bx(x + reset + 73, by, w - reset - 73, 34),
            if compact && v.boost {
                "Boost on"
            } else if compact {
                "Boost"
            } else if v.boost {
                "Boost 500%  ·  On"
            } else {
                "Boost 500%  ·  Off"
            },
            Action::Sound(C::Boost),
            if v.boost { 2 } else { 0 },
        );
        let max = i32::from(v.max());
        let ybar = by + 48;
        let track = bx(x + 9, ybar + 15, w - 18, 6);
        p.rounded(track, 3, self.colors.border);
        let progress = i32::from(v.level) * track.w / max;
        if progress > 0 {
            p.rounded(bx(track.x, track.y, progress, 6), 3, highlight);
        }
        p.circle(
            (track.x + progress) as f32,
            track.cy() as f32,
            7.,
            highlight,
        );
        for i in 0..=max / 10 {
            let left = if i == 0 {
                x
            } else {
                track.x + (10 * i - 5) * track.w / max
            };
            let right = if 10 * i == max {
                x + w
            } else {
                track.x + (10 * i + 5) * track.w / max
            };
            self.target(
                bx(left, ybar, right - left, 36),
                Action::Sound(C::Level((i * 10) as u16)),
            );
        }
        p.text(
            bx(x, ybar + 31, 48, 20),
            "0%",
            12,
            false,
            self.colors.muted,
            false,
        );
        p.text(
            bx(x + w - 46, ybar + 31, 46, 20),
            &format!("{max}%"),
            12,
            false,
            self.colors.muted,
            true,
        );
        if v.boost {
            for n in [100, 200, 300, 400] {
                let pos = track.x + n * track.w / max;
                self.target(
                    bx(pos - 28, ybar + 31, 56, 23),
                    Action::Sound(C::Level(n as u16)),
                );
                p.text(
                    bx(pos - 28, ybar + 31, 56, 23),
                    &format!("{n}%"),
                    12,
                    false,
                    self.colors.muted,
                    true,
                );
            }
        }
        self.target(
            bx(x + w - 52, ybar + 31, 52, 23),
            Action::Sound(C::Level(max as u16)),
        );
        self.target(bx(x, ybar + 31, 42, 23), Action::Sound(C::Level(0)));

        if height < ybar + 115 {
            return;
        }
        let (first, second) = if compact && v.boost {
            ("Start low. Boost can distort.", "Reset returns to 100%.")
        } else if compact && !local {
            ("0% mutes the whole tab.", "New pages start at 100%.")
        } else if v.boost {
            (
                "Start low. Boost may distort loud sounds.",
                "Reset returns to 100%. System volume stays unchanged.",
            )
        } else if local {
            (
                "Playback continues while you browse.",
                "Closing the window clears the queue.",
            )
        } else {
            (
                "Games, video and audio. Navigation resets this tab to 100%.",
                "0% mutes the tab, including embedded players.",
            )
        };
        p.text(
            bx(x, height - 61, w, 22),
            first,
            13,
            false,
            if v.boost { PEACH } else { self.colors.muted },
            false,
        );
        p.text(
            bx(x, height - 38, w, 22),
            second,
            13,
            false,
            self.colors.muted,
            false,
        );
    }
}
