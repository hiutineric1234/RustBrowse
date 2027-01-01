//! Review prompts. Confirmed operations run in state::confirmation.
use super::*;

impl App {
    pub(super) fn confirm_ui(&mut self, p: &mut Canvas, panel: Panel) {
        let (title, desc, detail, button): (&str, &str, String, &str) = match panel {
            Panel::ReloadForPlay => (
                "Reload in Chromium?",
                "This tab uses Servo. Reloading may lose unsaved progress or form data.",
                "Other tabs and your engine preference stay the same.".into(),
                "Reload",
            ),
            Panel::LeavePlay => (
                "Leave this game?",
                "This closes the current page. Your game may lose unsaved progress.",
                "Choose Cancel to keep the page open.".into(),
                "Close game",
            ),
            Panel::ClearArchive => (
                "Clear imported data?",
                "This clears imported links and history from the local archive.",
                "Bookmarks in Library and saved tab groups will remain.".into(),
                "Clear",
            ),
            Panel::ClearVisits=>(
                "Clear recent addresses?",
                "Remove recent pages and searches from address suggestions.",
                format!("{} local visits. Open tabs, bookmarks and imported history stay.",self.suggestions.count()),
                "Clear",
            ),
            Panel::Discard => (
                "Unload other tabs?",
                "The URLs stay in the tab strip. Unsaved form changes and Servo navigation may be lost.",
                "AFK games, paused games and Chromium tabs playing audio stay loaded.".into(),
                "Unload",
            ),
            Panel::Remove(item) => (
                "Remove this link?",
                "This removal will also be applied to your phone on the next sync.",
                item.url,
                "Remove",
            ),
            Panel::Install(path) => (
                "Trust this extension?",
                "An extension may read and change pages you visit. Only load code you trust.",
                path,
                "Load",
            ),
            Panel::RemoveSite(i) => (
                "Remove this shortcut?",
                "This only removes the site from your home page.",
                self.prefs.sites.get(i).map(|s|s.title.clone()).unwrap_or_default(),
                "Remove",
            ),
            Panel::RemoveExt(id) => (
                "Remove extension?",
                "This removes it from Sable's Chromium profile.",
                self.extensions.installed.iter().find(|e|e.id==id).map(|e|e.name.clone()).unwrap_or_default(),
                "Remove",
            ),
            _ => return,
        };
        let x = self.w / 2;
        let y = (self.h + HEADER) / 2 - 110;
        p.glass(bx(x - 310, y - 18, 620, 235), 20, self.colors.card);
        p.text(bx(x - 288, y, 576, 48), title, 24, true, self.fg(), true);
        p.text(
            bx(x - 296, y + 60, 592, 29),
            desc,
            14,
            false,
            self.colors.muted_or(0xaebdb6),
            true,
        );
        p.text(
            bx(x - 284, y + 93, 568, 30),
            &detail,
            13,
            false,
            self.colors.muted,
            true,
        );
        self.btn(
            p,
            bx(x - 145, y + 144, 135, 43),
            "Cancel",
            Action::ExitPanel,
            0,
        );
        self.btn(p, bx(x + 10, y + 144, 135, 43), button, Action::Apply, 1);
    }
}
