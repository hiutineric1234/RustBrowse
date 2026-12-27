use crate::{
    model::{web, write_atomic},
    state::Tab,
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

pub const DEFAULT: &str = "Main";
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Link {
    pub title: String,
    pub url: String,
    pub group: String,
}
impl Link {
    pub fn from_tab(t: &Tab) -> Self {
        Self {
            title: t.title.clone(),
            url: t.url.clone(),
            group: t.group.clone(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub name: String,
    pub tabs: Vec<Link>,
    pub active: usize,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Session {
    pub open: Vec<Link>,
    pub active: usize,
    pub saved: Vec<Snapshot>,
}
pub fn group_name(raw: &str) -> Option<String> {
    let name: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(36)
        .collect();
    (!name.is_empty()).then_some(name)
}
pub fn distinct(used: &[String], name: &str) -> String {
    if !used.iter().any(|n| n == name) {
        return name.to_string();
    }
    let prefix = name.chars().take(26).collect::<String>();
    for i in 2usize.. {
        let candidate = format!("{prefix} ({i})");
        if !used.contains(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}
impl Session {
    pub fn read(file: &Path) -> Result<Self, String> {
        let bytes = match fs::read(file) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let s: Session = serde_json::from_slice(&bytes)
            .map_err(|_| "Cannot read Session.json. Your saved tabs have been preserved.")?;
        if s.open
            .iter()
            .chain(s.saved.iter().flat_map(|g| g.tabs.iter()))
            .any(|link| {
                (!link.url.is_empty() && !web(&link.url))
                    || group_name(&link.group).as_ref() != Some(&link.group)
            })
            || s.saved
                .iter()
                .any(|g| g.tabs.is_empty() || group_name(&g.name).is_none())
        {
            return Err("This session contains a link or tab group Sable cannot open.".into());
        }
        Ok(s)
    }
    pub fn write(&self, file: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        write_atomic(file, &bytes).map_err(|e| e.to_string())
    }
    pub fn snapshot(&self, name: String) -> Option<Snapshot> {
        let a = self.open.get(self.active)?;
        let mut tabs = Vec::new();
        let mut active = 0;
        for (i, l) in self.open.iter().enumerate() {
            if l.group == a.group && !l.url.is_empty() {
                if i == self.active {
                    active = tabs.len();
                }
                tabs.push(l.clone());
            }
        }
        (!tabs.is_empty()).then_some(Snapshot { name, tabs, active })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn link(name: &str, url: &str) -> Link {
        Link {
            group: name.into(),
            url: url.into(),
            title: "閱讀".into(),
        }
    }
    #[test]
    fn saves_selected_group_and_recovers_session() {
        let mut s = Session {
            open: vec![
                link("News", "https://example.com"),
                link("Work", "https://example.org/"),
                link("News", "https://example.net/"),
                link("News", ""),
            ],
            active: 2,
            saved: vec![],
        };
        let b = s.snapshot("Weekend".into()).unwrap();
        assert_eq!(b.active, 1);
        assert_eq!(b.tabs.len(), 2);
        s.saved.push(b);
        let path = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("session-{}.json", std::process::id()));
        s.write(&path).unwrap();
        assert_eq!(Session::read(&path).unwrap(), s);
        s.open[1].url = "file:///Windows".into();
        s.write(&path).unwrap();
        assert!(Session::read(&path).is_err());
        let _ = fs::remove_file(path);
    }
    #[test]
    fn restored_names_are_unique() {
        assert_eq!(distinct(&["A".into(), "A (2)".into()], "A"), "A (3)");
        assert!(group_name("  ").is_none());
    }
}
