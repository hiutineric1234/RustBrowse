//! Local, opt-in discovery. Only normal profile directories and four named files qualify.
//! We open source files read-only. SQLite sees a bounded memory snapshot, never the source path.
use super::read_file;
use rusqlite::{Connection, MAIN_DB};
use sable_core::transfer::{bookmark_tree, Item, Kind, MAX_BYTES, MAX_ITEMS};
use std::{
    fs::{self, File},
    io::{Read, Seek},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
const BROWSERS: &[(&str, &str)] = &[
    ("Chrome", "Google/Chrome/User Data"),
    ("Edge", "Microsoft/Edge/User Data"),
    ("Brave", "BraveSoftware/Brave-Browser/User Data"),
    ("Vivaldi", "Vivaldi/User Data"),
    ("Chromium", "Chromium/User Data"),
];
const BOOKMARKS: [&str; 2] = ["Bookmarks", "AccountBookmarks"];
const TABLES: [&str; 2] = ["Top Sites", "History"];
const BLOCKED: &str = "Close the source browser and retry, or use Sable Transfer.";
const TOO_MANY: &str = "Too many links. Choose fewer categories with Sable Transfer.";
#[derive(Clone)]
pub struct Source {
    pub browser: &'static str,
    pub profile: String,
    pub details: String,
    root: PathBuf,
    rel: &'static str,
}

fn plain(path: &Path, dir: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.file_attributes() & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT.0
            == 0
            && if dir { m.is_dir() } else { m.is_file() }
    })
}
fn directory(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut path = root.to_owned();
    for part in rel.split('/') {
        path.push(part);
        if !plain(&path, true) {
            return None;
        }
    }
    Some(path)
}

pub fn find(root: &Path) -> Vec<Source> {
    let mut all = Vec::new();
    for &(browser, rel) in BROWSERS {
        let Some(dir) = directory(root, rel) else {
            continue;
        };
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut profiles = vec![];
        for entry in entries.flatten() {
            let Ok(profile) = entry.file_name().into_string() else {
                continue;
            };
            if profile != "Default"
                && !profile.strip_prefix("Profile ").is_some_and(|n| {
                    !n.is_empty() && n.len() <= 10 && n.bytes().all(|b| b.is_ascii_digit())
                })
            {
                continue;
            }
            let path = entry.path();
            if !plain(&path, true) {
                continue;
            }
            let found = |name: &str| plain(&path.join(name), false);
            let mut kinds = Vec::new();
            if BOOKMARKS.into_iter().any(found) {
                kinds.push("Bookmarks");
            }
            if found("History") {
                kinds.push("History");
            }
            if found("Top Sites") {
                kinds.push("Top sites");
            }
            if !kinds.is_empty() {
                profiles.push(Source {
                    browser,
                    rel,
                    profile,
                    root: root.into(),
                    details: kinds.join("   ·   "),
                });
            }
        }
        profiles.sort_by_key(|p| {
            p.profile
                .strip_prefix("Profile ")
                .and_then(|n| n.parse::<u64>().ok())
                .map(|n| n + 1)
                .unwrap_or(0)
        });
        all.extend(profiles);
    }
    all
}

impl Source {
    pub fn read(&self) -> Result<(Vec<Item>, bool), String> {
        let path = directory(&self.root, self.rel)
            .ok_or(BLOCKED)?
            .join(&self.profile);
        if !plain(&path, true) {
            return Err(BLOCKED.into());
        }
        let group = if self.profile == "Default" {
            self.browser.to_owned()
        } else {
            format!("{} {}", self.browser, self.profile)
        };
        let mut items = vec![];
        let mut unavailable = false;
        for name in BOOKMARKS.into_iter().chain(TABLES) {
            let file = path.join(name);
            if !plain(&file, false) {
                continue;
            }
            let next = if BOOKMARKS.contains(&name) {
                read_bookmarks(&file, &group)
            } else {
                database(&file, name, &group)
            };
            match next {
                Ok(records) => {
                    if items.len() + records.len() > MAX_ITEMS {
                        return Err(TOO_MANY.into());
                    }
                    items.extend(records);
                }
                Err(e) if e == TOO_MANY => return Err(e),
                Err(_) => unavailable = true,
            }
        }
        if items.is_empty() {
            return Err(if unavailable {
                BLOCKED
            } else {
                "No web links in this profile. Try Sable Transfer."
            }
            .into());
        }
        Ok((items, unavailable))
    }
}

fn read_bookmarks(file: &Path, group: &str) -> Result<Vec<Item>, String> {
    let text = read_file(file)?;
    let json: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| BLOCKED)?;
    let mut out = vec![];
    for root in json
        .get("roots")
        .and_then(|x| x.as_object())
        .ok_or(BLOCKED)?
        .values()
    {
        bookmark_tree(root, group, &mut out)?;
    }
    Ok(out)
}

// An active rollback journal or outstanding WAL makes a standalone snapshot unreliable.
fn stable(file: &Path, name: &str) -> bool {
    for suffix in ["-wal", "-journal"] {
        let side = file.with_file_name(format!("{name}{suffix}"));
        match fs::symlink_metadata(&side) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Ok(m) if plain(&side, false) => {
                if m.len() == 0 {
                    continue;
                }
                let mut tag = [0u8; 8];
                if suffix == "-wal"
                    || File::open(&side)
                        .and_then(|mut f| f.read_exact(&mut tag))
                        .is_err()
                    || tag != [0; 8]
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}
fn snapshot(file: &Path, name: &str) -> Option<Connection> {
    if !stable(file, name) {
        return None;
    }
    let mut stream = File::open(file).ok()?;
    let before = stream.metadata().ok()?;
    let size = usize::try_from(before.len()).ok()?;
    if !(512..=MAX_BYTES * 2).contains(&size) {
        return None;
    }
    let mut header = [0u8; 100];
    stream.read_exact(&mut header).ok()?;
    if !header.starts_with(b"SQLite format 3\0") || header[18..20] != [1, 1] {
        return None;
    }
    stream.rewind().ok()?;
    let mut db = Connection::open_in_memory().ok()?;
    db.deserialize_read_exact(MAIN_DB, &mut stream, size, true)
        .ok()?;
    let mut after_header = [0u8; 100];
    let after = stream.metadata().ok()?;
    stream.rewind().ok()?;
    stream.read_exact(&mut after_header).ok()?;
    if after.len() != before.len()
        || after.modified().ok()? != before.modified().ok()?
        || after_header != header
        || !stable(file, name)
    {
        return None;
    }
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY; PRAGMA query_only=ON;")
        .ok()?;
    let check: String = db
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .ok()?;
    (check == "ok").then_some(db)
}

fn database(file: &Path, name: &str, group: &str) -> Result<Vec<Item>, String> {
    let db = snapshot(file, name).ok_or(BLOCKED)?;
    let (table, kind, sql) = if name == "History" {
        (
            "urls",
            Kind::History,
            "SELECT url, title, last_visit_time, visit_count FROM urls
         WHERE hidden=0 AND visit_count>0 AND last_visit_time>0
         AND (url LIKE 'https://%' OR url LIKE 'http://%') AND length(url)<=4096
         ORDER BY last_visit_time DESC LIMIT ?1",
        )
    } else {
        ("top_sites",Kind::Top,
        "SELECT url, title, 0, 0 FROM top_sites WHERE length(url)<=4096 ORDER BY url_rank LIMIT ?1")
    };
    let regular=db.query_row("SELECT count(*) FROM pragma_table_list WHERE schema='main' AND type='table' AND name=?1",[table],|r|r.get::<_,u32>(0)).map_err(|_|BLOCKED)?;
    if regular != 1 {
        return Err(BLOCKED.into());
    }
    let mut query = db.prepare(sql).map_err(|_| BLOCKED)?;
    let mut rows = query.query([(MAX_ITEMS + 1) as i64]).map_err(|_| BLOCKED)?;
    let mut out = vec![];
    let mut bytes = 0usize;
    while let Some(row) = rows.next().map_err(|_| BLOCKED)? {
        if out.len() >= MAX_ITEMS {
            return Err(TOO_MANY.into());
        }
        let Ok(url) = row.get_ref(0).and_then(|v| v.as_str().map_err(Into::into)) else {
            continue;
        };
        let title = row
            .get_ref(1)
            .ok()
            .and_then(|v| v.as_str().ok())
            .unwrap_or("");
        let mut item = Item::web(kind, url, &crate::model::clean_title(title), group);
        item.stamp = (row.get::<_, i64>(2).unwrap_or(0).max(0) as u64 / 1000)
            .saturating_sub(11_644_473_600_000);
        item.visits = row.get::<_, i64>(3).unwrap_or(0).max(0) as u64;
        bytes += item.url.len() + item.title.len() + item.group.len();
        if bytes > MAX_BYTES {
            return Err(TOO_MANY.into());
        }
        out.push(item);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Data, Library};
    use crate::transfer::{Archive, Input};
    #[test]
    fn ordinary_profiles_only_and_source_files_unchanged() {
        let parent =
            crate::private::Scratch::new(&std::env::current_dir().unwrap().join("target")).unwrap();
        let root = parent.path();
        let browser = root.join("Google/Chrome/User Data");
        let dir = browser.join("Profile 2");
        fs::create_dir_all(&dir).unwrap();
        for name in [
            "Guest Profile",
            "System Profile",
            "Profile abc",
            "Incognito",
            "Profile 2.bak",
        ] {
            let foreign = browser.join(name);
            fs::create_dir_all(&foreign).unwrap();
            fs::write(foreign.join("History"), "ignore").unwrap();
        }
        let json = r#"{"roots":{"bar":{"name":"Reading","children":[{"url":"https://example.org/","name":"Sample"}]}}}"#;
        for name in BOOKMARKS {
            fs::write(dir.join(name), json).unwrap();
        }
        let history = dir.join("History");
        Connection::open(&history).unwrap().execute_batch("CREATE TABLE urls(url,title,last_visit_time,visit_count,hidden);
        INSERT INTO urls VALUES('https://example.org/a','資料',11644473602100000,3,0),('file:///ignored','Local',1000,1,0),
        ('https://example.org/b','Hidden',123,3,1),('https://example.org/?token=test','Excluded',222,1,0);").unwrap();
        Connection::open(dir.join("Top Sites"))
            .unwrap()
            .execute_batch(
                "CREATE TABLE top_sites(url,title,url_rank);
        INSERT INTO top_sites VALUES('https://example.net/','Top',0);",
            )
            .unwrap();
        let before = fs::read(&history).unwrap();
        let mut sources = find(root);
        assert_eq!(sources.len(), 1);
        let src = sources.pop().unwrap();
        let dest = root.join("Sable");
        fs::create_dir(&dest).unwrap();
        let mut a = Input::Browser(src.clone())
            .review(dest.clone(), Data::default())
            .unwrap()
            .join()
            .unwrap()
            .unwrap();
        let preview = a.preview.as_mut().unwrap();
        assert_eq!(preview.counts, [1, 0, 0, 1, 0, 1]);
        assert_eq!(preview.skipped, 2);
        assert!(!a.unavailable);
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
        let mut lib = Library::open(dest.join("Library.json")).unwrap();
        let mut groups = vec![];
        a.apply(&dest, &mut lib, &mut groups).unwrap();
        let mut imported = Archive::default();
        imported.load(&dest).unwrap();
        assert_eq!(imported.items.len(), 3);
        let visit = imported
            .items
            .iter()
            .find(|i| i.kind == Kind::History)
            .unwrap();
        assert_eq!(visit.stamp, 2100);
        assert_eq!(visit.visits, 3);
        assert_eq!(visit.title, "資料");
        assert_eq!(lib.data.items.len(), 1);
        assert!(groups.is_empty());
        assert_eq!(fs::read(history).unwrap(), before);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
        // A busy profile can still offer bookmarks. Never follow its WAL.
        fs::write(dir.join("History-wal"), b"busy").unwrap();
        let (items, unavailable) = src.read().unwrap();
        assert!(unavailable);
        assert!(!items.iter().any(|i| i.kind == Kind::History));
        assert!(items.iter().any(|i| i.kind == Kind::Bookmark));
    }
}
