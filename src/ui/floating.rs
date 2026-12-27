use super::*;
impl App {
    pub(crate) fn floating_ui(&mut self, p: &mut Canvas, width: i32, height: i32, dragging: bool) {
        p.fill(bx(0, 0, width + 1, height + 1), 0x37524e);
        p.glass(
            bx(1, 1, width - 2, height - 2),
            14,
            if self.prefs.oled { 0x091012 } else { 0x121e25 },
        );
        self.icon_button(
            p,
            bx(width - 41, 6, 33, 33),
            "close",
            Action::ExitPanel,
            false,
        );
        if self.panel == Panel::FindTabs {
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
    }
    fn sound_ui(&mut self, p: &mut Canvas, width: i32, height: i32, dragging: bool) {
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
        let (x, w) = (18, width - 36);
        for (label, pos, active, mode) in [
            ("Music player", x, local, Panel::Music),
            ("Video volume", x + 151, !local, Panel::Volume),
        ] {
            let r = bx(pos, 10, 145, 35);
            let hover = if active {
                false
            } else {
                self.target(r, Action::Show(mode))
            };
            if active || hover {
                p.glass(r, 9, if active { TINT } else { HOT });
            }
            p.text(r, label, 14, true, if active { MINT } else { SOFT }, true);
        }
        let y = 56;
        if local {
            let n = self.music.count();
            p.icon("music", x + 15, y + 26, MINT);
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
                SOFT,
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
            p.rounded(t, 1, STROKE);
            if let Some(d) = self.music.duration.filter(|d| !d.is_zero()) {
                let ratio = (self.music.position().as_secs_f64() / d.as_secs_f64()).clamp(0., 1.);
                p.rounded(bx(t.x, t.y, (f64::from(t.w) * ratio) as i32, 3), 1, MINT);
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
                    p.text(r, text, 13, false, SUB, true);
                }
            }
        } else {
            p.icon("sound", x + 14, y + 17, MINT);
            p.text(
                bx(x + 35, y, w - 38, 35),
                if self.current().page.is_some() {
                    &self.current().title
                } else {
                    "Open a video in Chromium"
                },
                15,
                true,
                self.fg(),
                false,
            );
        }
        let by = if local { 180 } else { 108 };
        let highlight = if v.level > 100 { PEACH } else { MINT };
        p.text(
            bx(x, by, 82, 38),
            &format!("{}%", v.level),
            24,
            true,
            highlight,
            false,
        );
        self.btn(
            p,
            bx(x + 84, by, 47, 34),
            "−10",
            Action::Sound(C::Adjust(-10)),
            0,
        );
        self.btn(
            p,
            bx(x + 137, by, 47, 34),
            "+10",
            Action::Sound(C::Adjust(10)),
            0,
        );
        self.btn(
            p,
            bx(x + 190, by, 65, 34),
            "Reset",
            Action::Sound(C::Level(100)),
            0,
        );
        self.btn(
            p,
            bx(x + 263, by, w - 263, 34),
            if v.boost {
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
        p.rounded(track, 3, STROKE);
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
        p.text(bx(x, ybar + 31, 48, 20), "0%", 12, false, SOFT, false);
        p.text(
            bx(x + w - 46, ybar + 31, 46, 20),
            &format!("{max}%"),
            12,
            false,
            SOFT,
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
                    SOFT,
                    true,
                );
            }
        }
        self.target(
            bx(x + w - 52, ybar + 31, 52, 23),
            Action::Sound(C::Level(max as u16)),
        );
        self.target(bx(x, ybar + 31, 42, 23), Action::Sound(C::Level(0)));

        let (first, second) = if v.boost {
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
                "Play the video first. Navigation resets this tab to 100%.",
                "Some protected or embedded players are unavailable.",
            )
        };
        p.text(
            bx(x, height - 61, w, 22),
            first,
            13,
            false,
            if v.boost { PEACH } else { SOFT },
            false,
        );
        p.text(bx(x, height - 38, w, 22), second, 13, false, SOFT, false);
    }
    fn bitwarden_ui(&mut self, p: &mut Canvas, width: i32, height: i32) {
        let cx = width / 2;
        if self.panel == Panel::Vault {
            let extension = self
                .extension_selected
                .as_ref()
                .and_then(|id| self.prefs.extension_actions.get(id));
            p.icon(
                if extension.is_some() { "puzzle" } else { "key" },
                24,
                23,
                MINT,
            );
            let title = extension
                .map(|e| format!("Extension    ·    {}", e.label))
                .unwrap_or_else(|| "Bitwarden    ·    Esc to close".to_owned());
            if let Some(url) = self.vault.as_ref().and_then(|v| v.external_link.clone()) {
                self.btn(
                    p,
                    bx(45, 6, width - 94, 33),
                    &format!("Open {}  ↗", crate::model::host(&url)),
                    Action::OpenExtensionLink(url),
                    1,
                );
            } else {
                p.text(
                    bx(45, 2, width - 92, 40),
                    &title,
                    14,
                    true,
                    self.fg(),
                    false,
                );
            }
            if self.vault.is_none() {
                p.text(
                    bx(14, height / 2 - 20, width - 28, 40),
                    "Opening extension…",
                    15,
                    false,
                    SOFT,
                    true,
                );
            }
            return;
        }
        if self.panel == Panel::DownloadBitwarden {
            p.text(
                bx(12, 103, width - 24, 43),
                "Setting up Bitwarden…",
                24,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(12, 155, width - 24, 30),
                "Downloading from GitHub and checking the release before installation.",
                14,
                false,
                SOFT,
                true,
            );
            return;
        }
        let (x, y) = (0, 12);
        p.text(
            bx(45, y + 14, width - 90, 38),
            "Bitwarden Password Manager",
            23,
            true,
            self.fg(),
            true,
        );
        let release = format!(
            "Official Edge build {}    ·    {} MB    ·    SHA-256 checked",
            crate::bitwarden::VERSION,
            crate::bitwarden::SIZE / 1_000_000
        );
        p.text(
            bx(x + 15, y + 57, width - 30, 26),
            &release,
            14,
            true,
            MINT,
            true,
        );
        let lines = [
            "Downloads from github.com/bitwarden/clients into this regular profile.",
            "It can read and change websites, see tabs and access the clipboard.",
            "Open Bitwarden from the toolbar or the Extensions menu to sign in.",
            "Autofill and passkeys may be limited. Updates require a new package.",
        ];
        for (i, line) in lines.iter().enumerate() {
            p.text(
                bx(x + 12, y + 101 + i as i32 * 31, width - 24, 26),
                line,
                14,
                false,
                if i == 1 { PEACH } else { 0xbac9c6 },
                true,
            );
        }
        self.btn(
            p,
            bx(cx - 176, y + 247, 136, 42),
            "Cancel",
            Action::ExitPanel,
            0,
        );
        self.btn(
            p,
            bx(cx - 27, y + 247, 203, 42),
            "Download and install",
            Action::Apply,
            1,
        );
    }
}
