//! Declare built-in actions once. The toolbar, menus and shortcut editor all
//! use this catalog. Keep string IDs and serialized Tool variants stable.
use crate::{
    keys::{alt, ctrl, key, with_shift, Chord},
    state::rail::TabSlot,
    Action as A, Panel as P,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Main,
    Tabs,
    Playback,
    Library,
    View,
    Settings,
    Extensions,
    Shortcut,
}

pub struct Command {
    pub tool: Tool,
    pub menu: Menu,
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub action: A,
    pub default: Option<Chord>,
}

macro_rules! commands {
    ($($tool:ident, $menu:ident, $id:literal, $title:literal, $icon:literal, $action:expr, $key:expr;)+) => {
        #[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
        pub enum Tool {
            $($tool,)+
            Extension(String),
        }
        pub static COMMANDS: &[Command] = &[
            $(Command {
                tool: Tool::$tool, menu: Menu::$menu, id: $id, title: $title,
                icon: $icon, action: $action, default: $key
            },)+
        ];
    };
}

commands! {
    // Tool, menu, preference ID, label, icon, handler and optional default shortcut.
    Incognito, Main, "private", "New Incognito window", "private", A::Incognito, Some(with_shift(0x4e));
    TabsMenu, Main, "tabs-menu", "Tabs and spaces", "spaces", A::Show(P::Category(Menu::Tabs)), None;
    PlaybackMenu, Main, "playback-menu", "Play and media", "game", A::Show(P::Category(Menu::Playback)), None;
    ViewMenu, Main, "view-menu", "View", "window", A::Show(P::Category(Menu::View)), None;
    LibraryMenu, Main, "library-menu", "Library and sync", "library", A::Show(P::Category(Menu::Library)), None;
    Preferences, Main, "settings", "Settings", "settings", A::Configure(crate::settings::Section::General), None;
    Music, Playback, "music", "Music player", "music", A::Show(P::Music), Some(with_shift(0x55));
    Volume, Playback, "volume", "Tab volume", "sound", A::Show(P::Volume), Some(with_shift(0x59));
    Bitwarden, Extensions, "bitwarden", "Bitwarden", "key", A::Bitwarden, Some(with_shift(0x58));
    Folder, Main, "extensions", "Extensions", "puzzle", A::Show(P::Addons), None;
    Keys, Settings, "bindings", "Keyboard shortcuts", "keyboard", A::Configure(crate::settings::Section::Shortcuts), None;
    Search, Settings, "search", "Search engine", "search", A::Show(P::Search), None;
    DefaultBrowser, Settings, "default-browser", "Default browser", "globe", A::DefaultBrowser, None;
    Sites, Settings, "sites", "Home shortcuts", "house", A::Show(P::Sites), None;
    FindTabs, Tabs, "find-tabs", "Search tabs", "search", A::Show(P::FindTabs), Some(with_shift(0x46));
    Reopen, Tabs, "reopen", "Reopen last closed", "history", A::Reopen, Some(with_shift(0x54));
    Split, Tabs, "split", "Split view", "split", A::Show(P::Split), Some(with_shift(0x44));
    Spaces, Tabs, "spaces", "Spaces", "spaces", A::Show(P::Spaces), Some(with_shift(0x4a));
    PreviousSpace, Shortcut, "previous-space", "Previous space", "", A::Organize(crate::state::Organize::PreviousSpace), None;
    NextSpace, Shortcut, "next-space", "Next space", "", A::Organize(crate::state::Organize::NextSpace), None;
    Groups, Tabs, "groups", "Tab groups", "rail", A::Show(P::Groups(false)), Some(ctrl(0x47));
    Library, Library, "library", "Bookmarks", "save", A::Show(P::Library(false)), Some(ctrl(0x42));
    Shared, Library, "shared", "Shared tabs", "send", A::Show(P::Library(true)), None;
    Full, View, "full", "Full screen", "full", A::Full, Some(key(0x7a));
    Borderless, View, "window", "Borderless window", "window", A::Borderless, Some(key(0x79));
    Compact, Tabs, "tabs", "Vertical tabs", "rail", A::ToggleRail, Some(with_shift(0x45));
    Play, Playback, "play", "Open Play window", "game", A::GameWindow, Some(with_shift(0x50));
    Engines, View, "engine", "Browser engine", "globe", A::Show(P::Engines), Some(with_shift(0x4d));
    Sync, Library, "sync", "Sync phone", "sync", A::Sync, Some(with_shift(0x53));
    Oled, View, "oled", "OLED mode", "moon", A::ToggleOled, Some(with_shift(0x4f));
    Saver, Settings, "memory", "Memory saver", "leaf", A::ToggleSaver, None;
    Unload, Settings, "unload", "Unload other tabs", "pause", A::Unload, None;
    Import, Library, "import", "Import browser data", "import", A::Import, Some(with_shift(0x42));
    History, Library, "history", "Imported history", "history", A::Archive(4), Some(ctrl(0x48));
    Isolated, Playback, "isolated", "Play on the left", "split", A::PlayLeft, None;
    GameUsage, Playback, "game-usage", "Game usage", "usage", A::Show(P::GameUsage), None;
    TabPlay, Playback, "tab-play", "In-tab profiles", "game", A::Play, None;
    Unpacked, Extensions, "unpacked", "Load unpacked…", "new", A::ChooseExtension, None;
    Manage, Extensions, "manage", "Manage extensions", "puzzle", A::Show(P::Extensions), None;
    Toolbar, Shortcut, "toolbar", "Tools menu", "", A::Show(P::Tools), None;
    New, Shortcut, "new", "New tab", "", A::New, Some(ctrl(0x54));
    Close, Shortcut, "close", "Close tab", "", A::CloseCurrent, Some(ctrl(0x57));
    Next, Shortcut, "next", "Next tab", "", A::Cycle(true), Some(ctrl(9));
    Previous, Shortcut, "previous", "Previous tab", "", A::Cycle(false), Some(with_shift(9));
    Tab1, Shortcut, "tab-1", "Go to tab 1", "", A::JumpTab(TabSlot::Number(1)), Some(ctrl(0x31));
    Tab2, Shortcut, "tab-2", "Go to tab 2", "", A::JumpTab(TabSlot::Number(2)), Some(ctrl(0x32));
    Tab3, Shortcut, "tab-3", "Go to tab 3", "", A::JumpTab(TabSlot::Number(3)), Some(ctrl(0x33));
    Tab4, Shortcut, "tab-4", "Go to tab 4", "", A::JumpTab(TabSlot::Number(4)), Some(ctrl(0x34));
    Tab5, Shortcut, "tab-5", "Go to tab 5", "", A::JumpTab(TabSlot::Number(5)), Some(ctrl(0x35));
    Tab6, Shortcut, "tab-6", "Go to tab 6", "", A::JumpTab(TabSlot::Number(6)), Some(ctrl(0x36));
    Tab7, Shortcut, "tab-7", "Go to tab 7", "", A::JumpTab(TabSlot::Number(7)), Some(ctrl(0x37));
    Tab8, Shortcut, "tab-8", "Go to tab 8", "", A::JumpTab(TabSlot::Number(8)), Some(ctrl(0x38));
    LastTab, Shortcut, "tab-last", "Go to last tab", "", A::JumpTab(TabSlot::Last), Some(ctrl(0x39));
    NextPane, Shortcut, "pane-next", "Next split pane", "", A::CyclePane(true), Some(key(0x75));
    PreviousPane, Shortcut, "pane-previous", "Previous split pane", "", A::CyclePane(false), Some(Chord { shift: true, ..key(0x75) });
    Save, Shortcut, "save", "Save group or split", "", A::SaveGroup, Some(ctrl(0x53));
    Saved, Shortcut, "saved", "Saved tabs", "", A::Show(P::Groups(true)), None;
    Url, Shortcut, "url", "Focus address bar", "", A::Focus, Some(ctrl(0x4c));
    Back, Shortcut, "back", "Back", "", A::Back, Some(alt(0x25));
    Forward, Shortcut, "forward", "Forward", "", A::Forward, Some(alt(0x27));
    Reload, Shortcut, "reload", "Reload", "", A::Reload, Some(ctrl(0x52));
    Refresh, Shortcut, "refresh", "Reload (alternate)", "", A::Reload, Some(key(0x74));
    Home, Shortcut, "home", "Home", "", A::Home, None;
    PinPlaySettings, Shortcut, "pin-play-settings", "Pin Play settings", "", A::PinProfiles, None;
    Afk, Shortcut, "afk", "AFK in standalone Play", "", A::AfkKey, Some(with_shift(0x41));
    Bookmark, Shortcut, "bookmark", "Bookmark this page", "", A::Bookmark, Some(ctrl(0x44));
}

impl Menu {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tabs => "Tabs and spaces",
            Self::Playback => "Play and media",
            Self::View => "View",
            Self::Library => "Library and sync",
            Self::Extensions => "Extensions",
            Self::Settings => "Settings",
            _ => "Tools",
        }
    }
}
impl Tool {
    pub fn defaults() -> Vec<Self> {
        use Tool::*;
        vec![Play, Engines, Volume, Bitwarden, Folder]
    }

    pub fn spec(&self) -> Option<&'static Command> {
        COMMANDS.iter().find(|c| &c.tool == self)
    }
}

// An optional tool can disappear between releases. Keep every other saved
// preference, and avoid displaying duplicate buttons or keyboard-only commands.
pub fn read_pins<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Tool>, D::Error> {
    let mut pins = Vec::new();
    for value in Vec::<serde_json::Value>::deserialize(deserializer)? {
        let Ok(tool) = serde_json::from_value::<Tool>(value) else {
            continue;
        };
        if tool.spec().is_some_and(|cmd| cmd.menu == Menu::Shortcut)
            || tool == Tool::Unpacked
            || pins.contains(&tool)
        {
            continue;
        }
        pins.push(tool);
    }
    Ok(pins)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_has_stable_unique_ids_and_valid_menu_entries() {
        let mut ids = HashSet::new();
        for cmd in COMMANDS {
            assert!(ids.insert(cmd.id) && !cmd.id.is_empty());
            assert!(!cmd.title.is_empty());
            assert!(!cmd.icon.is_empty() || cmd.menu == Menu::Shortcut);
            let saved = serde_json::to_string(&cmd.tool).unwrap();
            let tool: Tool = serde_json::from_str(&saved).unwrap();
            assert_eq!(tool.spec().unwrap().id, cmd.id);
        }
        let defaults = Tool::defaults();
        for (i, tool) in defaults.iter().enumerate() {
            assert!(!defaults[..i].contains(tool));
            assert_ne!(tool.spec().unwrap().menu, Menu::Shortcut);
        }
        assert!(Tool::Extension("dynamic".into()).spec().is_none());
    }
}
