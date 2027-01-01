//! Pinned commands use the same slots as the address editor. Secondary
//! commands keep their full names in native hints and the categorized menu.
use super::*;
use crate::{state::bar::Bar, tools::Tool};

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
                if self.prefs.mode == Mode::Lite {
                    "Servo"
                } else if let Some(engine) = t.engine.or(t.engine_choice) {
                    engine.label()
                } else {
                    self.prefs.mode.label()
                }
            }
            _ => title,
        }
        .to_owned()
    }

    pub(super) fn tools_header(&mut self, p: &mut Canvas, bar: &Bar) {
        self.icon_button(
            p,
            bar.menu,
            "more",
            Action::Show(Panel::Tools),
            self.panel.tool_menu(),
        );
        for (tool, r) in &bar.pins {
            let (title, icon, _, action) = tool.command(self);
            let named = r.w > 40;
            let on = match &action {
                Action::Bitwarden => self.panel.bitwarden() && self.extensions.selected.is_none(),
                Action::ToggleOled => self.prefs.oled,
                Action::ToggleSaver => self.prefs.saver,
                Action::Show(panel) => &self.panel == panel,
                Action::OpenExtension(id) => self.extensions.selected.as_ref() == Some(id),
                _ => false,
            };
            let hot = self.target(*r, action);
            let primary = *tool == Tool::Play || *tool == Tool::Incognito && self.private;
            if hot || on {
                p.rounded(
                    *r,
                    8,
                    if hot {
                        self.colors.hover
                    } else {
                        self.colors.selected
                    },
                );
            }
            let ink = if on && !hot {
                self.colors.on_selection
            } else if primary || hot {
                self.fg()
            } else {
                self.colors.muted
            };
            let center = if named { r.x + 18 } else { r.mid() };
            let engine = *tool == Tool::Engines && named;
            if engine {
                let dot = match self.current().engine {
                    Some(Engine::Chromium) => self.colors.secondary_or(0xa5cdff),
                    Some(Engine::Servo) => self.colors.accent,
                    None => self.colors.muted,
                };
                p.circle((r.x + 11) as f32, r.cy() as f32, 3.5, dot);
                p.icon("down", r.x + r.w - 12, r.cy(), ink);
            } else if matches!(tool, Tool::Extension(_)) {
                let badge = bx(center - 12, r.cy() - 12, 24, 24);
                p.rounded(badge, 6, self.field());
                p.text(
                    badge,
                    &title
                        .chars()
                        .next()
                        .unwrap_or('•')
                        .to_uppercase()
                        .to_string(),
                    13,
                    true,
                    ink,
                    true,
                );
            } else {
                p.icon(icon, center, r.cy(), ink);
            }
            if named {
                let left = if engine { 24 } else { 34 };
                let label = self.tool_label(tool, &title);
                p.control_label(
                    bx(
                        r.x + left,
                        r.y,
                        r.w - left - if engine { 22 } else { 4 },
                        r.h,
                    ),
                    &label,
                    13,
                    primary,
                    ink,
                );
            }
        }
    }
}
