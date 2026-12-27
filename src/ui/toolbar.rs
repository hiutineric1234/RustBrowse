//! Keep the same actions at every width. Reserve a hit area for each pin
//! before spending spare space on labels, measured in the actual UI font.
use super::*;
use crate::tools::Tool;

const ICON: i32 = 38;
const GAP: i32 = 5;
const LEFT: i32 = 265; // Groups, rail toggle and minimum-width tab search.

struct Pin {
    tool: Tool,
    title: String,
    label: String,
    icon: &'static str,
    action: Action,
    width: i32,
    desired: i32,
}

fn fit(labels: bool, available: i32, items: &mut [Pin]) {
    let mut spare = available - items.len() as i32 * (ICON + GAP);
    // Preserve named Play and engine controls first. Remaining labels
    // collapse from the end in a consistent order as the window narrows.
    for primary in [true, false] {
        for item in &mut *items {
            let prominent = matches!(item.tool, Tool::Play | Tool::Engines | Tool::Incognito);
            if prominent != primary || (!prominent && !labels) {
                continue;
            }
            let cost = item.desired - ICON;
            if cost <= spare {
                item.width = item.desired;
                spare -= cost;
            }
        }
    }
}

impl App {
    fn tool_label(&self, tool: &Tool, title: &str) -> String {
        use Tool::*;
        match tool {
            Play => "Play",
            Isolated => "Play left",
            TabPlay => "In-tab Play",
            Volume => "Volume",
            Music => "Music",
            GameUsage => "Game usage",
            Reopen => "Reopen",
            Oled => "OLED",
            Saver => "Memory",
            Sync => "Sync",
            Compact => "Tabs",
            Full => "Full screen",
            Borderless => "Borderless",
            Incognito if self.private => "End",
            Incognito => "Incognito",
            Engines => {
                let t = self.current();
                return match (t.engine_choice, t.engine, self.prefs.mode) {
                    (_, _, Mode::Lite) => "Servo".into(),
                    (None, Some(live), Mode::Auto) => format!("Auto · {}", live.label()),
                    (Some(_), Some(live), _) => live.label().into(),
                    (Some(choice), _, _) => choice.label().into(),
                    _ => format!("Engine · {}", self.prefs.mode.label()),
                };
            }
            _ => title,
        }
        .to_string()
    }

    pub(super) fn tools_header(&mut self, p: &mut Canvas) {
        let labels = self.prefs.tool_names;
        let menu_width = if labels {
            p.measure("Menu", 14, true) + 45
        } else {
            ICON
        };
        let mut x = self.w - 10 - menu_width;
        let menu = bx(x, 6, menu_width, 36);
        let hot = self.target(menu, Action::Show(Panel::Tools));
        if hot || self.panel.tool_menu() || labels {
            p.glass(
                menu,
                10,
                if hot {
                    HOT
                } else if self.panel.tool_menu() {
                    TINT
                } else {
                    self.field()
                },
            );
        }
        p.icon("more", menu.x + 19, menu.cy(), self.fg());
        if labels {
            p.text(
                bx(menu.x + 34, menu.y, menu.w - 36, menu.h),
                "Menu",
                14,
                true,
                self.fg(),
                false,
            );
        }
        x -= GAP;
        let pins = if self.private {
            &[Tool::Music, Tool::Volume, Tool::Incognito][..]
        } else {
            self.prefs.pinned.as_slice()
        };
        let capacity = ((x - LEFT) / (ICON + GAP)).max(0) as usize;
        let mut items: Vec<_> = pins
            .iter()
            .skip(pins.len().saturating_sub(capacity))
            .map(|tool| {
                let (title, icon, _, action) = tool.command(self);
                let label = self.tool_label(tool, &title);
                let desired = (p.measure(&label, 14, true)
                    + if *tool == Tool::Engines { 50 } else { 46 })
                .clamp(70, 202);
                Pin {
                    tool: tool.clone(),
                    title,
                    label,
                    icon,
                    action,
                    width: ICON,
                    desired,
                }
            })
            .collect();
        fit(labels, x - LEFT, &mut items);
        let mut tip = None;
        for item in items.into_iter().rev() {
            let Pin {
                tool,
                title,
                label,
                icon,
                action,
                width,
                ..
            } = item;
            x -= width;
            let r = bx(x, 6, width, 36);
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
            let primary = tool == Tool::Play;
            let engine = tool == Tool::Engines && width > ICON;
            let private = tool == Tool::Incognito && self.private;
            if primary || private {
                p.glass(r, 11, if hot { 0x51416f } else { 0x33294f });
            } else if hot || on || engine {
                p.glass(
                    r,
                    10,
                    if hot {
                        HOT
                    } else if on {
                        TINT
                    } else {
                        self.field()
                    },
                );
            }
            let color = if primary || private {
                0xe3d6ff
            } else if hot || on {
                MINT
            } else if tool == Tool::Bitwarden {
                0xa5cdff
            } else {
                0xcbdbdf
            };
            if engine {
                let ink = match self.current().engine {
                    Some(Engine::Chromium) => 0xa5cdff,
                    Some(Engine::Servo) => MINT,
                    None => PEACH,
                };
                p.circle((r.x + 14) as f32, r.cy() as f32, 4., ink);
                p.text(
                    bx(r.x + 26, r.y, r.w - 48, r.h),
                    &label,
                    14,
                    true,
                    self.fg(),
                    false,
                );
                p.icon("down", r.x + r.w - 14, r.cy(), SOFT);
            } else {
                if matches!(tool, Tool::Extension(_)) {
                    let badge = bx(r.x + 5, r.y + 4, 28, 28);
                    p.glass(badge, 8, self.field());
                    p.text(
                        badge,
                        &title
                            .chars()
                            .next()
                            .unwrap_or('•')
                            .to_uppercase()
                            .to_string(),
                        14,
                        true,
                        color,
                        true,
                    );
                } else {
                    p.icon(icon, r.x + 19, r.cy(), color);
                }
                if width > ICON {
                    p.text(
                        bx(r.x + 36, r.y, r.w - 38, r.h),
                        &label,
                        14,
                        true,
                        if on || primary || private {
                            color
                        } else {
                            self.fg()
                        },
                        false,
                    );
                }
            }
            x -= GAP;
        }
        self.rail_header(p, x, tip.as_deref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn narrow_windows_keep_every_hit_area_before_expanding_labels() {
        for available in (5 * (ICON + GAP)..900).step_by(9) {
            let mut pins: Vec<_> = Tool::defaults()
                .into_iter()
                .map(|tool| Pin {
                    tool,
                    title: String::new(),
                    label: String::new(),
                    icon: "",
                    action: Action::Home,
                    width: ICON,
                    desired: 124,
                })
                .collect();
            fit(true, available, &mut pins);
            assert!(pins.iter().all(|p| p.width >= ICON));
            assert!(pins.iter().map(|p| p.width + GAP).sum::<i32>() <= available);
            if available >= 5 * (124 + GAP) {
                assert!(pins.iter().all(|p| p.width == 124));
            }
        }
    }
}
