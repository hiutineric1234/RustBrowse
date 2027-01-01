//! Versioned bookmark and shared-tab records. A deletion participates in
//! conflict resolution just like an edit. Disk writes belong to the host.
use crate::address::{display_control, web};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LIMIT: usize = 2 * 1024 * 1024;
pub const COUNT: usize = 2000;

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

#[cfg(test)]
mod tests {
    use super::*;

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
