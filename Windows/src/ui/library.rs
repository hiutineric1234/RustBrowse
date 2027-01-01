//! Bookmarks, shared tabs and one-time pairing.
use super::*;

impl App {
    pub(super) fn library_ui(&mut self, p: &mut Canvas, tabs: bool) {
        let (x, y, w) = self.heading(p, "Library");
        self.section_button(
            p,
            bx(x + w - 248, y + 6, 118, 36),
            "Bookmarks",
            Action::Show(Panel::Library(false)),
            !tabs,
        );
        self.section_button(
            p,
            bx(x + w - 128, y + 6, 128, 36),
            "Shared tabs",
            Action::Show(Panel::Library(true)),
            tabs,
        );
        let rows = self
            .library
            .lock()
            .unwrap()
            .data
            .active(if tabs { "tab" } else { "bookmark" });
        let detail = if tabs {
            "Scan a new code for each sync."
        } else {
            "Bookmarks sync when you scan a code."
        };
        p.text(
            bx(x, y + 51, w - 312, 33),
            detail,
            14,
            false,
            self.colors.muted,
            false,
        );
        self.btn(
            p,
            bx(x + w - 307, y + 50, 146, 35),
            "Import & search",
            Action::Archive(0),
            0,
        );
        if !self.home() {
            let saved = rows.iter().any(|e| e.url == self.current().url);
            self.btn(
                p,
                bx(x + w - 150, y + 50, 150, 35),
                if tabs {
                    "Share current tab"
                } else if saved {
                    "Update bookmark"
                } else {
                    "Save current tab"
                },
                if tabs { Action::Send } else { Action::Bookmark },
                2,
            );
        }
        if rows.is_empty() {
            self.empty(
                p,
                y + 85,
                if tabs {
                    "No shared tabs yet"
                } else {
                    "No bookmarks yet"
                },
                if tabs {
                    "Use Share current tab, then select Sync."
                } else {
                    "Use the bookmark icon to save a page."
                },
            );
        }
        let n = rows.len();
        self.scroll = self.scroll.min(n.saturating_sub(self.rows()));
        for (i, e) in rows.iter().enumerate().skip(self.scroll).take(self.rows()) {
            let top = y + 99 + 60 * (i - self.scroll) as i32;
            let a = bx(x, top, w, 56);
            if self.target(a, Action::Go(e.url.clone())) {
                p.glass(a, 10, self.colors.card);
            }
            p.icon(
                if tabs { "send" } else { "saved" },
                x + 20,
                top + 28,
                self.colors.accent,
            );
            p.text(
                bx(x + 46, top + 4, w - 180, 24),
                if e.title.is_empty() { &e.url } else { &e.title },
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 46, top + 29, w - 180, 21),
                &e.url,
                13,
                false,
                self.colors.muted,
                false,
            );
            self.icon_button(
                p,
                bx(x + w - 46, top + 10, 36, 36),
                "close",
                Action::Show(Panel::Remove(Box::new(e.clone()))),
                false,
            );
        }
        self.pager(p, n);
    }
    pub(super) fn sync_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Sync with Android");
        let side = (self.h - HEADER - 112).clamp(240, 332).min(w / 2 - 10);
        let top = y + 74;
        if let Some(pair) = &self.pairing {
            p.qr(&pair.qr, bx(x, top, side, side));
            let left = x + side + 24;
            let width = w - side - 24;
            let lines = [
                ("01   Connect to the same Wi-Fi", self.fg(), true),
                ("02   In Sable, choose Scan to sync", self.fg(), true),
                ("03   Check the PC address and confirm", self.fg(), true),
            ];
            for (i, (s, c, b)) in lines.iter().enumerate() {
                p.text(
                    bx(left, top + i as i32 * 37, width, 35),
                    s,
                    15,
                    *b,
                    *c,
                    false,
                );
            }
            let seconds = pair
                .until
                .saturating_duration_since(std::time::Instant::now())
                .as_secs();
            p.text(
                bx(left, top + 126, width, 28),
                &format!("{}    •    {seconds}s left", pair.ip),
                15,
                true,
                self.colors.accent,
                false,
            );
            p.text(
                bx(left, top + 166, width, 22),
                "Bookmarks and shared tabs merge both ways.",
                13,
                false,
                self.colors.muted,
                false,
            );
            p.text(
                bx(left, top + 189, width, 22),
                "Removals sync too. Keep this code private.",
                13,
                false,
                self.colors.muted,
                false,
            );
            self.btn(
                p,
                bx(left, top + 233, 135, 39),
                "Cancel sync",
                Action::ExitPanel,
                0,
            );
        } else {
            let msg = self.pair_status.as_deref().unwrap_or("Session finished.");
            p.logo(self.w / 2, top + 45, 32, self.bg(), self.colors.accent);
            p.text(bx(x, top + 112, w, 36), msg, 17, true, self.fg(), true);
            self.btn(
                p,
                bx(self.w / 2 - 155, top + 180, 148, 42),
                "Back",
                Action::ExitPanel,
                0,
            );
            self.btn(
                p,
                bx(self.w / 2 + 6, top + 180, 148, 42),
                "New code",
                Action::Sync,
                1,
            );
        }
    }
}
