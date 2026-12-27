use super::*;
use crate::tools::Tool;

impl App {
    pub(super) fn tools_header(&mut self, p: &mut Canvas) {
        let mut x = self.w - 58;
        self.icon_button(
            p,
            bx(self.w - 48, 7, 36, 34),
            "more",
            Action::Show(Panel::Tools),
            self.panel.tool_menu(),
        );
        let pins = if self.private {
            vec![Tool::Music, Tool::Volume, Tool::Incognito]
        } else {
            self.prefs.pinned.clone()
        };
        let compact = x - 248 < pins.len() as i32 * 42 + 127;
        let mut tip = None;
        for tool in pins.iter().rev() {
            let size = match tool {
                Tool::Play if !compact => 80,
                Tool::Engines if !compact => 126,
                Tool::Incognito if self.private => 72,
                _ => 36,
            };
            if x - size < 190 {
                break;
            }
            x -= size;
            let r = bx(x, 8, size, 32);
            let (title, icon, _, action) = tool.command(self);
            let hot = self.target(r, action.clone());
            if hot {
                tip = Some(title.clone());
            }
            let on = match &action {
                Action::Bitwarden => {
                    matches!(
                        self.panel,
                        Panel::Vault | Panel::Bitwarden | Panel::DownloadBitwarden
                    ) && self.extension_selected.is_none()
                }
                Action::ToggleOled => self.prefs.oled,
                Action::ToggleSaver => self.prefs.saver,
                Action::Show(panel) => &self.panel == panel,
                Action::OpenExtension(id) => self.extension_selected.as_ref() == Some(id),
                _ => false,
            };
            match tool {
                Tool::Play if !compact => {
                    p.glass(r, 10, if hot { 0x403956 } else { 0x25203c });
                    p.icon(icon, r.x + 18, r.cy(), 0xd0c6ff);
                    p.text(bx(r.x + 36, r.y, 43, 32), "Play", 13, true, 0xe4deff, false);
                }
                Tool::Engines if !compact => {
                    let name = if self.prefs.mode == Mode::Lite {
                        "Servo · Off"
                    } else if let Some(engine) = self.current().engine_choice {
                        match engine {
                            Engine::Chromium => "Chromium",
                            Engine::Servo if self.current().engine == Some(Engine::Chromium) => {
                                "Fallback"
                            }
                            Engine::Servo => "Servo · Tab",
                        }
                    } else {
                        self.prefs.mode.label()
                    };
                    p.glass(r, 10, if hot || on { HOT } else { self.field() });
                    let color = match self.prefs.mode {
                        Mode::Lite => MINT,
                        Mode::Auto => PEACH,
                        Mode::Chromium => 0x94b1ed,
                    };
                    p.circle((r.x + 15) as f32, 24., 3.5, color);
                    p.text(bx(r.x + 26, 8, 79, 32), name, 13, true, self.fg(), false);
                    p.icon("down", r.x + 110, r.cy(), SOFT);
                }
                Tool::Incognito if self.private => {
                    p.glass(r, 10, if hot { HOT } else { 0x332946 });
                    p.text(r, "End", 14, true, 0xe1d6ff, true);
                }
                _ => {
                    if hot || on {
                        p.glass(r, 10, if hot { HOT } else { TINT });
                    }
                    let color = if hot || on {
                        MINT
                    } else if *tool == Tool::Bitwarden {
                        0xa8c7fa
                    } else {
                        0xbacac8
                    };
                    if matches!(tool, Tool::Extension(_)) {
                        p.glass(r.inner(1), 9, self.field());
                        let name = title
                            .chars()
                            .next()
                            .unwrap_or('•')
                            .to_uppercase()
                            .to_string();
                        p.text(r, &name, 14, true, color, true);
                    } else {
                        p.icon(icon, r.mid(), r.cy(), color);
                    }
                }
            }
            x -= 6;
        }
        self.rail_header(p, x, tip.as_deref());
    }

    pub(super) fn tools_menu(&mut self, p: &mut Canvas, w: i32, h: i32) {
        let folder = self.panel == Panel::Addons;
        let header = match self.panel {
            Panel::Category(menu) => menu.label(),
            Panel::Addons => "Extensions",
            _ if self.private => "Incognito",
            _ => "Tools",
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
                SOFT,
                true,
            );
        }
        p.fill(bx(12, 46, w - 24, 1), STROKE);
        let items = self.menu_tools();
        let rows = self.menu_rows();
        let count = items.len();
        self.scroll = self.scroll.min(count.saturating_sub(rows));
        for (n, tool) in items.iter().skip(self.scroll).take(rows).enumerate() {
            let y = 53 + n as i32 * 37;
            let (title, icon, hint, action) = tool.command(self);
            let can_pin = sub && !self.private && tool.pinnable(self);
            let r = bx(9, y, if can_pin { w - 63 } else { w - 18 }, 34);
            let hot = self.target(r, action);
            if hot {
                p.glass(r, 8, HOT);
            }
            p.icon(
                icon,
                r.x + 18,
                r.cy(),
                if *tool == Tool::Bitwarden {
                    0xa8c7fa
                } else if hot {
                    MINT
                } else {
                    0xa5b9b8
                },
            );
            let suffix = if hint.is_empty() { 8 } else { 100 };
            p.text(
                bx(r.x + 39, y, r.w - 39 - suffix, r.h),
                &title,
                14,
                false,
                self.fg(),
                false,
            );
            if matches!(
                tool,
                Tool::Folder
                    | Tool::TabsMenu
                    | Tool::PlaybackMenu
                    | Tool::ViewMenu
                    | Tool::LibraryMenu
            ) {
                p.icon("forward", r.x + r.w - 17, r.cy(), SOFT);
            } else if !hint.is_empty() {
                p.text(bx(r.x + r.w - 98, y, 95, r.h), &hint, 12, false, SOFT, true);
            }
            if can_pin {
                let pin = bx(w - 45, y + 1, 32, 32);
                let pinned = self.prefs.pinned.contains(tool);
                let hover = self.target(pin, Action::Pin(tool.clone()));
                if hover || pinned {
                    p.glass(pin, 8, if hover { HOT } else { TINT });
                }
                p.icon(
                    "pin",
                    pin.mid(),
                    pin.cy(),
                    if pinned {
                        MINT
                    } else if hover {
                        self.fg()
                    } else {
                        SUB
                    },
                );
            }
        }
        let y = h - 39;
        p.fill(bx(12, y - 5, w - 24, 1), STROKE);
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
                SOFT,
                true,
            );
        } else {
            p.text(
                bx(15, y, w - 30, 32),
                if self.private {
                    "Private window"
                } else if !sub {
                    "Open a category to pin tools to the toolbar."
                } else if folder {
                    "Regular Chromium profile"
                } else {
                    "Select a pin to show a tool on the toolbar."
                },
                12,
                false,
                SOFT,
                true,
            );
        }
    }
}
