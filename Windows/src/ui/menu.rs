use super::*;
use crate::tools::Tool;

impl App {
    fn description(&self, tool: &Tool, private: bool) -> (&'static str, u32) {
        use Tool::*;
        match tool {
            Incognito if private => ("Close all private tabs", 0xd5c1ff),
            Incognito => ("Browse without adding to this session", 0xd5c1ff),
            TabsMenu if private => (
                "Search private tabs and change the sidebar",
                self.colors.accent,
            ),
            TabsMenu => (
                "Find and reopen tabs, groups and split view",
                self.colors.accent,
            ),
            PlaybackMenu if private => ("Music player and video volume", 0xd1bcff),
            PlaybackMenu => ("Games, CPU and RAM, volume and music", 0xd1bcff),
            ViewMenu if private => ("Full screen, borderless and OLED", 0x9ecdff),
            ViewMenu => ("Full screen, borderless, OLED and engines", 0x9ecdff),
            LibraryMenu => ("Bookmarks, import, history and phone sync", 0xffcc97),
            Folder => ("Bitwarden and other extensions", 0x97dcef),
            Preferences => ("Search, appearance, toolbar and shortcuts", 0xd4dedf),
            Search => ("Choose a search engine for this window", self.colors.accent),
            Saver => ("Suspend idle tabs in this window", 0xbbdf9a),
            _ => ("", self.colors.muted),
        }
    }
    pub(super) fn tools_menu(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let folder = self.panel == Panel::Addons;
        let header = match self.panel {
            Panel::Category(menu) => menu.label(),
            Panel::Addons => "Extensions",
            _ if self.private => "Incognito",
            _ => "Menu",
        };
        let sub = folder || matches!(self.panel, Panel::Category(_));
        let x = if sub {
            self.icon_button(
                p,
                bx(8, 6, 33, 33),
                "back",
                Action::Show(Panel::Tools),
                false,
            );
            47
        } else {
            18
        };
        p.text(
            bx(x, 4, w - x - 140, 39),
            header,
            18,
            true,
            self.fg(),
            false,
        );
        if !self.private && sub {
            p.text(
                bx(w - 166, 6, 114, 36),
                "Pin to toolbar",
                12,
                false,
                self.colors.muted,
                true,
            );
        }
        p.fill(bx(12, 46, w - 24, 1), self.colors.border);
        let items = self.menu_tools();
        let rows = self.menu_rows();
        let count = items.len();
        self.scroll = self.scroll.min(count.saturating_sub(rows));
        let step = self.menu_step();
        for (n, tool) in items.iter().skip(self.scroll).take(rows).enumerate() {
            let y = 53 + n as i32 * step;
            let (title, icon, hint, action) = tool.command(self);
            let can_pin = sub && !self.private && tool.pinnable(self);
            let r = bx(9, y, if can_pin { w - 63 } else { w - 18 }, step - 3);
            let hot = self.target(r, action);
            if hot {
                p.glass(r, 8, self.colors.hover);
            }
            if !sub {
                let (desc, ink) = self.description(tool, self.private);
                let ink = self.colors.or(
                    ink,
                    if matches!(tool, Tool::Incognito | Tool::PlaybackMenu | Tool::Folder) {
                        self.colors.secondary
                    } else {
                        self.colors.accent
                    },
                );
                let tile = bx(r.x + 7, r.cy() - 18, 36, 36);
                p.rounded(
                    tile,
                    10,
                    crate::paint::mix(self.colors.surface_or(0x0d151c), ink, 36),
                );
                p.icon(icon, tile.mid(), tile.cy(), ink);
                p.text(
                    bx(r.x + 56, r.cy() - 23, r.w - 89, 24),
                    &title,
                    15,
                    true,
                    self.fg(),
                    false,
                );
                p.text(
                    bx(r.x + 56, r.cy() + 1, r.w - 77, 21),
                    desc,
                    12,
                    false,
                    self.colors.muted,
                    false,
                );
                if matches!(
                    tool,
                    Tool::Folder
                        | Tool::TabsMenu
                        | Tool::PlaybackMenu
                        | Tool::ViewMenu
                        | Tool::LibraryMenu
                        | Tool::Preferences
                ) {
                    p.icon("next", r.x + r.w - 16, r.cy(), self.colors.muted);
                }
            } else {
                p.icon(
                    icon,
                    r.x + 20,
                    r.cy(),
                    if *tool == Tool::Bitwarden {
                        self.colors.secondary_or(0xa5cdff)
                    } else if hot {
                        self.colors.accent
                    } else {
                        self.colors.muted
                    },
                );
                let suffix = if hint.is_empty() { 8 } else { 117 };
                p.text(
                    bx(r.x + 43, y, r.w - 43 - suffix, r.h),
                    &title,
                    14,
                    true,
                    self.fg(),
                    false,
                );
                if !hint.is_empty() {
                    p.text(
                        bx(r.x + r.w - suffix, y, suffix - 3, r.h),
                        &hint,
                        12,
                        false,
                        self.colors.muted,
                        true,
                    );
                }
            }
            if can_pin {
                let pin = bx(w - 46, r.cy() - 17, 34, 34);
                let pinned = self.prefs.pinned.contains(tool);
                let hover = self.target(pin, Action::Pin(tool.clone()));
                if hover || pinned {
                    p.glass(
                        pin,
                        8,
                        if hover {
                            self.colors.hover
                        } else {
                            self.colors.selected
                        },
                    );
                }
                p.icon(
                    "pin",
                    pin.mid(),
                    pin.cy(),
                    if pinned {
                        self.colors.accent
                    } else if hover {
                        self.fg()
                    } else {
                        self.colors.quiet
                    },
                );
            }
        }
        let y = h - 39;
        p.fill(bx(12, y - 5, w - 24, 1), self.colors.border);
        if count > rows {
            self.icon_button(
                p,
                bx(13, y, 35, 32),
                "up",
                Action::Scroll(-(rows as i32)),
                false,
            );
            self.icon_button(
                p,
                bx(w - 48, y, 35, 32),
                "down",
                Action::Scroll(rows as i32),
                false,
            );
            p.text(
                bx(53, y, w - 106, 32),
                &format!(
                    "{}–{} of {count}    ·    Scroll for more",
                    self.scroll + 1,
                    (self.scroll + rows).min(count)
                ),
                12,
                false,
                self.colors.muted,
                true,
            );
        } else {
            p.text(
                bx(15, y, w - 30, 32),
                if self.private {
                    "Private window"
                } else if !sub {
                    "Open a category to pin a tool."
                } else if folder {
                    "Regular Chromium profile"
                } else {
                    "Select a pin to add or remove a toolbar button."
                },
                12,
                false,
                self.colors.muted,
                true,
            );
        }
    }
}
