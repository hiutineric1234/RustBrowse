//! Transfer formats, parsing limits and record normalization.
//!
//! Imported files can contain a mix of usable and invalid records. The host
//! normalizes each item for preview. A saved archive is stricter and must
//! validate in full before it can be replaced.
use crate::address;
use serde::{Deserialize, Serialize};

const FORMAT: &str = "sable-transfer";
const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_ITEMS: usize = 100_000;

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
    pub fn web(kind: Kind, url: &str, title: &str, group: &str) -> Self {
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
    pub fn normalize(mut self) -> Option<Self> {
        if !address::web(&self.url) {
            return None;
        }
        self.url = url::Url::parse(&self.url).ok()?.to_string();
        if !address::web(&self.url) {
            return None;
        }
        self.title = address::clean_title(self.title.trim());
        if self.title.is_empty() {
            self.title = address::host(&self.url);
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
        self.color = address::clean_title(&self.color).chars().take(16).collect();
        if self.stamp >= 253402300800000 {
            self.stamp = 0;
        }
        Some(self)
    }
    pub fn key(&self) -> (Kind, &str, &str) {
        (self.kind, &self.group, &self.url)
    }
}

#[derive(Serialize, Deserialize)]
struct FileData<T> {
    format: String,
    version: u32,
    items: T,
}

impl<T> FileData<T> {
    fn supported(&self) -> bool {
        self.format == FORMAT && self.version == VERSION
    }
}

pub fn decode_archive(text: &str) -> Result<Vec<Item>, String> {
    let data: FileData<Vec<Item>> = serde_json::from_str(text)
        .map_err(|_| "Cannot read Imported.json. Original file preserved.")?;
    if !data.supported() || data.items.len() > MAX_ITEMS {
        return Err("Unsupported archive. Original file preserved.".into());
    }
    data.items
        .into_iter()
        .map(|r| {
            r.normalize()
                .ok_or_else(|| "Invalid link in Imported.json. File preserved.".to_string())
        })
        .collect()
}

pub fn encode_archive(items: Vec<&Item>) -> Result<Vec<u8>, String> {
    if items.len() > MAX_ITEMS {
        return Err("Archive would exceed 100,000 links. Select fewer categories.".into());
    }
    let bytes = serde_json::to_vec(&FileData {
        format: FORMAT.to_owned(),
        version: VERSION,
        items,
    })
    .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err("Archive would exceed 64 MiB. Select fewer categories.".into());
    }
    Ok(bytes)
}

/// Parse a selected file for preview. The caller bounds the input and decides
/// which records may be imported before it persists any changes.
pub fn parse(text: &str) -> Result<Vec<Item>, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let unsupported =
        "Choose a Sable Transfer file, a Chromium Bookmarks file, or exported bookmarks HTML.";
    let items = if text.starts_with('<') {
        html_bookmarks(text)?
    } else if let Ok(data) = serde_json::from_str::<FileData<Vec<Item>>>(text) {
        if !data.supported() {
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
pub fn bookmark_tree(
    node: &serde_json::Value,
    path: &str,
    out: &mut Vec<Item>,
) -> Result<(), String> {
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
            pending = address::clean_title(&unescape(caption));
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
            assert!(address::sensitive(address));
        }
        assert!(!address::sensitive("https://example.org/?q=token#news"));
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
    fn saved_archive_uses_the_existing_format_and_rejects_partial_loads() {
        let empty = encode_archive(Vec::new()).unwrap();
        assert_eq!(
            empty,
            br#"{"format":"sable-transfer","version":1,"items":[]}"#
        );
        assert!(decode_archive(std::str::from_utf8(&empty).unwrap())
            .unwrap()
            .is_empty());

        let good = Item::web(Kind::Open, "https://example.org", "測試", "Window");
        let invalid = Item::web(Kind::Open, "file:///local", "Invalid", "");
        let bytes = encode_archive(vec![&good]).unwrap();
        let copy = decode_archive(std::str::from_utf8(&bytes).unwrap()).unwrap();
        assert_eq!(
            copy[0].key(),
            (Kind::Open, "Window", "https://example.org/")
        );
        assert_eq!(copy[0].title, "測試");
        let mixed = encode_archive(vec![&good, &invalid]).unwrap();
        let mixed = std::str::from_utf8(&mixed).unwrap();
        assert_eq!(
            parse(mixed)
                .unwrap()
                .into_iter()
                .filter_map(Item::normalize)
                .count(),
            1
        );
        assert!(decode_archive(mixed).is_err());
        assert!(decode_archive(r#"{"format":"sable-transfer","version":2,"items":[]}"#).is_err());
    }
}
