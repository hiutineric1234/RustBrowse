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
    let tmp = path.with_extension("writing");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    unsafe {
        MoveFileExW(
            &HSTRING::from(tmp.as_os_str()),
            &HSTRING::from(path.as_os_str()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(io::Error::other)
    }
}

pub fn web(url: &str) -> bool {
    if url.len() > 4096
        || url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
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
pub fn clean_title(title: &str) -> String {
    title
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(200)
        .collect()
}
pub fn host(address: &str) -> String {
    Url::parse(address)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}
pub fn address(input: &str) -> Result<String, String> {
    let s = input.trim();
    if s.is_empty() || s.len() > 4096 || s.chars().any(char::is_control) {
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
        Url::parse_with_params("https://duckduckgo.com/", [("q", s)])
            .unwrap()
            .into()
    };
    let normalized = Url::parse(&candidate)
        .map_err(|_| "Invalid address")?
        .to_string();
    if !web(&normalized) {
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
    pub imported_sites: std::collections::BTreeSet<String>,
    pub has_extensions: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            oled: true,
            saver: true,
            rules: BTreeMap::new(),
            prefer_chromium: Default::default(),
            imported_sites: Default::default(),
            has_extensions: false,
        }
    }
}
impl Prefs {
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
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
            && !self.title.chars().any(|c| {
                c.is_control() || matches!(c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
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
    fn addresses() {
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
            .starts_with("https://duckduckgo.com/?q="));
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
