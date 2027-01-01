use crate::{model::Mode, Action, App, Panel};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Eq, PartialEq)]
pub struct ExtensionAction {
    pub label: String,
    pub path: String,
}
impl ExtensionAction {
    pub fn manifest(folder: &std::path::Path) -> Option<String> {
        let p = folder.join("manifest.json");
        if std::fs::metadata(&p).ok()?.len() > 1024 * 1024 {
            return None;
        }
        let m: serde_json::Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        let path = m
            .get("action")
            .or_else(|| m.get("browser_action"))?
            .get("default_popup")?
            .as_str()?;
        Self::valid_path(path).then(|| path.trim_start_matches('/').to_owned())
    }
    // The current extension can change its own route, but cannot turn this
    // controller into a tab or a popup for a different extension.
    pub fn allows(document: &str, target: &str) -> bool {
        target.split(['?', '#']).next() == Some(document)
    }
    fn valid_path(path: &str) -> bool {
        path.len() < 512
            && (path.ends_with(".html") || path.ends_with(".htm"))
            && !path.starts_with("//")
            && path.trim_start_matches('/').split('/').all(|s| {
                !matches!(s, "" | "." | "..")
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
            })
    }
    pub fn url(&self, id: &str) -> Option<String> {
        if id.len() != 32 || !id.bytes().all(|c| matches!(c, b'a'..=b'p')) {
            return None;
        }
        Self::valid_path(&self.path).then(|| {
            format!(
                "chrome-extension://{id}/{}",
                self.path.trim_start_matches('/')
            )
        })
    }
}
pub use crate::commands::Tool;
use crate::commands::{Menu, COMMANDS};

impl Tool {
    pub fn command(&self, a: &App) -> (String, &'static str, String, Action) {
        use Tool::*;
        if let Extension(id) = self {
            let installed = a.extensions.installed.iter().find(|e| &e.id == id);
            let popup = a.prefs.extension_actions.get(id);
            let name = installed
                .map(|e| &e.name)
                .or_else(|| popup.map(|entry| &entry.label))
                .cloned()
                .unwrap_or_else(|| "Extension".into());
            let enabled = installed.is_none_or(|e| e.enabled);
            let (hint, action) = match (enabled, popup) {
                (true, Some(_)) => ("", Action::OpenExtension(id.clone())),
                (true, None) => ("Manage", Action::Show(Panel::Extensions)),
                (false, _) => ("Disabled", Action::Show(Panel::Extensions)),
            };
            return (name, "puzzle", hint.into(), action);
        }
        if *self == Incognito && a.private {
            return (
                "End Incognito".into(),
                "close",
                "".into(),
                Action::EndPrivate,
            );
        }
        let cmd = self.spec().expect("each built-in has a descriptor");
        if matches!(self, Reopen | FindTabs) {
            let key = a
                .prefs
                .binding(cmd)
                .map(|k| k.label().replace(" + ", "+"))
                .unwrap_or_default();
            let title = if *self == Reopen {
                a.reopen_label()
            } else {
                cmd.title
            };
            return (title.into(), cmd.icon, key, cmd.action.clone());
        }
        let hint = match self {
            Engines => a.prefs.mode.label(),
            TabsMenu => a.current_space().name.as_str(),
            Music if a.music.playing() => "Playing",
            Bitwarden if a.prefs.bitwarden_id.is_none() => "Set up",
            Search => a.prefs.search.label(),
            Sites => "Edit sites",
            Compact if a.prefs.compact_tabs => "Compact",
            Compact => "Expanded",
            Oled if a.prefs.oled => "On",
            Saver if a.prefs.saver => "On · 45s",
            Oled | Saver => "Off",
            Unload => "Keep links",
            Play | Isolated => "Separate login",
            TabPlay => "Keep sign-in",
            GameUsage => "CPU & RAM",
            _ => "",
        };
        (cmd.title.into(), cmd.icon, hint.into(), cmd.action.clone())
    }
    pub fn pinnable(&self, a: &App) -> bool {
        match self {
            Self::Extension(id) => a.prefs.extension_actions.contains_key(id),
            Self::Unpacked => false,
            _ => self.spec().is_some_and(|cmd| cmd.menu != Menu::Shortcut),
        }
    }
}

impl App {
    pub fn menu_tools(&self) -> Vec<Tool> {
        let menu = match self.panel {
            Panel::Category(m) => m,
            Panel::Addons => Menu::Extensions,
            _ => Menu::Main,
        };
        let mut tools = Vec::new();
        for cmd in COMMANDS {
            if cmd.menu != menu || (self.private && !cmd.action.in_private()) {
                continue;
            }
            // A private window only offers commands that leave the normal profile alone.
            if self.private && matches!(cmd.tool, Tool::LibraryMenu) {
                continue;
            }
            if cmd.tool == Tool::Unpacked {
                if self.prefs.mode == Mode::Lite {
                    continue;
                }
                tools.extend(
                    self.extensions
                        .installed
                        .iter()
                        .filter(|e| Some(&e.id) != self.prefs.bitwarden_id.as_ref())
                        .map(|e| Tool::Extension(e.id.clone())),
                );
            }
            tools.push(cmd.tool.clone());
        }
        if menu == Menu::Main {
            if self.private {
                tools.extend([Tool::Search, Tool::Saver]);
            } else {
                tools.retain(|t| *t != Tool::Preferences);
                tools.push(Tool::Preferences);
            }
        }
        tools
    }
    pub(crate) fn menu_step(&self) -> i32 {
        if self.panel == Panel::Tools {
            ((self.h - self.header() - 116) / self.menu_tools().len().max(1) as i32).clamp(48, 58)
        } else {
            43
        }
    }
    pub fn menu_height(&self) -> i32 {
        (self.menu_tools().len() as i32 * self.menu_step() + 98)
            .min(self.h - self.header() - 18)
            .max(180)
    }
    pub fn menu_rows(&self) -> usize {
        ((self.menu_height() - 95) / self.menu_step()).max(1) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_panels_use_the_registered_id_and_declared_document() {
        let folder = tempfile::tempdir().unwrap();
        let json = folder.path().join("manifest.json");
        let id = "abcdefghijklmnopabcdefghijklmnop";
        for key in ["action", "browser_action"] {
            for path in ["/ui/panel.htm", "entries/reader-options.html"] {
                std::fs::write(
                    &json,
                    serde_json::json!({(key): {"default_popup":path}}).to_string(),
                )
                .unwrap();
                let entry = ExtensionAction {
                    label: "Reader".into(),
                    path: ExtensionAction::manifest(folder.path()).unwrap(),
                };
                let page = entry.url(id).unwrap();
                assert_eq!(
                    page,
                    format!("chrome-extension://{id}/{}", path.trim_start_matches('/'))
                );
                assert!(ExtensionAction::allows(
                    &page,
                    &format!("{page}?mode=open#/view")
                ));
                for bad in [
                    "https://example.org",
                    "chrome-extension://other/popup/index.html",
                    &format!("{page}/../foo"),
                    &format!("{page}.html"),
                ] {
                    assert!(!ExtensionAction::allows(&page, bad));
                }
                assert!(entry.url("Bitwarden").is_none());
                assert!(entry.url("abcdefghijklmnopabcdefghijklmno/").is_none());
            }
        }
        for bad in [
            "",
            "../file.html",
            "//site.test/file.html",
            "main.js",
            "%2fpage.html",
            "https://site.test/page.html",
            "popup/./file.html",
        ] {
            std::fs::write(
                &json,
                serde_json::json!({"action":{"default_popup":bad}}).to_string(),
            )
            .unwrap();
            assert!(ExtensionAction::manifest(folder.path()).is_none());
        }
    }
}
