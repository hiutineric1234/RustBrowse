use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use url::Url;
use windows::{
    core::HSTRING,
    Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH},
};

pub const LIMIT: usize = 2 * 1024 * 1024;
pub const COUNT: usize = 2000;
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

pub fn display_control(c: char) -> bool {
    c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

// The shared library and archive use the same limit as the Android format.
// Allow longer redirects and signed requests while the tab is live.
pub const MAX_ADDRESS: usize = 65_536;
pub fn web(url: &str) -> bool {
    url.len() <= 4096 && navigable(url)
}
pub fn navigable(url: &str) -> bool {
    if url.len() > MAX_ADDRESS
        || url
            .chars()
            .any(|c| display_control(c) || c.is_whitespace() || c == '\\')
    {
        return false;
    }
    let prefix = url.to_ascii_lowercase();
    if !(prefix.starts_with("https://") || prefix.starts_with("http://")) {
        return false;
    }
    let authority = url
        .split_once("://")
        .map(|x| x.1.split(['/', '?', '#']).next().unwrap_or(""))
        .unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    Url::parse(url).is_ok_and(|u| u.has_host() && u.username().is_empty() && u.password().is_none())
}
// Keep common sign-in and reset links out of imports and pop-up snapshots. This is
// a filter, not a guarantee that an ordinary address contains no private data.
pub fn sensitive(address: &str) -> bool {
    let Ok(url) = url::Url::parse(address) else {
        return true;
    };
    let sensitive_key = |key: &str| {
        matches!(
            key.to_ascii_lowercase().as_str(),
            "access_token"
                | "id_token"
                | "refresh_token"
                | "token"
                | "auth_token"
                | "code"
                | "otp"
                | "sessionid"
                | "session_id"
                | "authorization"
                | "password"
                | "passwd"
                | "passcode"
                | "client_secret"
                | "api_key"
                | "apikey"
                | "x-amz-signature"
                | "x-goog-signature"
                | "signature"
                | "jwt"
        )
    };
    if url.query_pairs().any(|(key, _)| sensitive_key(&key)) {
        return true;
    }
    if let Some(fragment) = url.fragment() {
        let params = fragment.split_once('?').map_or(fragment, |(_, q)| q);
        if url::form_urlencoded::parse(params.as_bytes()).any(|(key, _)| sensitive_key(&key)) {
            return true;
        }
    }
    let path = url.path().to_ascii_lowercase().replace('_', "-");
    path.split('/').any(|s| {
        matches!(
            s,
            "reset-password"
                | "password-reset"
                | "resetpassword"
                | "passwordreset"
                | "magic-link"
                | "magiclink"
        )
    }) || ["/auth/callback", "/oauth/callback", "/oauth2/callback"]
        .iter()
        .any(|part| path.contains(part))
}
pub fn clean_title(title: &str) -> String {
    title
        .chars()
        .filter(|&c| !display_control(c))
        .take(200)
        .collect()
}
pub fn host(address: &str) -> String {
    Url::parse(address)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Search {
    #[default]
    Google,
    DuckDuckGo,
    Bing,
    Brave,
}
impl Search {
    pub const ALL: [Self; 4] = [Self::Google, Self::DuckDuckGo, Self::Bing, Self::Brave];
    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Bing => "Bing",
            Self::Brave => "Brave Search",
        }
    }
    pub fn base(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Bing => "https://www.bing.com/search",
            Self::Brave => "https://search.brave.com/search",
        }
    }
    pub fn address(self, input: &str) -> Result<String, String> {
        resolve(input, Some(self))
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct HomeSite {
    pub title: String,
    pub url: String,
}
impl HomeSite {
    pub fn from_address(value: &str) -> Result<Self, String> {
        let url = resolve(value, None)?;
        let title = host(&url).trim_start_matches("www.").to_string();
        Ok(Self { title, url })
    }
    pub fn named(mut self, name: &str) -> Self {
        self.title = clean_title(name.trim()).chars().take(48).collect();
        if self.title.is_empty() {
            self.title = host(&self.url).trim_start_matches("www.").to_owned();
        }
        self
    }
}
fn resolve(input: &str, search: Option<Search>) -> Result<String, String> {
    let s = input.trim();
    if s.is_empty() || s.len() > MAX_ADDRESS || s.chars().any(display_control) {
        return Err("Enter a web address or search.".into());
    }
    let lower = s.to_ascii_lowercase();
    let local = lower.starts_with("localhost:")
        || lower.starts_with("127.0.0.1:")
        || lower.starts_with("[::1]:")
        || lower == "localhost";
    let first_part = s.split(['/', '?', '#']).next().unwrap_or("");
    let candidate = if lower.starts_with("http://") || lower.starts_with("https://") {
        s.to_string()
    } else if local {
        format!("http://{s}")
    } else if !s.contains(char::is_whitespace) && first_part.contains('.') && !s.contains("://") {
        format!("https://{s}")
    } else if s.contains("://")
        || s.starts_with(['\\', '/'])
        || (!first_part.contains(' ') && first_part.contains(':'))
    {
        return Err("Only HTTP and HTTPS links are supported.".into());
    } else {
        let engine = search.ok_or("Enter a website, for example example.com.")?;
        Url::parse_with_params(engine.base(), [("q", s)])
            .unwrap()
            .into()
    };
    let normalized = Url::parse(&candidate)
        .map_err(|_| "Invalid address")?
        .to_string();
    if !navigable(&normalized) || (search.is_none() && !web(&normalized)) {
        return Err("Use a web link without embedded credentials.".into());
    }
    Ok(normalized)
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Lite,
    #[default]
    Auto,
    Chromium,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lite => "Servo",
            Self::Auto => "Auto",
            Self::Chromium => "Chromium",
        }
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Servo,
    Chromium,
}
impl Engine {
    pub fn label(self) -> &'static str {
        if self == Self::Servo {
            "Servo"
        } else {
            "Chromium"
        }
    }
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
    /// The Play process shares just the browser text and label choices. Don't
    /// bring across sites, extensions, saved shortcuts, or the engine policy.
    pub(crate) fn read_play_appearance(&mut self, play_base: &Path) {
        #[derive(Deserialize, Default)]
        struct Appearance {
            large_text: Option<bool>,
            tool_names: Option<bool>,
        }
        let Some(parent) = play_base.parent().filter(|_| play_base.ends_with("Play")) else {
            return;
        };
        if let Ok(view) = read_options::<Appearance>(&parent.join("Preferences.json")) {
            self.large_text = view.large_text.unwrap_or(true);
            self.tool_names = view.tool_names.unwrap_or(true);
        }
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        read_options(path)
    }

    pub fn load(path: &Path) -> Self {
        Self::read(path).unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub kind: String,
    pub url: String,
    pub title: String,
    pub stamp: u64,
    pub deleted: bool,
}
impl Entry {
    pub fn valid(&self) -> bool {
        matches!(self.kind.as_str(), "bookmark" | "tab")
            && web(&self.url)
            && self.title.len() <= 1024
            && !self.title.chars().any(display_control)
            && self.stamp > 0
            && self.stamp < 253402300800000
    }
    fn key(&self) -> (String, String) {
        (self.kind.clone(), self.url.clone())
    }
    fn wins(&self, prev: &Entry) -> bool {
        (self.stamp, self.deleted, &self.title) > (prev.stamp, prev.deleted, &prev.title)
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub version: u8,
    pub items: Vec<Entry>,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            version: 1,
            items: vec![],
        }
    }
}
impl Data {
    pub fn merged(&self, other: &Data) -> Result<Data, String> {
        if other.version != 1 || other.items.len() > COUNT {
            return Err("Unsupported or oversized library".into());
        }
        let mut all = BTreeMap::<(String, String), Entry>::new();
        for item in self.items.iter().chain(other.items.iter()) {
            if !item.valid() {
                return Err("Invalid library item".into());
            }
            if all.get(&item.key()).is_none_or(|p| item.wins(p)) {
                all.insert(item.key(), item.clone());
            }
        }
        let merged = Self {
            version: 1,
            items: all.into_values().collect(),
        };
        if merged.items.len() > COUNT || serde_json::to_vec(&merged).unwrap().len() > LIMIT {
            return Err("Library size limit reached".into());
        }
        Ok(merged)
    }
    pub fn active(&self, kind: &str) -> Vec<Entry> {
        let mut v: Vec<_> = self
            .items
            .iter()
            .filter(|i| !i.deleted && i.kind == kind)
            .cloned()
            .collect();
        v.sort_by_key(|i| std::cmp::Reverse(i.stamp));
        v
    }
    pub fn contains(&self, kind: &str, url: &str) -> bool {
        self.items
            .iter()
            .any(|i| i.url == url && i.kind == kind && !i.deleted)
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
    #[test]
    fn appearance_is_opt_out_and_play_only_inherits_text_and_tool_names() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Preferences.json");
        std::fs::write(&path, r#"{"oled":false}"#).unwrap();
        let old = Prefs::read(&path).unwrap();
        assert!(old.large_text && old.tool_names && !old.oled);
        std::fs::write(
            &path,
            r#"{"large_text":false,"tool_names":false,"oled":false,"has_extensions":true}"#,
        )
        .unwrap();
        let mut play = Prefs::default();
        play.read_play_appearance(&dir.path().join("Play"));
        assert!(!play.large_text && !play.tool_names);
        assert!(play.oled && !play.has_extensions);
        std::fs::write(&path, b"incomplete").unwrap();
        play.read_play_appearance(&dir.path().join("Play"));
        assert!(!play.large_text && !play.tool_names);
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
    fn addresses() {
        let address = |s: &str| Search::default().address(s);
        assert_eq!(address("example.com/a").unwrap(), "https://example.com/a");
        assert_eq!(
            address("localhost:5123/demo").unwrap(),
            "http://localhost:5123/demo"
        );
        for s in [
            "javascript:alert(1)",
            "file:///C:/",
            "data:text/html,X",
            "https://a:b@bad.example",
            "--debug=1://a",
        ] {
            assert!(address(s).is_err(), "{s}");
        }
        assert!(address("輕量 瀏覽器")
            .unwrap()
            .starts_with("https://www.google.com/search?q="));
    }
    #[test]
    fn signed_redirects_can_navigate_without_expanding_the_library_format() {
        let signed = format!("https://example.org/next?signature={}", "a".repeat(5120));
        assert!(navigable(&signed));
        assert_eq!(Search::default().address(&signed).unwrap(), signed);
        assert!(sensitive(&signed));
        assert!(!web(&signed));
        assert!(!navigable(&format!(
            "https://example.org/{}",
            "a".repeat(MAX_ADDRESS)
        )));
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
    fn record(stamp: u64, deleted: bool) -> Data {
        Data {
            version: 1,
            items: vec![Entry {
                kind: "bookmark".into(),
                url: "https://example.com/".into(),
                title: "test".into(),
                stamp,
                deleted,
            }],
        }
    }
    #[test]
    fn no_resurrection() {
        let a = record(20, false);
        let b = record(21, true);
        let c = record(22, false);
        assert_eq!(a.merged(&b).unwrap(), b.merged(&a).unwrap());
        assert_eq!(a.merged(&b).unwrap(), b);
        assert_eq!(b.merged(&c).unwrap(), c);
        assert_eq!(a.merged(&a).unwrap(), a);
        assert_eq!(b.merged(&record(21, false)).unwrap(), b);
    }
    #[test]
    fn cannot_merge_script_or_bad_version() {
        assert!(!web("https://example.org/\u{202e}evil"));
        assert!(web("https://example.org/%E2%80%AEencoded"));
        let mut data = record(10, false);
        data.items[0].url = "javascript:alert(1)".into();
        assert!(Data::default().merged(&data).is_err());
        assert!(Data::default()
            .merged(&Data {
                version: 2,
                items: vec![]
            })
            .is_err());
    }
}
