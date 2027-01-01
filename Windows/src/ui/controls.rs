//! Shared palette helpers, clickable regions, buttons and list controls.
use super::*;

impl App {
    pub(super) fn bg(&self) -> u32 {
        self.colors.or(
            if self.prefs.oled { 0 } else { 0x0c121e },
            self.colors.background,
        )
    }
    pub(super) fn field(&self) -> u32 {
        self.colors.field(self.prefs.oled)
    }
    pub(super) fn fg(&self) -> u32 {
        self.colors.text_or(if !self.prefs.oled {
            0xf2f6f4
        } else if self.active {
            0xf0f6f4
        } else {
            0xd6e2e2
        })
    }
    pub(super) fn target(&mut self, r: Area, a: Action) -> bool {
        let hot = self.hover.as_ref() == Some(&a);
        self.hits.push((r, a));
        hot
    }
    pub(super) fn btn(&mut self, p: &mut Canvas, r: Area, label: &str, a: Action, kind: u8) {
        let hot = self.target(r, a);
        let (base, fg) = match kind {
            1 => (
                self.colors.or(
                    if hot { 0xafeaca } else { self.colors.accent },
                    self.colors.primary,
                ),
                self.colors.on_accent,
            ),
            2 => (
                if hot && !self.colors.high() {
                    self.colors.or(0x274537, self.colors.hover)
                } else {
                    self.colors.selected
                },
                self.colors.on_selection,
            ),
            3 if self.colors.high() => (self.colors.selected, self.colors.on_selection),
            3 => (if hot { 0x4a2e26 } else { 0x341f1c }, 0xf3b2a0),
            _ => (
                if hot { self.colors.hover } else { self.field() },
                self.fg(),
            ),
        };
        p.glass(r, 10, base);
        p.text(r, label, 14, true, fg, true);
    }
    pub(super) fn icon_button(&mut self, p: &Canvas, r: Area, name: &str, a: Action, on: bool) {
        let hot = self.target(r, a);
        if hot {
            p.glass(r, 9, self.colors.hover);
        }
        p.icon(
            name,
            r.mid(),
            r.cy(),
            if on {
                self.colors.accent
            } else if hot {
                self.fg()
            } else {
                self.colors.muted_or(0xa4b0ab)
            },
        );
    }
    pub(super) fn heading(&mut self, p: &mut Canvas, name: &str) -> (i32, i32, i32) {
        let width = (self.w - 80).min(728);
        let x = (self.w - width) / 2;
        let y = HEADER + 22;
        p.text(bx(x, y, width - 200, 48), name, 30, true, self.fg(), false);
        (x, y, width)
    }
    pub(super) fn section_button(
        &mut self,
        p: &mut Canvas,
        r: Area,
        s: &str,
        to: Action,
        active: bool,
    ) {
        let hot = self.target(r, to);
        if active || hot {
            p.glass(
                r,
                10,
                if active {
                    self.colors.selected
                } else {
                    self.colors.hover
                },
            );
        }
        p.text(
            r,
            s,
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
    pub(super) fn empty(&self, p: &mut Canvas, y: i32, a: &str, b: &str) {
        let center = (self.h + y) / 2;
        p.logo(self.w / 2, center - 52, 22, self.bg(), self.colors.accent);
        p.text(
            bx(20, center - 17, self.w - 40, 32),
            a,
            19,
            true,
            self.fg(),
            true,
        );
        p.text(
            bx(20, center + 22, self.w - 40, 28),
            b,
            14,
            false,
            self.colors.muted,
            true,
        );
    }
    pub(super) fn pager(&mut self, p: &mut Canvas, n: usize) {
        if n <= self.rows() {
            return;
        }
        let x = self.w / 2;
        let y = self.h - 47;
        self.icon_button(
            p,
            bx(x - 102, y, 36, 35),
            "back",
            Action::Scroll(-(self.rows() as i32)),
            false,
        );
        p.text(
            bx(x - 60, y, 120, 35),
            &format!(
                "{}–{}  /  {n}",
                self.scroll + 1,
                (self.scroll + self.rows()).min(n)
            ),
            13,
            false,
            self.colors.muted,
            true,
        );
        self.icon_button(
            p,
            bx(x + 66, y, 36, 35),
            "forward",
            Action::Scroll(self.rows() as i32),
            false,
        );
    }
}
