//! Preview user-selected exports and local browser data before writing anything.
//! Imported text is never rendered as HTML. Discovery and SQLite reads live in local.
pub mod local;
use crate::{
    model::{self, Data, Entry, Library},
    session::{self, Link, Snapshot},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ITEMS: usize = 100_000;
pub const LABELS: [&str; 6] = [
    "Bookmarks",
    "Open tabs",
    "Recent",
    "History",
    "Reading list",
    "Top sites",
];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bookmark,
    Open,
    Recent,
    History,
    Reading,
    Top,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stamp: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub visits: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub read: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub selected: bool,
}
fn is_zero(v: &u64) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}
impl Item {
    fn web(kind: Kind, url: &str, title: &str, group: &str) -> Self {
        Self {
            kind,
            url: url.into(),
            title: title.into(),
            group: group.into(),
            color: String::new(),
            stamp: 0,
            visits: 0,
            read: false,
            pinned: false,
            selected: false,
        }
    }
    fn normalize(mut self) -> Option<Self> {
        if !model::web(&self.url) {
            return None;
        }
        self.url = url::Url::parse(&self.url).ok()?.to_string();
        if !model::web(&self.url) {
            return None;
        }
        self.title = model::clean_title(self.title.trim());
        if self.title.is_empty() {
            self.title = model::host(&self.url);
        }
        self.group = self
            .group
            .trim()
            .chars()
            .filter(|c| {
                !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            .take(320)
            .collect();
        self.color = model::clean_title(&self.color).chars().take(16).collect();
        if self.stamp >= 253402300800000 {
            self.stamp = 0;
        }
        Some(self)
    }
    pub fn detail(&self) -> String {
        let mut parts = vec![LABELS[self.kind as usize].to_string()];
        if !self.group.is_empty() {
            parts.push(self.group.clone());
        }
        if self.kind == Kind::Reading {
            parts.push(if self.read { "Read" } else { "Unread" }.to_string());
        }
        if self.kind == Kind::History && self.visits > 0 {
            parts.push(format!("{} visits", self.visits));
        }
        if self.pinned {
            parts.push("Pinned".into());
        }
        if !self.color.is_empty() {
            parts.push(self.color.clone());
        }
        parts.push(self.url.clone());
        parts.join("   ·   ")
    }
    fn key(&self) -> (Kind, &str, &str) {
        (self.kind, &self.group, &self.url)
    }
}
#[derive(Serialize, Deserialize)]
struct FileData {
    format: String,
    version: u32,
    items: Vec<Item>,
}

fn read_file(file: &Path) -> Result<String, String> {
    let stream = fs::File::open(file).map_err(|_| "Cannot open this file.")?;
    let mut content = String::new();
    stream
        .take(MAX_BYTES as u64 + 1)
        .read_to_string(&mut content)
        .map_err(|_| "Choose a UTF-8 bookmarks HTML or transfer JSON file.")?;
    if content.len() > MAX_BYTES {
        return Err("Choose an export under 64 MiB.".into());
    }
    Ok(content)
}
fn parse(text: &str) -> Result<Vec<Item>, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let unsupported =
        "Choose a Sable Transfer file, a Chromium Bookmarks file, or exported bookmarks HTML.";
    let items = if text.starts_with('<') {
        html_bookmarks(text)?
    } else if let Ok(data) = serde_json::from_str::<FileData>(text) {
        if data.format != "sable-transfer" || data.version != 1 {
            return Err("Unsupported Sable Transfer version.".into());
        }
        data.items
    } else {
        let json: serde_json::Value = serde_json::from_str(text).map_err(|_| unsupported)?;
        let mut items = Vec::new();
        if let Some(roots) = json.get("roots").and_then(|x| x.as_object()) {
            for node in roots.values() {
                bookmark_tree(node, "", &mut items)?;
            }
        } else if let Some(history) = json.get("Browser History").and_then(|x| x.as_array()) {
            for record in history {
                let Some(url) = record["url"].as_str() else {
                    continue;
                };
                let mut item = Item::web(
                    Kind::History,
                    url,
                    record["title"].as_str().unwrap_or(""),
                    "",
                );
                item.stamp = record["time_usec"]
                    .as_u64()
                    .or_else(|| record["time_usec"].as_str()?.parse().ok())
                    .unwrap_or(0)
                    / 1000;
                items.push(item);
                if items.len() > MAX_ITEMS {
                    return Err("Too many links in this file.".into());
                }
            }
        } else {
            return Err(unsupported.into());
        }
        items
    };
    if items.is_empty() {
        return Err("No supported web links in this file.".into());
    }
    if items.len() > MAX_ITEMS {
        return Err("Choose an export with at most 100,000 links.".into());
    }
    Ok(items)
}
fn bookmark_tree(node: &serde_json::Value, path: &str, out: &mut Vec<Item>) -> Result<(), String> {
    if out.len() >= MAX_ITEMS {
        return Err("Too many bookmarks.".into());
    }
    let name = node["name"].as_str().unwrap_or_default();
    if let Some(url) = node["url"].as_str() {
        let mut item = Item::web(Kind::Bookmark, url, name, path);
        if let Some(us) = node["date_added"]
            .as_str()
            .and_then(|x| x.parse::<u64>().ok())
        {
            item.stamp = (us / 1000).saturating_sub(11644473600000);
        }
        out.push(item);
    } else if let Some(children) = node["children"].as_array() {
        let path = [path, name]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" / ");
        let path = path.chars().take(320).collect::<String>();
        for child in children {
            bookmark_tree(child, &path, out)?;
        }
    }
    Ok(())
}
fn unescape(raw: &str) -> String {
    let mut s = raw;
    let mut out = String::new();
    while let Some((plain, tail)) = s.split_once('&') {
        out.push_str(plain);
        s = tail;
        let Some(n) = tail.as_bytes().iter().take(13).position(|&c| c == b';') else {
            out.push('&');
            continue;
        };
        let entity = &tail[..n];
        let value = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                if let Some(code) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    u32::from_str_radix(code, 16).ok().and_then(char::from_u32)
                } else {
                    entity
                        .strip_prefix('#')
                        .and_then(|s| s.parse().ok())
                        .and_then(char::from_u32)
                }
            }
        };
        if let Some(ch) = value {
            out.push(ch);
            s = &tail[n + 1..];
        } else {
            out.push('&');
        }
    }
    out.push_str(s);
    out
}
fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let mut s = tag.trim_start();
    while !s.is_empty() {
        s = s.trim_start();
        let end = s
            .find(|c: char| c == '=' || c.is_ascii_whitespace())
            .unwrap_or(s.len());
        let name = &s[..end];
        s = s[end..].trim_start();
        let Some(rest) = s.strip_prefix('=') else {
            if name.is_empty() {
                break;
            }
            continue;
        };
        s = rest.trim_start();
        let value = if s.starts_with(['"', '\'']) {
            let quote = s.as_bytes()[0] as char;
            let (v, rest) = s[1..].split_once(quote)?;
            s = rest;
            v
        } else {
            let end = s.find(char::is_whitespace).unwrap_or(s.len());
            let v = &s[..end];
            s = &s[end..];
            v
        };
        if name.eq_ignore_ascii_case(key) {
            return Some(value);
        }
    }
    None
}
fn html_bookmarks(text: &str) -> Result<Vec<Item>, String> {
    let mut folders: Vec<String> = Vec::new();
    let mut pending = String::new();
    let mut items = Vec::new();
    let mut tail = text;
    let mut dt = false;
    while let Some((_, tag)) = tail.split_once('<') {
        let Some((tag, rest)) = tag.split_once('>') else {
            break;
        };
        tail = rest;
        let (name, attrs) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        if name.eq_ignore_ascii_case("DT") {
            dt = true;
            continue;
        }
        if name.eq_ignore_ascii_case("DL") {
            if folders.len() >= 64 {
                return Err("Too many nested bookmark folders.".into());
            }
            folders.push(std::mem::take(&mut pending));
            dt = false;
            continue;
        }
        if name.eq_ignore_ascii_case("/DL") {
            folders.pop();
            dt = false;
            continue;
        }
        if !dt {
            continue;
        }
        let caption = rest.split_once('<').map(|(s, _)| s).unwrap_or_default();
        if name.eq_ignore_ascii_case("H3") {
            pending = model::clean_title(&unescape(caption));
            dt = false;
        } else if name.eq_ignore_ascii_case("A") {
            dt = false;
            let Some(href) = attr(attrs, "href") else {
                continue;
            };
            if href.len() > 8192 {
                continue;
            }
            let path = folders
                .iter()
                .filter(|s| !s.is_empty())
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" / ");
            let mut item = Item::web(Kind::Bookmark, &unescape(href), &unescape(caption), &path);
            item.stamp = attr(attrs, "add_date")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
                .saturating_mul(1000);
            items.push(item);
            if items.len() > MAX_ITEMS {
                return Err("Too many bookmarks.".into());
            }
        }
    }
    Ok(items)
}

pub struct Preview {
    incoming: Vec<Item>,
    pub counts: [usize; 6],
    pub chosen: [bool; 6],
    pub skipped: usize,
    pub library: bool,
    pub can_share: bool,
    pub to_share: usize,
}
pub struct Applied {
    pub links: usize,
    pub groups: usize,
    /// None if the archive was committed but the optional library copy failed.
    pub shared: Option<usize>,
}
impl Preview {
    pub fn selected(&self) -> usize {
        self.counts
            .iter()
            .zip(self.chosen)
            .filter(|(_, on)| *on)
            .map(|(n, _)| n)
            .sum()
    }
    fn bookmarks(&self, lib: &Data) -> Data {
        let known: HashSet<_> = lib
            .items
            .iter()
            .filter(|i| i.kind == "bookmark")
            .map(|i| i.url.as_str())
            .collect();
        let mut added = HashSet::new();
        let stamp = model::now();
        let items = self
            .incoming
            .iter()
            .filter(|item| {
                item.kind == Kind::Bookmark
                    && !known.contains(item.url.as_str())
                    && added.insert(&item.url)
            })
            .map(|item| Entry {
                kind: "bookmark".into(),
                url: item.url.clone(),
                title: item.title.clone(),
                stamp,
                deleted: false,
            })
            .collect();
        Data { version: 1, items }
    }
}
pub enum Input {
    File(PathBuf),
    Browser(local::Source),
}
pub type Review = std::thread::JoinHandle<Result<Archive, String>>;
impl Input {
    pub fn review(self, base: PathBuf, lib: Data) -> std::io::Result<Review> {
        std::thread::Builder::new()
            .name("import-preview".into())
            .spawn(move || {
                let mut a = Archive::default();
                a.load(&base)?;
                match self {
                    Self::File(file) => a.prepare(&file, &lib)?,
                    Self::Browser(source) => {
                        let (records, unavailable) = source.read()?;
                        a.prepare_items(records, &lib).map_err(|e| {
                            if unavailable {
                                "No new links. Some data was unavailable. Try Sable Transfer."
                                    .to_owned()
                            } else {
                                e
                            }
                        })?;
                        a.unavailable = unavailable;
                    }
                }
                Ok(a)
            })
    }
}
#[derive(Default)]
pub struct Archive {
    pub unavailable: bool,
    pub items: Vec<Item>,
    pub preview: Option<Preview>,
    pub filter: usize,
    pub query: String,
    pub visible: Vec<usize>,
}
impl Archive {
    pub fn load(&mut self, base: &Path) -> Result<(), String> {
        let file = base.join("Imported.json");
        let items = if file
            .try_exists()
            .map_err(|_| "Cannot access the local archive.")?
        {
            let data: FileData = serde_json::from_str(&read_file(&file)?)
                .map_err(|_| "Cannot read Imported.json. Original file preserved.")?;
            if data.format != "sable-transfer" || data.version != 1 || data.items.len() > MAX_ITEMS
            {
                return Err("Unsupported archive. Original file preserved.".into());
            }
            data.items
                .into_iter()
                .map(|r| {
                    r.normalize()
                        .ok_or("Invalid link in Imported.json. File preserved.")
                })
                .collect::<Result<Vec<_>, _>>()?
        } else {
            vec![]
        };
        *self = Self {
            items,
            ..Default::default()
        };
        self.search(0, "");
        Ok(())
    }
    pub fn search(&mut self, filter: usize, query: &str) {
        let query = query.trim().to_lowercase();
        self.filter = filter;
        self.query = query.clone();
        self.visible = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                (filter == 0 || r.kind as usize + 1 == filter)
                    && (query.is_empty()
                        || r.title.to_lowercase().contains(&query)
                        || r.url.to_lowercase().contains(&query)
                        || r.group.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
    }
    pub fn prepare(&mut self, file: &Path, lib: &Data) -> Result<(), String> {
        self.prepare_items(parse(&read_file(file)?)?, lib)
    }
    fn prepare_items(&mut self, parsed: Vec<Item>, lib: &Data) -> Result<(), String> {
        let total = parsed.len();
        let mut counts = [0; 6];
        let mut incoming = Vec::new();
        let mut seen = HashSet::new();
        let old: std::collections::HashMap<_, _> =
            self.items.iter().map(|r| (r.key(), r)).collect();
        for raw in parsed {
            let Some(r) = raw.normalize() else {
                continue;
            };
            if model::sensitive(&r.url) {
                continue;
            }
            if let Some(prior) = old.get(&r.key()) {
                if r.stamp <= prior.stamp
                    && r.visits <= prior.visits
                    && r.read == prior.read
                    && r.title == prior.title
                    && r.pinned == prior.pinned
                    && r.color == prior.color
                    && r.selected == prior.selected
                {
                    continue;
                }
            }
            if !seen.insert((r.kind, r.group.clone(), r.url.clone())) {
                continue;
            }
            counts[r.kind as usize] += 1;
            incoming.push(r);
        }
        if incoming.is_empty() {
            return Err("Nothing new. Duplicate and unsupported links were skipped.".into());
        }
        let mut preview = Preview {
            skipped: total - incoming.len(),
            incoming,
            counts,
            chosen: counts.map(|n| n > 0),
            library: false,
            can_share: false,
            to_share: 0,
        };
        let additions = preview.bookmarks(lib);
        preview.to_share = additions.items.len();
        preview.can_share = preview.to_share > 0 && lib.merged(&additions).is_ok();
        preview.library = preview.can_share;
        self.preview = Some(preview);
        Ok(())
    }
    pub fn apply(
        &mut self,
        base: &Path,
        lib: &mut Library,
        saved: &mut Vec<Snapshot>,
    ) -> Result<Applied, String> {
        let plan = self.preview.as_ref().ok_or("Please choose a new file.")?;
        if plan.selected() == 0 {
            return Err("Choose a category first.".into());
        }
        let mut by_group = BTreeMap::<_, Vec<&Item>>::new();
        let mut keys = HashSet::new();
        let mut rows = Vec::new();
        for row in &plan.incoming {
            if !plan.chosen[row.kind as usize] {
                continue;
            }
            if matches!(row.kind, Kind::Open | Kind::Recent) {
                by_group
                    .entry((row.kind as usize, row.group.as_str()))
                    .or_default()
                    .push(row);
            }
            keys.insert(row.key());
            rows.push(row);
        }
        let links = rows.len();
        rows.extend(self.items.iter().filter(|item| !keys.contains(&item.key())));
        if rows.len() > MAX_ITEMS {
            return Err("Archive would exceed 100,000 links. Select fewer categories.".into());
        }
        #[derive(Serialize)]
        struct Output<'a> {
            format: &'static str,
            version: u8,
            items: Vec<&'a Item>,
        }
        let bytes = serde_json::to_vec(&Output {
            format: "sable-transfer",
            version: 1,
            items: rows,
        })
        .map_err(|e| e.to_string())?;
        if bytes.len() > MAX_BYTES {
            return Err("Archive would exceed 64 MiB. Select fewer categories.".into());
        }
        let mut snapshots = Vec::new();
        let mut used: HashSet<String> = saved.iter().map(|g| g.name.clone()).collect();
        for ((kind, group), records) in by_group {
            let default = if kind == Kind::Open as usize {
                "Imported tabs"
            } else {
                "Recently closed"
            };
            let base_name = session::group_name(group).unwrap_or(default.into());
            let name = session::reserve_name(&mut used, &base_name);
            let active = records.iter().position(|r| r.selected).unwrap_or(0);
            let color = records.iter().find_map(|r| {
                let color = if r.color.eq_ignore_ascii_case("gray") {
                    "grey"
                } else {
                    r.color.as_str()
                };
                session::GROUP_COLORS
                    .iter()
                    .position(|c| c.eq_ignore_ascii_case(color))
                    .map(|i| i as u8)
            });
            let tabs = records
                .iter()
                .map(|r| Link {
                    url: r.url.clone(),
                    title: r.title.clone(),
                    group: name.clone(),
                    pinned: r.pinned,
                    ..Default::default()
                })
                .collect();
            snapshots.push(Snapshot {
                name,
                color,
                tabs,
                active,
            });
            if snapshots.len() > 2000 {
                return Err("Too many groups. Split this export.".into());
            }
        }
        let additions = if plan.library && plan.chosen[0] {
            Some(plan.bookmarks(&lib.data))
        } else {
            None
        };
        if let Some(add) = &additions {
            lib.data.merged(add)?;
        }
        session::Session::publish_import(base, &bytes, &snapshots)?;
        let groups = snapshots.len();
        saved.splice(0..0, snapshots);
        // Consume the preview once the archive is durable. A failed optional
        // library copy must never offer to import the same groups twice.
        self.preview = None;
        let shared = match additions {
            Some(add) => lib.merge(&add).ok().map(|_| add.items.len()),
            None => Some(0),
        };
        Ok(Applied {
            links,
            groups,
            shared,
        })
    }
    pub fn clear(&mut self, base: &Path) -> Result<(), String> {
        session::require_saved_groups(base)?;
        let empty = br#"{"format":"sable-transfer","version":1,"items":[]}"#;
        model::write_atomic(&base.join("Imported.json"), empty).map_err(|e| e.to_string())?;
        *self = Self::default();
        Ok(())
    }
}
// Open only the two packaged resources from a user click in the transfer screen.
pub fn open_help(guide: bool) -> Result<(), String> {
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = if guide {
        "Transfer guide.html"
    } else {
        "Sable Transfer"
    };
    let path = exe.with_file_name(name);
    if (guide && !path.is_file()) || (!guide && !path.join("manifest.json").is_file()) {
        return Err(format!(
            "Missing {name}. Extract the entire Sable ZIP first."
        ));
    }
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(path.as_os_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err(format!("Open {name} next to Sable.exe."));
    }
    Ok(())
}
pub fn choose(hwnd: windows::Win32::Foundation::HWND) -> Option<std::path::PathBuf> {
    use windows::{
        core::w,
        Win32::{
            System::Com::*,
            UI::Shell::{Common::COMDLG_FILTERSPEC, *},
        },
    };
    unsafe {
        let dlg: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dlg.SetOptions(
            FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT,
        )
        .ok()?;
        dlg.SetTitle(w!("Choose your bookmarks or browser export"))
            .ok()?;
        dlg.SetFileTypes(&[
            COMDLG_FILTERSPEC {
                pszName: w!("Browser data (HTML, JSON, Bookmarks)"),
                pszSpec: w!("*.html;*.htm;*.json;Bookmarks;AccountBookmarks"),
            },
            COMDLG_FILTERSPEC {
                pszName: w!("All files"),
                pszSpec: w!("*.*"),
            },
        ])
        .ok()?;
        dlg.Show(Some(hwnd)).ok()?;
        let path = webview2_com::CoTaskMemPWSTR::from(
            dlg.GetResult()
                .ok()?
                .GetDisplayName(SIGDN_FILESYSPATH)
                .ok()?,
        );
        Some(path.to_string().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sensitive_addresses_are_not_offered_for_import() {
        for address in [
            "https://example.org/?ToKen=x",
            "https://example.org/#id_token=x",
            "https://example.org/user/reset-password/123",
            "https://example.org/#/done?%63ode=x",
            "https://example.org/oauth2/callback",
        ] {
            assert!(model::sensitive(address));
        }
        assert!(!model::sensitive("https://example.org/?q=token#news"));
    }
    #[test]
    fn netscape_chrome_export_without_execution() {
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
        <TITLE>Bookmarks</TITLE><H1>Bookmarks</H1>
        <DL><p><DT><H3 ADD_DATE="123">Bookmarks bar</H3>
        <DL><p><DT><H3>新聞 &amp; 科學</H3>
        <DL><dt><a ADD_DATE="120" HREF="https://example.com/a?x=1&amp;y=2" ICON="data:image/fake">A &lt; B &#x1f680;</a>
        <dt><a HREF="javascript:alert(0)">Blocked</a></DL>
        <DT><A HREF='https://example.org'>Root</A></DL></DL>"#;
        let items: Vec<_> = parse(html)
            .unwrap()
            .into_iter()
            .filter_map(Item::normalize)
            .collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "A < B 🚀");
        assert_eq!(items[0].stamp, 120000);
        assert_eq!(items[0].url, "https://example.com/a?x=1&y=2");
        assert_eq!(items[0].group, "Bookmarks bar / 新聞 & 科學");
        assert_eq!(items[1].group, "Bookmarks bar");
        assert_eq!(unescape("One &amp;lt; &bogus; &#39;"), "One &lt; &bogus; '");
    }
    #[test]
    fn json_bookmarks_and_takeout() {
        let rows=parse(r#"{"roots":{"bookmark_bar":{"name":"Bookmarks","children":[{"name":"資料","url":"https://example.org/","date_added":"13348562600000000"}]}}}"#).unwrap();
        assert_eq!(rows[0].title, "資料");
        assert_eq!(rows[0].stamp, 1704089000000);
        let v=parse(r#"{"Browser History":[{"url":"https://example.org/","title":"Page","time_usec":"1704089000456789"}]}"#).unwrap();
        assert_eq!(v[0].stamp, 1704089000456);
        assert_eq!(v[0].kind, Kind::History);
        assert!(parse(r#"{"format":"sable-transfer","version":2,"items":[]}"#).is_err());
        assert!(parse("not a transfer").is_err());
    }
    #[test]
    fn failed_library_copy_commits_archive_once_without_a_stale_preview() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let path = base.join("Library.json");
        let mut lib = Library::open(path.clone()).unwrap();
        let mut archive = Archive::default();
        archive
            .prepare(Path::new("tests/transfer-sample.json"), &lib.data)
            .unwrap();
        // Simulate an unavailable library destination without touching the archive.
        fs::create_dir(path).unwrap();
        let mut saved = vec![];
        let result = archive.apply(base, &mut lib, &mut saved).unwrap();
        assert_eq!(result.shared, None);
        assert_eq!(result.groups, 2);
        assert_eq!(session::Session::open_profile(base).unwrap().saved, saved);
        assert!(lib.data.items.is_empty());
        assert!(archive.preview.is_none());
        assert!(archive.apply(base, &mut lib, &mut saved).is_err());
        assert_eq!(saved.len(), 2);
        archive.load(base).unwrap();
        assert_eq!(archive.items.len(), result.links);
    }
    #[test]
    fn selective_transfer_keeps_local_history_private_and_deduplicates() {
        let base = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("archive-{}-{}", std::process::id(), model::now()));
        fs::create_dir_all(&base).unwrap();
        let mut lib = Library::open(base.join("Library.json")).unwrap();
        let file = Path::new("tests/transfer-sample.json");
        let mut archive = Archive::default();
        archive.load(&base).unwrap();
        archive.prepare(file, &lib.data).unwrap();
        let mut saved = vec![];
        assert_eq!(archive.preview.as_ref().unwrap().counts, [1, 2, 1, 1, 1, 1]);
        archive.preview.as_mut().unwrap().chosen[2] = false;
        let result = archive.apply(&base, &mut lib, &mut saved).unwrap();
        assert_eq!(
            (result.links, result.groups, result.shared),
            (6, 1, Some(1))
        );
        assert_eq!(saved[0].active, 1);
        assert_eq!(saved[0].color, Some(0));
        assert!(saved[0].tabs[0].pinned);
        assert!(!saved[0].tabs[1].pinned);
        assert_eq!(session::Session::open_profile(&base).unwrap().saved, saved);
        assert_eq!(lib.data.items.len(), 1);
        assert!(!lib.data.items[0].url.contains("wiki"));
        archive.load(&base).unwrap();
        archive.search(4, "science");
        assert_eq!(archive.visible.len(), 1);
        archive.prepare(file, &lib.data).unwrap();
        assert_eq!(archive.preview.as_ref().unwrap().selected(), 1);
        archive.apply(&base, &mut lib, &mut saved).unwrap();
        archive.load(&base).unwrap();
        assert!(archive.prepare(file, &lib.data).is_err());
        assert!(archive.clear(&base).is_err());
        assert_eq!(
            session::Session::open_profile(&base).unwrap().saved.len(),
            2
        );
        archive.clear(&base).unwrap();
        archive.load(&base).unwrap();
        assert!(archive.items.is_empty());
        assert_eq!(lib.data.items.len(), 1);
        assert_eq!(saved.len(), 2);
    }
}
