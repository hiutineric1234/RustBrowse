//! Preview user-selected exports and local browser data before writing anything.
//! Imported text is never rendered as HTML. Discovery and SQLite reads live in local.
mod dialogs;
pub mod local;
use crate::{
    model::{self, Data, Entry, Library},
    session::{self, Link, Snapshot},
};
pub use dialogs::{choose, open_help};
use sable_core::transfer::{decode_archive, encode_archive, parse, MAX_BYTES};
pub use sable_core::transfer::{Item, Kind};
#[cfg(test)]
mod tests;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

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
            decode_archive(&read_file(&file)?)?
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
        let bytes = encode_archive(rows)?;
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
                layout: None,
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
        let empty = encode_archive(Vec::new())?;
        model::write_atomic(&base.join("Imported.json"), &empty).map_err(|e| e.to_string())?;
        *self = Self::default();
        Ok(())
    }
}
