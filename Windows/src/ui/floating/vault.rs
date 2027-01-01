//! The browser owns this header and setup UI. An enabled extension owns
//! its action document in its own child window.
use super::*;
impl App {
    pub(super) fn bitwarden_ui(&mut self, p: &mut Canvas, width: i32, height: i32) {
        let cx = width / 2;
        if self.panel == Panel::Vault {
            let extension = self
                .extensions
                .selected
                .as_ref()
                .and_then(|id| self.prefs.extension_actions.get(id));
            p.icon(
                if extension.is_some() { "puzzle" } else { "key" },
                24,
                23,
                self.colors.accent,
            );
            let title = extension
                .map(|e| format!("Extension    ·    {}", e.label))
                .unwrap_or_else(|| {
                    if width < 315 {
                        "Bitwarden"
                    } else {
                        "Bitwarden    ·    Esc to close"
                    }
                    .to_owned()
                });
            if let Some(url) = self
                .extensions
                .vault
                .as_ref()
                .and_then(|v| v.external_link.clone())
            {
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
            if self.extensions.vault.is_none() {
                p.text(
                    bx(14, height / 2 - 20, width - 28, 40),
                    "Opening extension…",
                    15,
                    false,
                    self.colors.muted,
                    true,
                );
            }
            return;
        }
        if self.panel == Panel::DownloadBitwarden {
            let y = (height / 2 - 50).max(26);
            p.text(
                bx(12, y, width - 24, 43),
                "Setting up Bitwarden…",
                if width < 370 { 16 } else { 24 },
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(12, y + 52, width - 24, 30),
                if width < 540 {
                    "Verifying the GitHub release."
                } else {
                    "Downloading from GitHub and checking the release before installation."
                },
                14,
                false,
                self.colors.muted,
                true,
            );
            return;
        }
        let enable = self.prefs.bitwarden_id.is_some();
        if width < 318 || height < 292 {
            // Never present a consent button when the notice cannot fit.
            p.text(
                bx(8, 8, width - 54, 32),
                "Bitwarden",
                18,
                true,
                self.fg(),
                true,
            );
            if height >= 146 {
                p.text(
                    bx(8, 44, width - 16, 26),
                    "Enlarge this window to",
                    14,
                    false,
                    self.colors.text,
                    true,
                );
                p.text(
                    bx(8, 69, width - 16, 26),
                    "review permissions.",
                    14,
                    false,
                    self.colors.text,
                    true,
                );
            }
            if self.game.docked() {
                self.btn(
                    p,
                    bx(cx - 82, if height < 146 { 44 } else { 101 }, 164, 34),
                    "Pop out Play",
                    Action::PopOut,
                    2,
                );
            }
            return;
        }
        if width < 560 || height < 310 {
            p.text(
                bx(40, 8, width - 80, 32),
                "Bitwarden",
                20,
                true,
                self.fg(),
                true,
            );
            let release = format!(
                "Edge {}   ·   GitHub   ·   {} MB",
                crate::bitwarden::VERSION,
                crate::bitwarden::SIZE / 1_000_000
            );
            let lines = [
                release.as_str(),
                if enable {
                    "This extension is disabled."
                } else {
                    "SHA-256 verified before installation."
                },
                if self.isolated {
                    "Sign in separately in Play."
                } else {
                    "Uses your regular Sable profile."
                },
                "Can read and change websites,",
                "see tabs and access the clipboard.",
                "Autofill and passkeys may be limited.",
                "Updates require a new package.",
            ];
            for (i, line) in lines.iter().enumerate() {
                let color = if i == 0 {
                    self.colors.accent
                } else if (3..=4).contains(&i) {
                    self.colors.text
                } else {
                    self.colors.muted
                };
                p.text(
                    bx(8, 44 + 26 * i as i32, width - 16, 24),
                    line,
                    13,
                    i == 0,
                    color,
                    true,
                );
            }
            self.btn(
                p,
                bx(12, height - 55, 86, 40),
                "Cancel",
                Action::ExitPanel,
                0,
            );
            self.btn(
                p,
                bx(106, height - 55, width - 118, 40),
                if enable {
                    "Enable Bitwarden"
                } else {
                    "Download and install"
                },
                Action::Apply,
                1,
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
            self.colors.accent,
            true,
        );
        let lines = [
            if enable {
                "The installed Bitwarden extension is disabled."
            } else if self.isolated {
                "Install from GitHub into this separate Play profile."
            } else {
                "Downloads from github.com/bitwarden/clients into this regular profile."
            },
            "It can read and change websites, see tabs and access the clipboard.",
            if self.isolated {
                "Sign in separately here. Your regular vault stays separate."
            } else {
                "Open Bitwarden from the toolbar or the Extensions menu to sign in."
            },
            "Autofill and passkeys may be limited. Updates require a new package.",
        ];
        for (i, line) in lines.iter().enumerate() {
            p.text(
                bx(x + 12, y + 101 + i as i32 * 31, width - 24, 26),
                line,
                14,
                false,
                if i == 1 {
                    self.colors.text_or(PEACH)
                } else {
                    self.colors.muted_or(0xbac9c6)
                },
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
            if enable {
                "Enable Bitwarden"
            } else {
                "Download and install"
            },
            Action::Apply,
            1,
        );
    }
}
