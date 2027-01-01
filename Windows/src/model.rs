//! Windows preference files and atomic library storage. URL rules, engine
//! decisions and shared records can also be used without the desktop host.
pub use sable_core::{
    address::{
        clean_title, display_control, host, navigable, sensitive, web, HomeSite, Search,
        MAX_ADDRESS,
    },
    engine::{Engine, Mode},
    library::{Data, Entry, LIMIT},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    core::HSTRING,
    Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Keep a staging file on the destination volume and exclusively own its
    // name. A failed replace must leave both the old file and other writers alone.
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("No parent directory"))?;
    let mut f = tempfile::Builder::new()
        .prefix(".sable-")
        .make_in(parent, |p| {
            fs::OpenOptions::new().write(true).create_new(true).open(p)
        })?;
    f.as_file_mut().write_all(bytes)?;
    f.as_file().sync_all()?;
    let tmp = f.into_temp_path();
    unsafe {
        MoveFileExW(
            &HSTRING::from(tmp.as_os_str()),
            &HSTRING::from(path.as_os_str()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(io::Error::other)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TabFont {
    Rounded,
    Classic,
    #[default]
    #[serde(other)]
    Modern,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct Prefs {
    pub mode: Mode,
    pub oled: bool,
    pub saver: bool,
    pub rules: BTreeMap<String, Engine>,
    pub prefer_chromium: std::collections::BTreeSet<String>,
    pub has_extensions: bool,
    pub bitwarden_id: Option<String>,
    pub search: Search,
    pub large_text: bool,
    pub tab_font: TabFont,
    pub tool_names: bool,
    pub compact_tabs: bool,
    pub hover_tabs: bool,
    pub sites: Vec<HomeSite>,
    #[serde(deserialize_with = "crate::commands::read_pins")]
    pub pinned: Vec<crate::tools::Tool>,
    pub keys: BTreeMap<String, Option<crate::keys::Chord>>,
    pub extension_actions: BTreeMap<String, crate::tools::ExtensionAction>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            oled: true,
            saver: true,
            rules: BTreeMap::new(),
            prefer_chromium: Default::default(),
            has_extensions: false,
            bitwarden_id: None,
            search: Search::default(),
            large_text: true,
            tab_font: TabFont::default(),
            tool_names: true,
            compact_tabs: false,
            hover_tabs: true,
            pinned: crate::tools::Tool::defaults(),
            keys: Default::default(),
            extension_actions: Default::default(),
            sites: [
                ("YouTube", "https://www.youtube.com/"),
                ("Wikipedia", "https://en.wikipedia.org/"),
                ("GitHub", "https://github.com/"),
                ("ChatGPT", "https://chatgpt.com/"),
            ]
            .into_iter()
            .map(|(title, url)| HomeSite {
                url: url.into(),
                title: title.into(),
            })
            .collect(),
        }
    }
}
/// Missing settings mean first run. Read or parse failures must be kept
/// distinct so a save cannot silently replace the user's original file.
pub fn read_options<T: serde::de::DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(b) => {
            serde_json::from_slice(&b).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}
impl Prefs {
    /// Refresh the same text, label and key choices inherited at startup.
    /// Leave sites, extension data, navigation and engine rules in their owner.
    pub(crate) fn read_play_interface(&mut self, play_base: &Path) {
        #[derive(Deserialize, Default)]
        struct Appearance {
            large_text: Option<bool>,
            tool_names: Option<bool>,
            #[serde(default)]
            keys: BTreeMap<String, Option<crate::keys::Chord>>,
        }
        let Some(parent) = play_base.parent().filter(|_| play_base.ends_with("Play")) else {
            return;
        };
        if let Ok(view) = read_options::<Appearance>(&parent.join("Preferences.json")) {
            self.large_text = view.large_text.unwrap_or(true);
            self.tool_names = view.tool_names.unwrap_or(true);
            self.keys = view.keys;
        }
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        read_options(path)
    }

    pub fn load(path: &Path) -> Self {
        Self::read(path).unwrap_or_default()
    }
}

pub struct Library {
    pub data: Data,
    file: PathBuf,
}
impl Library {
    pub fn open(file: PathBuf) -> Result<Self, String> {
        let data = match fs::read(&file) {
            Ok(b) => Data::default()
                .merged(&serde_json::from_slice(&b).map_err(|_| {
                    "Cannot read library. Your original data has been preserved."
                })?)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(e.to_string()),
        };
        Ok(Self { data, file })
    }
    pub fn merge(&mut self, other: &Data) -> Result<Vec<u8>, String> {
        let merged = self.data.merged(other)?;
        let bytes = serde_json::to_vec(&merged).unwrap();
        if merged != self.data {
            write_atomic(&self.file, &bytes).map_err(|e| e.to_string())?;
            self.data = merged;
        }
        Ok(bytes)
    }
    /// Only remove the exact item the confirmation dialog displayed. A newer
    /// title or version arriving from sync must be reviewed again.
    pub fn remove_if_current(&mut self, expected: &Entry) -> Result<(), String> {
        if expected.deleted || !self.data.items.contains(expected) {
            return Err("The link changed. Review the refreshed list and try again.".into());
        }
        self.update(&expected.kind, &expected.url, "", true)
    }
    pub fn update(
        &mut self,
        kind: &str,
        url: &str,
        title: &str,
        deleted: bool,
    ) -> Result<(), String> {
        let stamp = self
            .data
            .items
            .iter()
            .find(|i| i.url == url && i.kind == kind)
            .map_or(now(), |i| now().max(i.stamp + 1));
        let title = clean_title(title);
        self.merge(&Data {
            version: 1,
            items: vec![Entry {
                kind: kind.into(),
                url: url.into(),
                title: if deleted { String::new() } else { title },
                stamp,
                deleted,
            }],
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;
    #[test]
    fn tab_fonts_preserve_preferences_from_older_or_newer_profiles() {
        for json in [r#"{"oled":false}"#, r#"{"oled":false,"tab_font":"Future"}"#] {
            let prefs: Prefs = serde_json::from_str(json).unwrap();
            assert_eq!(prefs.tab_font, TabFont::Modern);
            assert!(!prefs.oled);
        }
        for style in [TabFont::Modern, TabFont::Rounded, TabFont::Classic] {
            let prefs = Prefs {
                tab_font: style,
                ..Prefs::default()
            };
            let encoded = serde_json::to_string(&prefs).unwrap();
            assert_eq!(
                serde_json::from_str::<Prefs>(&encoded).unwrap().tab_font,
                style
            );
        }
    }

    #[test]
    fn play_refreshes_interface_preferences_without_copying_browser_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Preferences.json");
        std::fs::write(&path, r#"{"oled":false}"#).unwrap();
        let old = Prefs::read(&path).unwrap();
        assert!(old.large_text && old.tool_names && !old.oled);
        std::fs::write(
            &path,
            r#"{"large_text":false,"tool_names":false,"oled":false,"has_extensions":true,"keys":{"pane-next":null}}"#,
        )
        .unwrap();
        let mut play = Prefs::default();
        play.read_play_interface(&dir.path().join("Play"));
        assert!(!play.large_text && !play.tool_names);
        assert!(play.oled && !play.has_extensions);
        assert_eq!(play.key_action(crate::keys::key(0x75)), None);
        std::fs::write(&path, b"incomplete").unwrap();
        play.read_play_interface(&dir.path().join("Play"));
        assert!(!play.large_text && !play.tool_names);
        assert_eq!(play.key_action(crate::keys::key(0x75)), None);
        std::fs::write(&path, b"{}").unwrap();
        play.read_play_interface(&dir.path().join("Play"));
        assert_eq!(
            play.key_action(crate::keys::key(0x75)),
            Some(crate::Action::CyclePane(true))
        );
    }
    #[test]
    fn confirmation_follows_the_selected_link_and_never_removes_a_newer_version() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Library::open(dir.path().join("library")).unwrap();
        let a = "https://a.example/";
        let b = "https://b.example/";
        db.update("bookmark", a, "A", false).unwrap();
        let selected = db.data.active("bookmark").remove(0);
        db.update("bookmark", b, "B", false).unwrap();
        db.update("tab", a, "Shared A", false).unwrap();
        db.remove_if_current(&selected).unwrap();
        assert!(db.data.contains("bookmark", b));
        assert!(db.data.contains("tab", a));
        assert!(!db.data.contains("bookmark", a));
        db.update("bookmark", a, "New A", false).unwrap();
        assert!(db.remove_if_current(&selected).is_err());
        assert!(db.data.contains("bookmark", a));
    }
    #[test]
    fn a_failed_replace_leaves_the_old_file_and_other_writers_alone() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = tempfile::tempdir().unwrap();
        let path = base.path().join("example.json");
        let other = path.with_extension("writing");
        fs::write(&other, b"unrelated").unwrap();
        write_atomic(&path, b"old").unwrap();
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        assert!(write_atomic(&path, b"partial").is_err());
        drop(locked);
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(fs::read(&other).unwrap(), b"unrelated");
        assert_eq!(fs::read_dir(base.path()).unwrap().count(), 2);
        write_atomic(&path, b"replacement").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"replacement");
    }

    #[test]
    fn preferences_survive_unknown_pins_and_distinguish_corruption_from_first_launch() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("Preferences.json");
        assert!(Prefs::read(&path).unwrap().oled);
        fs::write(&path,br#"{"oled":false,"pinned":["Music","ToolFromNewerVersion","Music","Sync"],"search":"Bing"}"#).unwrap();
        let prefs = Prefs::read(&path).unwrap();
        assert!(!prefs.oled);
        assert!(prefs.large_text && prefs.tool_names);
        assert_eq!(prefs.search, Search::Bing);
        assert_eq!(
            prefs.pinned,
            vec![crate::tools::Tool::Music, crate::tools::Tool::Sync]
        );
        fs::write(&path, b"{unfinished").unwrap();
        assert_eq!(
            Prefs::read(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(&path).unwrap(), b"{unfinished");
    }

    #[test]
    fn chosen_search_and_custom_sites_roundtrip() {
        let mut prefs: Prefs = serde_json::from_str("{}").unwrap();
        assert_eq!(prefs.search, Search::Google);
        assert_eq!(prefs.sites.len(), 4);
        for search in Search::ALL {
            let query = "香港 & 50% +? #news";
            let value = search.address(query).unwrap();
            let u = Url::parse(&value).unwrap();
            assert_eq!(u.query_pairs().next().unwrap().1, query);
            assert!(value.starts_with(search.base()));
            assert_eq!(search.address("google.com").unwrap(), "https://google.com/");
        }
        for invalid in [
            "not a site",
            "javascript:alert(1)",
            "file:///C:/",
            "https://x@y.invalid/",
        ] {
            assert!(HomeSite::from_address(invalid).is_err());
        }
        prefs.search = Search::Bing;
        prefs.sites.push(
            HomeSite::from_address("www.example.org/path")
                .unwrap()
                .named("  HK  "),
        );
        let after: Prefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(after.sites.last().unwrap().title, "HK");
        assert_eq!(after.search, Search::Bing);
        assert_eq!(after.sites.len(), 5);
    }
}
