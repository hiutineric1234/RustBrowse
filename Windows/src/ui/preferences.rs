mod command_list;
use super::*;
use crate::{
    model::Search,
    settings::{Section, Window},
};
impl App {
    pub(crate) fn preferences_ui(&mut self, win: &mut Window, dc: HDC) {
        let mut bounds = RECT::default();
        unsafe {
            let _ = GetClientRect(win.hwnd, &mut bounds);
        }
        if bounds.right < 1 || bounds.bottom < 1 {
            return;
        }
        let scale = win.scale();
        let (w, h) = (
            (bounds.right as f32 / scale).round() as i32,
            (bounds.bottom as f32 / scale).round() as i32,
        );
        let mut p = Canvas::new(dc, bounds.right, bounds.bottom, scale)
            .with_appearance(self.prefs.large_text, self.colors);
        std::mem::swap(&mut self.hits, &mut win.hits);
        std::mem::swap(&mut self.hover, &mut win.hover);
        self.hits.clear();
        let rail = 182;
        let sidebar = self.colors.or(
            if self.prefs.oled { 0x080e11 } else { 0x15232b },
            self.colors.rail,
        );
        p.fill(bx(0, 0, w + 2, h + 2), self.bg());
        let page = bx(rail, 0, w - rail, h);
        if !p.artwork(&self.glass, Art::Settings, page, self.bg()) {
            p.backdrop(page, rail + (w - rail) / 2, h * 2 / 5);
        }
        p.fill(bx(0, 0, rail, h + 2), sidebar);
        p.fill(bx(rail, 0, 1, h + 2), self.colors.border);
        p.logo(34, 36, 13, sidebar, self.colors.accent);
        p.text(bx(59, 13, 112, 46), "Settings", 21, true, self.fg(), false);
        for (index, section) in Section::ALL.into_iter().enumerate() {
            let (name, icon) = section.label();
            let r = bx(11, 76 + index as i32 * 45, rail - 22, 39);
            let hot = self.target(r, Action::Configure(section));
            let active = section == win.section
                || section == Section::Appearance && win.section == Section::TabFont
                || section == Section::Shortcuts && win.section == Section::Reset
                || section == Section::Play && win.section == Section::AfkTimer;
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
            let ink = if active {
                self.colors.on_selection
            } else {
                self.colors.muted_or(0xb8c6c7)
            };
            p.icon(icon, r.x + 20, r.cy(), ink);
            p.text(
                bx(r.x + 40, r.y, r.w - 43, r.h),
                name,
                14,
                active,
                ink,
                false,
            );
        }
        p.text(
            bx(24, h - 57, 146, 36),
            concat!("Sable   ", env!("CARGO_PKG_VERSION")),
            13,
            false,
            self.colors.muted,
            false,
        );
        let width = (w - rail - 56).min(760);
        let r = bx(rail + (w - rail - width) / 2, 0, width, h);
        p.text(
            bx(r.x, 15, width - 150, 43),
            win.section.label().0,
            23,
            true,
            self.fg(),
            false,
        );
        match win.section {
            Section::TabFont => self.tab_font_ui(&mut p, r),
            Section::Toolbar | Section::Shortcuts => self.preferences_list(&mut p, win, r),
            Section::AfkTimer => {
                self.timer_ui(&mut p, bx(r.x, 57, r.w, h - 67), win.play.timer, true);
            }
            Section::Reset => {
                p.text(
                    bx(r.x, 81, width, 44),
                    "This clears your custom bindings and restores the original keys.",
                    14,
                    false,
                    self.colors.muted,
                    false,
                );
                self.btn(
                    &mut p,
                    bx(r.x, 153, 120, 39),
                    "Cancel",
                    Action::Configure(Section::Shortcuts),
                    0,
                );
                self.btn(
                    &mut p,
                    bx(r.x + 131, 153, 154, 39),
                    "Restore defaults",
                    Action::Apply,
                    3,
                );
            }
            _ => self.preferences_rows(&mut p, win, r),
        }
        if let Some(message) = win.message.as_deref() {
            let note = bx(r.x, h - 50, r.w, 39);
            p.glass(note, 8, 0x272218);
            p.text(note.inner(6), message, 13, true, PEACH, true);
        }
        std::mem::swap(&mut self.hover, &mut win.hover);
        std::mem::swap(&mut self.hits, &mut win.hits);
    }
    fn tab_font_ui(&mut self, p: &mut Canvas, r: Area) {
        use crate::model::TabFont;
        self.btn(
            p,
            bx(r.x + r.w - 130, 17, 130, 36),
            "Done",
            Action::Configure(Section::Appearance),
            2,
        );
        p.text(
            bx(r.x, 58, r.w, 29),
            "Choose a style for tab titles and groups. Websites stay the same.",
            13,
            false,
            self.colors.muted,
            false,
        );
        let step = ((r.h - 110) / 3).min(131);
        for (i, (style, label)) in [
            (TabFont::Modern, "Modern"),
            (TabFont::Rounded, "Rounded"),
            (TabFont::Classic, "Classic"),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = bx(r.x, 98 + i as i32 * step, r.w, step - 10);
            let hot = self.target(rect, Action::SetTabFont(style));
            let on = style == self.prefs.tab_font;
            let bg = if on {
                self.colors.tab_selected(false)
            } else if hot {
                self.colors.hover
            } else {
                self.colors.card
            };
            if on {
                p.selected_tab(rect, bg, self.colors.accent);
            } else {
                p.lens(rect, 12, bg);
            }
            let cx = rect.x + 28;
            let cy = rect.cy();
            let fg = if on {
                self.colors.on_selected(self.fg())
            } else {
                self.fg()
            };
            let detail = if on {
                self.colors.tab_detail(bg)
            } else {
                self.colors.muted
            };
            let mark = if on {
                self.colors.on_selection
            } else {
                self.colors.muted
            };
            p.arc((cx, cy), 9, 0., 360., mark, 1.7);
            if on {
                p.circle(cx as f32, cy as f32, 5., mark);
            }
            p.text(
                bx(rect.x + 48, rect.y, 98, rect.h),
                label,
                14,
                true,
                fg,
                false,
            );
            p.fill(bx(rect.x + 151, cy - 25, 1, 50), self.colors.border);
            let line = |dy| bx(rect.x + 174, cy + dy, rect.w - 185, 24);
            p.tab_label(line(-34), "Weekend reading", style, 14, true, fg);
            p.tab_label(line(-10), "香港旅行筆記  ·  Day 3", style, 14, false, fg);
            p.tab_label(line(14), "example.org", style, 11, false, detail);
        }
    }
    fn preferences_rows(&mut self, p: &mut Canvas, win: &Window, r: Area) {
        use Action as A;
        use Panel as P;
        let (x, w) = (r.x, r.w);
        let mut y = 81;
        let on = |v| if v { "On" } else { "Off" };
        let status = self.windual.status.clone();
        let rows = match win.section {
            Section::General => {
                p.text(
                    bx(x, 61, w, 25),
                    "Search engine",
                    14,
                    true,
                    self.colors.muted,
                    false,
                );
                let size = (w - 18) / 4;
                for (i, search) in Search::ALL.into_iter().enumerate() {
                    let rect = bx(x + i as i32 * (size + 6), 94, size, 37);
                    let active = self.prefs.search == search;
                    self.btn(
                        p,
                        rect,
                        search.label(),
                        A::SetSearch(search),
                        if active { 2 } else { 0 },
                    );
                }
                y = 153;
                vec![
                    (
                        "Default browser",
                        "Choose Sable Canvas for HTTP and HTTPS in Windows.",
                        "Windows",
                        A::DefaultBrowser,
                    ),
                    (
                        "Browser engine",
                        "Choose defaults for all spaces.",
                        self.prefs.mode.label(),
                        A::Show(P::EngineDefaults),
                    ),
                    (
                        "Home shortcuts",
                        "Add, rename or reorder your favorite websites.",
                        "Manage",
                        A::Show(P::Sites),
                    ),
                ]
            }
            Section::Appearance => vec![
                (
                    "Follow Windual",
                    status.as_str(),
                    on(self.windual.follow),
                    A::ToggleWindual,
                ),
                (
                    "OLED mode",
                    if self.prefs.oled {
                        "Black backgrounds, no glass. Requests dark sites."
                    } else if self.colors.glass() {
                        "Liquid glass is on. Websites choose their colors."
                    } else {
                        "Glass is off in Windual or Windows."
                    },
                    on(self.prefs.oled),
                    A::ToggleOled,
                ),
                (
                    "Larger browser text",
                    "Enlarge labels without zooming websites.",
                    on(self.prefs.large_text),
                    A::ToggleTextSize,
                ),
                (
                    "Show tool names",
                    "Show text beside icons when space allows.",
                    on(self.prefs.tool_names),
                    A::ToggleToolNames,
                ),
                (
                    "Compact vertical tabs",
                    "Show icons in a narrow sidebar.",
                    on(self.prefs.compact_tabs),
                    A::ToggleRail,
                ),
                (
                    "Expand on hover",
                    "Preview compact tabs without resizing the page.",
                    on(self.prefs.hover_tabs),
                    A::TogglePeek,
                ),
            ],
            Section::Performance => vec![
                (
                    "Memory saver",
                    "Suspend eligible hidden tabs after 45 seconds.",
                    on(self.prefs.saver),
                    A::ToggleSaver,
                ),
                (
                    "Unload background tabs",
                    "Review before releasing inactive pages.",
                    "Review",
                    A::Unload,
                ),
                (
                    "Play window",
                    "CPU limit and standalone Play AFK preferences.",
                    "Play options",
                    A::Configure(Section::Play),
                ),
            ],
            Section::Play => vec![
                (
                    "CPU limit",
                    "Auto uses 75% active, 25% away and 10% in AFK or Pause.",
                    win.play.cpu.label(),
                    A::GameCpu,
                ),
                (
                    "Auto AFK",
                    "Standalone Play only. Reduce activity when away.",
                    win.play.trigger.name(),
                    A::AfkTrigger,
                ),
                (
                    "Mute in AFK",
                    "Standalone Play only. Mute audio when away.",
                    on(win.play.mute),
                    A::AfkSound,
                ),
                (
                    "Start full screen",
                    "Open standalone games full screen. Splits stay docked.",
                    on(win.play.fullscreen_on_start),
                    A::AutoFull,
                ),
                (
                    "Keep screen on",
                    "Prevent idle sleep while a Focus game is visible.",
                    on(win.play.keep_screen_on),
                    A::KeepScreenOn,
                ),
            ],
            Section::Data => vec![
                (
                    "Address suggestions",
                    "Show suggestions and remember recent visits on this PC.",
                    if self.suggestions.unreadable() {
                        "Unavailable"
                    } else {
                        on(self.suggestions.enabled())
                    },
                    A::Suggest(crate::state::suggest::Command::Toggle),
                ),
                (
                    "Popular sites",
                    if self.suggestions.enabled() {
                        "Suggest built-in sites like Facebook and X as you type."
                    } else {
                        "Turn on address suggestions to use built-in sites."
                    },
                    on(self.suggestions.popular()),
                    A::Suggest(crate::state::suggest::Command::TogglePopular),
                ),
                (
                    "Recent addresses",
                    "Clear recent visits. Keep imports and bookmarks.",
                    "Review",
                    A::Show(P::ClearVisits),
                ),
                (
                    "Import browser data",
                    "Copy bookmarks, links, history and saved groups.",
                    "Import",
                    A::Import,
                ),
                (
                    "Imported history",
                    "View links stored on this PC.",
                    "Open",
                    A::Archive(4),
                ),
                (
                    "Sync with phone",
                    "Pair to share bookmarks and chosen links.",
                    "Pair",
                    A::Sync,
                ),
                (
                    "Extensions",
                    "Manage installed Chromium extensions.",
                    "Manage",
                    A::Show(P::Extensions),
                ),
            ],
            _ => vec![],
        };
        if win.section == Section::Appearance {
            self.btn(
                p,
                bx(x + w - 255, 17, 116, 36),
                "Tab font",
                A::Configure(Section::TabFont),
                0,
            );
            self.btn(
                p,
                bx(x + w - 130, 17, 130, 36),
                "Toolbar",
                A::Configure(Section::Toolbar),
                0,
            );
        }
        if win.section == Section::Play {
            self.timer_button(p, bx(x + w - 139, 17, 139, 36));
        }
        let step = if win.section == Section::Data {
            ((r.h - 93) / rows.len() as i32).clamp(46, 80)
        } else if win.section == Section::Appearance {
            ((r.h - 93) / 6).clamp(58, 80)
        } else if win.section == Section::Play {
            ((r.h - 98) / 5).clamp(61, 81)
        } else {
            84
        };
        if win.section == Section::Play && r.h >= y + 5 * step + 44 {
            p.text(
                bx(x, y + 5 * step, w, 35),
                "AFK and its timer are available only in standalone Play.",
                13,
                false,
                self.colors.muted,
                false,
            );
        }
        for (title, desc, label, a) in rows {
            let rect = bx(x, y, w, (step - 6).min(72));
            let switch = win.section == Section::Appearance;
            let hovered = switch && self.target(rect, a.clone());
            p.lens(
                rect,
                12,
                if hovered {
                    self.colors.hover
                } else {
                    self.colors.card
                },
            );
            let compact = step < 54;
            p.text(
                bx(
                    x + 16,
                    rect.cy() - if compact { 13 } else { 26 },
                    w - 159,
                    25,
                ),
                title,
                15,
                true,
                self.fg(),
                false,
            );
            if !compact {
                p.text(
                    bx(x + 16, rect.cy() - 1, w - 154, 24),
                    desc,
                    13,
                    false,
                    self.colors.muted,
                    false,
                );
            }
            if a == A::Suggest(crate::state::suggest::Command::TogglePopular)
                && !self.suggestions.enabled()
            {
                p.text(
                    bx(x + w - 126, rect.y, 111, rect.h),
                    "Off",
                    14,
                    false,
                    self.colors.muted,
                    true,
                );
                y += step;
                continue;
            }
            if switch {
                let on = label == "On";
                let track = bx(x + w - 66, rect.cy() - 12, 46, 24);
                let ink = if on {
                    self.colors.accent
                } else {
                    self.colors.muted
                };
                p.text(
                    bx(track.x - 51, rect.y, 44, rect.h),
                    label,
                    14,
                    true,
                    ink,
                    true,
                );
                p.rounded(
                    track,
                    12,
                    if on {
                        self.colors.primary
                    } else {
                        self.colors.muted
                    },
                );
                if !on {
                    p.rounded(track.inner(1), 11, self.field());
                }
                p.circle(
                    (track.x + if on { 34 } else { 12 }) as f32,
                    track.cy() as f32,
                    8.,
                    if on {
                        self.colors.on_accent
                    } else {
                        self.colors.muted
                    },
                );
                y += step;
                continue;
            }
            let kind = if label == "On" { 2 } else { 0 };
            let button = if a == A::AfkTrigger { 134 } else { 111 };
            self.btn(
                p,
                bx(x + w - button - 15, rect.cy() - 19, button, 38),
                label,
                a,
                kind,
            );
            y += step;
        }
    }
}
