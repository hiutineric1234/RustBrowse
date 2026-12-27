use super::*;
use crate::{
    commands::COMMANDS,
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
            .with_text_size(self.prefs.large_text);
        std::mem::swap(&mut self.hits, &mut win.hits);
        std::mem::swap(&mut self.hover, &mut win.hover);
        self.hits.clear();
        let rail = 182;
        let sidebar = if self.prefs.oled { 0x080e11 } else { 0x15232b };
        p.fill(bx(0, 0, w + 2, h + 2), self.bg());
        p.fill(bx(0, 0, rail, h + 2), sidebar);
        p.fill(bx(rail, 0, 1, h + 2), STROKE);
        p.logo(34, 36, 13, sidebar, MINT);
        p.text(bx(59, 13, 112, 46), "Settings", 21, true, self.fg(), false);
        for (index, section) in Section::ALL.into_iter().enumerate() {
            let (name, icon) = section.label();
            let r = bx(11, 76 + index as i32 * 45, rail - 22, 39);
            let hot = self.target(r, Action::Configure(section));
            let active = section == win.section
                || section == Section::Shortcuts && win.section == Section::Reset
                || section == Section::Play && win.section == Section::AfkTimer;
            if active || hot {
                p.glass(r, 10, if active { TINT } else { HOT });
            }
            let ink = if active { MINT } else { 0xb8c6c7 };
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
            SOFT,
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
                    SOFT,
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
    fn preferences_rows(&mut self, p: &mut Canvas, win: &Window, r: Area) {
        use Action as A;
        use Panel as P;
        let (x, w) = (r.x, r.w);
        let mut y = 81;
        let on = |v| if v { "On" } else { "Off" };
        let rows = match win.section {
            Section::General => {
                p.text(bx(x, 61, w, 25), "Search engine", 14, true, SOFT, false);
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
                        "Choose Sable for HTTP and HTTPS in Windows.",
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
                    "OLED mode",
                    "Use black surfaces in Sable and request dark websites.",
                    on(self.prefs.oled),
                    A::ToggleOled,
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
                (
                    "Toolbar",
                    "Choose which tools stay beside the address bar.",
                    "Customize",
                    A::Configure(Section::Toolbar),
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
                    "Set the CPU limit and AFK behavior inside Play.",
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
                    "Reduce activity when you leave the game.",
                    win.play.trigger.name(),
                    A::AfkTrigger,
                ),
                (
                    "Mute in AFK",
                    "Keep the game silent while away.",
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
        if win.section == Section::Play {
            self.timer_button(p, bx(x + w - 139, 17, 139, 36));
        }
        let step = if win.section == Section::Appearance {
            ((r.h - 93) / 6).clamp(58, 80)
        } else if win.section == Section::Play {
            ((r.h - 98) / 5).clamp(61, 81)
        } else {
            84
        };
        if win.section == Section::Play && r.h >= y + 5 * step + 44 {
            p.text(
                bx(x, y + 5 * step, w, 35),
                "Applies to the separate Play window, including Play in a split.",
                13,
                false,
                SOFT,
                false,
            );
        }
        for (title, desc, label, a) in rows {
            let rect = bx(x, y, w, (step - 6).min(72));
            p.glass(rect, 12, CARD);
            p.text(
                bx(x + 16, rect.cy() - 26, w - 159, 25),
                title,
                15,
                true,
                self.fg(),
                false,
            );
            p.text(
                bx(x + 16, rect.cy() - 1, w - 154, 24),
                desc,
                13,
                false,
                SOFT,
                false,
            );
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
    fn preferences_list(&mut self, p: &mut Canvas, win: &mut Window, r: Area) {
        let keys = win.section == Section::Shortcuts;
        let (x, w) = (r.x, r.w);
        if keys {
            self.btn(
                p,
                bx(x + w - 151, 17, 151, 36),
                "Restore defaults",
                Action::Configure(Section::Reset),
                0,
            );
        }
        let help = if win.capture.is_some() {
            "Press the new keys. Esc cancels. Backspace or Delete clears."
        } else if keys {
            "Choose a command and press a shortcut. Unassigned commands stay clickable."
        } else {
            "Pin your favorites. Other commands stay available in the menu and Settings."
        };
        p.text(
            bx(x, 54, w, 31),
            help,
            13,
            false,
            if win.capture.is_some() { MINT } else { SOFT },
            false,
        );
        let commands = COMMANDS
            .iter()
            .enumerate()
            .filter(|(_, cmd)| keys || cmd.tool.pinnable(self))
            .collect::<Vec<_>>();
        let n = commands.len();
        let count = ((r.h - 151) / 49).max(1) as usize;
        if let Some(index) = win.capture.filter(|_| keys) {
            win.scroll = win.scroll.min(index).max((index + 1).saturating_sub(count));
        }
        win.scroll = win.scroll.min(n.saturating_sub(count));
        for (row, &(i, cmd)) in commands.iter().skip(win.scroll).take(count).enumerate() {
            let rect = bx(x, 94 + row as i32 * 49, w, 44);
            let active = win.capture == Some(i);
            let action = if keys {
                Action::Bind(i)
            } else {
                Action::Pin(cmd.tool.clone())
            };
            let hot = self.target(rect, action);
            p.glass(
                rect,
                9,
                if hot {
                    HOT
                } else if active {
                    TINT
                } else {
                    CARD
                },
            );
            let reset = keys && self.prefs.keys.contains_key(cmd.id);
            let size = if keys { 176 } else { 92 };
            let field = bx(
                x + w - size - if reset { 85 } else { 10 },
                rect.y + 6,
                size,
                32,
            );
            p.text(
                bx(x + 15, rect.y, field.x - x - 25, rect.h),
                cmd.title,
                14,
                false,
                self.fg(),
                false,
            );
            let pinned = self.prefs.pinned.contains(&cmd.tool);
            let label = if !keys {
                if pinned {
                    "Pinned".to_owned()
                } else {
                    "Pin".to_owned()
                }
            } else if active {
                "Press keys…".into()
            } else {
                self.prefs
                    .binding(cmd)
                    .map(|k| k.label())
                    .unwrap_or_else(|| "Click to set".into())
            };
            let on = if keys {
                active || self.prefs.binding(cmd).is_some()
            } else {
                pinned
            };
            p.glass(field, 8, if on { TINT } else { self.field() });
            p.text(field, &label, 13, true, if on { MINT } else { SOFT }, true);
            if reset {
                self.btn(
                    p,
                    bx(x + w - 78, rect.y + 6, 69, 32),
                    "Reset",
                    Action::DefaultKey(i),
                    0,
                );
            }
        }
        if n > count {
            self.icon_button(
                p,
                bx(x, r.h - 49, 37, 35),
                "up",
                Action::Scroll(-(count as i32)),
                false,
            );
            self.icon_button(
                p,
                bx(x + w - 37, r.h - 49, 37, 35),
                "down",
                Action::Scroll(count as i32),
                false,
            );
            p.text(
                bx(x + 44, r.h - 49, w - 88, 35),
                &format!(
                    "{}–{} of {n}     ·     Scroll for more",
                    win.scroll + 1,
                    (win.scroll + count).min(n)
                ),
                13,
                false,
                SOFT,
                true,
            );
        }
    }
}
