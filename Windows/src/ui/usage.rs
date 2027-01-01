//! A small native popup above the still-running game or browser.
use super::*;
use crate::state::usage::{Row, Target, ROW, TOP_PAD};

impl App {
    pub(super) fn usage_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let compact = w < 370;
        let short = h < 181;
        let top = if short { 42 } else { TOP_PAD };
        p.icon("usage", 26, 23, self.colors.accent);
        p.text(
            bx(45, 2, w - 98, 40),
            "Game usage",
            18,
            true,
            self.fg(),
            false,
        );
        let count = self.usage.rows.len();
        if !compact && count != 0 {
            p.circle((w - 144) as f32, 23., 3., self.colors.accent);
            p.text(
                bx(w - 136, 4, 91, 37),
                "Every 2 sec",
                12,
                false,
                self.colors.muted,
                true,
            );
        }
        if count == 0 {
            p.glass(bx(12, top, w - 24, ROW - 5), 11, self.field());
            p.text(
                bx(22, top + 10, w - 44, 29),
                "No active games",
                16,
                true,
                self.fg(),
                true,
            );
            p.text(
                bx(16, top + 41, w - 32, 25),
                "Open Play or choose In-tab profiles on a game page.",
                13,
                false,
                self.colors.muted,
                true,
            );
            p.text(
                bx(17, h - 43, w - 34, 36),
                "Regular tabs are excluded.",
                12,
                false,
                self.colors.muted,
                true,
            );
            return;
        }
        let rows = self.usage_rows();
        for (n, row) in self
            .usage
            .rows
            .iter()
            .skip(self.scroll)
            .take(rows)
            .enumerate()
        {
            self.usage_row(p, bx(11, top + ROW * n as i32, w - 22, ROW - 5), row);
        }
        let bottom = if short { top + ROW } else { h - 43 };
        let mut right = w - 14;
        if count > rows {
            self.icon_button(
                p,
                bx(w - 74, bottom + 1, 30, 31),
                "up",
                Action::Scroll(-(rows as i32)),
                false,
            );
            self.icon_button(
                p,
                bx(w - 42, bottom + 1, 30, 31),
                "down",
                Action::Scroll(rows as i32),
                false,
            );
            right -= 70;
        }
        let summary = if self.usage.rows.iter().any(|r| r.shared) {
            "Shared includes other tabs using the same process."
        } else if self
            .usage
            .rows
            .iter()
            .any(|r| r.report.is_some_and(|p| p.partial))
        {
            "Partial readings exclude unavailable processes."
        } else if self
            .usage
            .rows
            .iter()
            .any(|r| r.report.is_some_and(|p| p.committed))
        {
            if compact {
                "Commit includes paged memory."
            } else {
                "Commit includes private memory paged out to disk."
            }
        } else if compact {
            "Play host + Chromium"
        } else if self
            .usage
            .rows
            .iter()
            .any(|r| matches!(r.target, Target::Tab(_)))
        {
            "In-tab games show renderer use only."
        } else {
            "Includes the Play window and its Chromium processes."
        };
        p.text(
            bx(17, bottom, right - 17, (h - bottom - 4).min(34)),
            summary,
            12,
            false,
            self.colors.muted,
            false,
        );
    }

    fn usage_row(&self, p: &mut Canvas, r: Area, row: &Row) {
        let small = r.w < 345;
        let (title, detail) = match row.target {
            Target::Play => {
                let title = if self.isolated {
                    self.tabs
                        .first()
                        .filter(|t| !t.title.is_empty() && !t.url.is_empty())
                        .map(|t| crate::state::finder::title(&t.title))
                        .unwrap_or("Play window")
                } else {
                    "Play window"
                };
                (title, "Dedicated")
            }
            Target::Tab(id) => {
                let title = self
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .map(|t| crate::state::finder::title(&t.title))
                    .filter(|t| !t.is_empty())
                    .unwrap_or("Game tab");
                (title, if row.shared { "Shared" } else { "In tab" })
            }
        };
        let ink = if row.mode == Some(Profile::Focus) {
            self.colors.accent
        } else if row.mode == Some(Profile::Afk) {
            PEACH
        } else {
            self.colors.secondary_or(0xc1c3ff)
        };
        p.glass(r, 11, self.field());
        let left = r.x + 13;
        let right = r.x + r.w - 13;
        let mode = row.mode.map_or("Play", Profile::name);
        let tag = if small {
            mode.to_owned()
        } else {
            format!("{detail}  ·  {mode}")
        };
        let tag_w = p.measure(&tag, 13, true) + 4;
        if !small {
            p.icon(
                "game",
                left + 9,
                r.y + 20,
                self.colors.secondary_or(0xcbbdff),
            );
        }
        let start = if small { left } else { left + 29 };
        p.text(
            bx(start, r.y + 4, right - start - tag_w - 5, 30),
            title,
            14,
            true,
            self.fg(),
            false,
        );
        p.text(
            bx(right - tag_w, r.y + 4, tag_w, 30),
            &tag,
            13,
            true,
            ink,
            true,
        );
        p.fill(bx(left, r.y + 37, right - left, 1), self.colors.border);
        let Some(report) = row.report else {
            p.text(
                bx(left, r.y + 40, right - left, 40),
                "Measuring…",
                14,
                false,
                self.colors.muted,
                true,
            );
            return;
        };
        if report.mib.is_none() && report.cpu.is_none() {
            p.text(
                bx(left, r.y + 40, right - left, 40),
                "Usage unavailable",
                14,
                false,
                self.colors.muted,
                true,
            );
            return;
        }
        let cpu = report
            .cpu
            .map_or_else(|| "…".into(), |n| format!("{}.{:01}%", n / 10, n % 10));
        let memory = report
            .mib
            .map_or_else(|| "—".to_owned(), |n| format!("{n} MiB"));
        let ram_name = if report.committed { "Commit" } else { "RAM" };
        let cut = r.mid() - if small { 10 } else { 0 };
        p.fill(bx(cut, r.y + 47, 1, 28), self.colors.border);
        for (x, width, label, value, color) in [
            (left, cut - left, "CPU", cpu, self.colors.accent),
            (
                cut + 12,
                right - cut - 12,
                ram_name,
                memory,
                self.colors.secondary_or(0xb9cafa),
            ),
        ] {
            if small {
                p.text(
                    bx(x, r.y + 39, width, 17),
                    label,
                    11,
                    false,
                    self.colors.muted,
                    false,
                );
                p.text(bx(x, r.y + 55, width, 27), &value, 14, true, color, false);
            } else {
                let offset = (p.measure(label, 12, false) + 9).max(43);
                p.text(
                    bx(x, r.y + 41, offset, 38),
                    label,
                    12,
                    false,
                    self.colors.muted,
                    false,
                );
                p.text(
                    bx(x + offset, r.y + 39, width - offset, 41),
                    &value,
                    18,
                    true,
                    color,
                    false,
                );
            }
        }
    }
}
