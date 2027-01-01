//! Select sources, preview the chosen records and search local imports.
use super::*;
use crate::transfer::{Item, Kind};

const LABELS: [&str; 6] = [
    "Bookmarks",
    "Open tabs",
    "Recent",
    "History",
    "Reading list",
    "Top sites",
];

fn detail(item: &Item) -> String {
    let mut parts = vec![LABELS[item.kind as usize].to_string()];
    if !item.group.is_empty() {
        parts.push(item.group.clone());
    }
    if item.kind == Kind::Reading {
        parts.push(if item.read { "Read" } else { "Unread" }.to_string());
    }
    if item.kind == Kind::History && item.visits > 0 {
        parts.push(format!("{} visits", item.visits));
    }
    if item.pinned {
        parts.push("Pinned".into());
    }
    if !item.color.is_empty() {
        parts.push(item.color.clone());
    }
    parts.push(item.url.clone());
    parts.join("   ·   ")
}

impl App {
    pub(super) fn reading_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Preparing preview");
        p.text(
            bx(x, y + 70, w, 40),
            "Reading local links and checking for duplicates. Nothing has been imported.",
            15,
            false,
            self.colors.muted,
            false,
        );
        self.btn(p, bx(x, y + 136, 136, 42), "Cancel", Action::ExitPanel, 0);
    }

    pub(super) fn import_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Import browser data");
        self.btn(
            p,
            bx(x + w - 165, y + 5, 165, 38),
            "View imported",
            Action::Archive(0),
            2,
        );
        let choices = [
            (
                "search",
                "From this PC",
                "Preview bookmarks, history and top sites from a local profile.",
                "Find browsers",
                Action::FindSources,
            ),
            (
                "import",
                "From a file",
                "Choose bookmark HTML, a Bookmarks file or transfer JSON.",
                "Choose file…",
                Action::ChooseFile,
            ),
            (
                "send",
                "Include open tabs and reading list",
                "Load Sable Transfer in your old browser. Save a file, then import it here.",
                "Open folder",
                Action::TransferFolder,
            ),
        ];
        let step = ((self.h - y - 140) / 3).clamp(70, 94);
        for (i, (icon, title, desc, button, action)) in choices.into_iter().enumerate() {
            let a = bx(x, y + 60 + i as i32 * step, w, step - 7);
            let hot = self.target(a, action);
            p.glass(
                a,
                14,
                if hot {
                    self.colors.hover
                } else {
                    self.colors.card
                },
            );
            p.icon(icon, x + 25, a.cy(), self.colors.accent);
            p.text(
                bx(x + 48, a.cy() - 26, w - 220, 26),
                title,
                16,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 48, a.cy() + 1, w - 220, 23),
                desc,
                13,
                false,
                self.colors.muted_or(0xa8b8b5),
                false,
            );
            let b = bx(x + w - 155, a.cy() - 19, 142, 38);
            p.glass(
                b,
                10,
                if i == 0 {
                    self.colors.accent
                } else {
                    self.colors.selected
                },
            );
            p.text(
                b,
                button,
                14,
                true,
                if i == 0 {
                    self.colors.on_accent
                } else {
                    self.colors.accent
                },
                true,
            );
        }
        let end = y + 68 + step * 3;
        self.btn(p, bx(x, end, 165, 38), "Setup guide", Action::Guide, 0);
        p.text(
            bx(x + 182, end, w - 182, 38),
            "Review and choose categories before any data is saved.",
            14,
            false,
            self.colors.muted,
            false,
        );
        if self.h > end + 87 {
            p.text(
                bx(x, end + 54, w, 24),
                "Passwords, cookies, payment details and private tabs stay out of the transfer.",
                13,
                false,
                self.colors.muted,
                false,
            );
        }
    }
    pub(super) fn sources_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Choose a profile");
        self.btn(
            p,
            bx(x + w - 132, y + 4, 132, 38),
            "Other ways",
            Action::ExitPanel,
            2,
        );
        let n = self.imports.sources.len();
        if n == 0 {
            self.empty(
                p,
                y + 55,
                "No supported profiles found",
                "Choose Other ways to import an exported file instead.",
            );
            return;
        }
        p.text(bx(x,y+48,w,35),"Choose one to read the listed data for a preview. Only the selected categories will be imported.",14,false,self.colors.muted,false);
        let rows = self.rows();
        self.scroll = self.scroll.min(n.saturating_sub(rows));
        for i in self.scroll..(self.scroll + rows).min(n) {
            let r = bx(x, y + 92 + (i - self.scroll) as i32 * 60, w, 54);
            let hot = self.target(r, Action::UseSource(i));
            let s = &self.imports.sources[i];
            p.glass(
                r,
                12,
                if hot {
                    self.colors.hover
                } else {
                    self.colors.card
                },
            );
            p.icon("globe", r.x + 24, r.cy(), self.colors.accent);
            p.text(
                bx(x + 47, r.y, w / 2 - 64, r.h),
                &format!("{}   ·   {}", s.browser, s.profile),
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + w / 2 - 14, r.y, w / 2 - 26, r.h),
                &s.details,
                13,
                false,
                self.colors.muted_or(0xa7b5b5),
                false,
            );
            p.icon("next", x + w - 22, r.cy(), self.colors.muted);
        }
        self.pager(p, n);
    }
    pub(super) fn archive_ui(&mut self, p: &mut Canvas) {
        let (x, y, w) = self.heading(p, "Imported data");
        if !self.imports.archive.items.is_empty() {
            self.btn(
                p,
                bx(x + w - 260, y + 5, 85, 38),
                "Clear",
                Action::Show(Panel::ClearArchive),
                0,
            );
        }
        self.btn(
            p,
            bx(x + w - 162, y + 5, 162, 38),
            "Import data…",
            Action::Import,
            1,
        );
        let bar = self.archive_field();
        p.field(bar, 11, self.field(), unsafe { GetFocus() } == self.edit);
        let filter = self.imports.archive.filter;
        self.btn(
            p,
            bx(x + w - 102, bar.y, 102, 39),
            "Search",
            Action::Archive(filter),
            2,
        );
        let tags = [
            "All",
            "Bookmarks",
            "Open tabs",
            "Recent",
            "History",
            "Reading list",
            "Top sites",
        ];
        let lengths = [60, 128, 111, 98, 99, 126, 106];
        let mut left = x;
        for (i, name) in tags.iter().enumerate() {
            let size = w * lengths[i] / 728;
            self.section_button(
                p,
                bx(left, bar.y + 49, size - 3, 33),
                name,
                Action::Archive(i),
                filter == i,
            );
            left += size;
        }
        let n = self.imports.archive.visible.len();
        if self.imports.archive.items.is_empty() {
            let top = (y + 183 + ((self.h - y - 315) / 3).max(3)).min(self.h - 150);
            p.text(
                bx(x, top, w, 38),
                "Bring your pages from another browser",
                22,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(x, top + 43, w, 25),
                "Select Import data to find local browsers or choose an export.",
                14,
                false,
                self.colors.muted,
                true,
            );
            p.text(
                bx(x, top + 75, w, 25),
                "For live tabs and your reading list, use Sable Transfer in your old browser.",
                14,
                false,
                self.colors.muted,
                true,
            );
            p.text(
                bx(x, top + 107, w, 25),
                "Your archive stays on this PC. Only bookmarks added to Library can sync.",
                14,
                false,
                self.colors.accent,
                true,
            );
        } else if n == 0 {
            self.empty(
                p,
                bar.y + 92,
                "No matches",
                "Try another category or clear the search field.",
            );
        }
        let count = self.rows();
        self.scroll = self.scroll.min(n.saturating_sub(count));
        for i in self.scroll..(self.scroll + count).min(n) {
            let top = bar.y + 91 + (i - self.scroll) as i32 * 60;
            let r = &self.imports.archive.items[self.imports.archive.visible[i]];
            let title = r.title.clone();
            let detail = detail(r);
            let url = r.url.clone();
            let a = bx(x, top, w, 55);
            if self.target(a, Action::Go(url)) {
                p.glass(a, 10, self.colors.card);
            }
            p.icon("globe", x + 17, top + 27, self.colors.accent);
            p.text(
                bx(x + 38, top + 5, w - 74, 24),
                &title,
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 38, top + 30, w - 66, 20),
                &detail,
                13,
                false,
                self.colors.muted,
                false,
            );
            p.icon("next", x + w - 17, top + 27, self.colors.quiet);
        }
        self.pager(p, n);
    }
    pub(super) fn preview_ui(&mut self, p: &mut Canvas) {
        let Some(plan) = self.imports.archive.preview.as_ref() else {
            return;
        };
        let (counts, chosen, skipped, total, share, allow, added) = (
            plan.counts,
            plan.chosen,
            plan.skipped,
            plan.selected(),
            plan.library,
            plan.can_share,
            plan.to_share,
        );
        let (x, y, w) = self.heading(p, "Import browser data");
        p.text(
            bx(x + w - 206, y + 4, 206, 38),
            &format!("{total} selected  ·  {skipped} skipped"),
            14,
            true,
            self.colors.accent,
            true,
        );
        for (i, label) in LABELS.iter().enumerate() {
            let r = bx(
                x + i as i32 % 3 * (w / 3 + 3),
                y + 60 + i as i32 / 3 * 60,
                w / 3 - 6,
                51,
            );
            let ink = if chosen[i] {
                self.colors.accent
            } else if counts[i] == 0 {
                self.colors.quiet
            } else {
                self.fg()
            };
            let hot = counts[i] != 0 && self.target(r, Action::ImportKind(i));
            p.glass(
                r,
                11,
                if hot {
                    self.colors.hover
                } else if chosen[i] {
                    self.colors.selected
                } else {
                    self.colors.card
                },
            );
            p.text(
                bx(r.x + 13, r.y, r.w - 89, r.h),
                label,
                14,
                true,
                ink,
                false,
            );
            p.text(
                bx(r.x + r.w - 79, r.y, 74, r.h),
                &counts[i].to_string(),
                14,
                true,
                ink,
                true,
            );
        }
        let text = if added == 0 {
            "No new bookmarks for Library.".into()
        } else if !allow {
            "Library limit reached. Bookmarks will remain in the local archive.".into()
        } else if !chosen[0] {
            "Bookmarks are excluded.".into()
        } else if share {
            format!("On   ·   Add {added} bookmarks to Library for the next phone sync")
        } else {
            "Off   ·   Keep bookmarks in this local archive only".into()
        };
        let r = bx(x, y + 185, w, 39);
        if allow && chosen[0] {
            self.btn(p, r, &text, Action::ImportSync, if share { 2 } else { 0 });
        } else {
            p.text(r, &text, 14, false, self.colors.muted, true);
        }
        p.text(
            bx(x, y + 232, w, 25),
            "Tabs become saved groups. Imported history stays on this PC.",
            14,
            false,
            self.fg(),
            true,
        );
        p.text(
            bx(x, y + 259, w, 22),
            if self.imports.archive.unavailable {"Some files were unavailable. Close the source browser and retry or use Sable Transfer."} else {"Nothing opens automatically. Unsupported links and duplicates are skipped."},
            13,
            false,
            self.colors.muted,
            true,
        );
        self.btn(
            p,
            bx(self.w / 2 - 151, y + 302, 141, 42),
            "Cancel",
            Action::ExitPanel,
            0,
        );
        self.btn(
            p,
            bx(self.w / 2 + 8, y + 302, 141, 42),
            "Import",
            Action::Apply,
            1,
        );
    }
}
