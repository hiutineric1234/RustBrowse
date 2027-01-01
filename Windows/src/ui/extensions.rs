//! Extension management for the current profile.
use super::*;

impl App {
    pub(super) fn starting_label(&self) -> bool {
        self.tabs
            .iter()
            .any(|t| t.engine == Some(Engine::Chromium) && t.loading && t.page.is_none())
    }
    pub(super) fn extensions_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Extensions");
        if self.extension_page().is_none() {
            self.empty(
                p,
                y + 48,
                if self.prefs.mode == Mode::Lite {
                    "Chromium is off"
                } else {
                    "Starting Chromium…"
                },
                "Installed extensions run only while Chromium is active.",
            );
            self.btn(
                p,
                bx(self.w / 2 - 96, self.h - 93, 192, 40),
                "Choose engine",
                Action::Show(Panel::Engines),
                2,
            );
            return;
        }
        self.btn(
            p,
            bx(x + w - 170, y + 5, 170, 40),
            "Load unpacked…",
            Action::ChooseExtension,
            1,
        );
        self.btn(
            p,
            bx(x + w - 321, y + 5, 140, 40),
            "Bitwarden",
            Action::Bitwarden,
            2,
        );
        p.text(
            bx(x, y + 56, w, 34),
            "Pin extensions from the puzzle menu. Only load unpacked extensions you trust.",
            14,
            false,
            self.colors.muted,
            false,
        );
        let n = self.extensions.installed.len();
        self.scroll = self.scroll.min(n.saturating_sub(self.rows()));
        for i in self.scroll..(self.scroll + self.rows()).min(n) {
            let a = bx(x, y + 95 + 60 * (i - self.scroll) as i32, w, 53);
            let ext = &self.extensions.installed[i];
            p.glass(a, 10, self.colors.card);
            p.text(
                bx(x + 16, a.y, w - 285, 53),
                &ext.name,
                15,
                true,
                self.fg(),
                false,
            );
            let active = ext.enabled;
            let id = ext.id.clone();
            self.btn(
                p,
                bx(x + w - 249, a.y + 8, 108, 37),
                if active { "Disable" } else { "Enable" },
                Action::ChangeExt(id.clone()),
                if active { 2 } else { 0 },
            );
            self.btn(
                p,
                bx(x + w - 127, a.y + 8, 115, 37),
                "Remove",
                Action::Show(Panel::RemoveExt(id)),
                3,
            );
        }
        if n == 0 {
            self.empty(
                p,
                y + 90,
                "No extensions installed",
                "Choose a folder with a manifest.json file to get started.",
            );
        }
        self.pager(p, n);
    }
}
