use crate::{
    model::{web, write_atomic},
    state::Tab,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

pub const DEFAULT: &str = "Main";
/// `Main` is the legacy label for loose tabs. Only named groups have a
/// header. Styles are per space, so the same name can be used independently.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GroupStyle {
    pub space: u32,
    pub name: String,
    pub color: u8,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub collapsed: bool,
}
// Keep serialized indices stable when adding swatches.
pub const GROUP_COLORS: [&str; 9] = [
    "green", "blue", "purple", "pink", "orange", "yellow", "grey", "red", "cyan",
];
pub const PALETTE_SIZE: u8 = GROUP_COLORS.len() as u8;

impl GroupStyle {
    pub fn default_color(name: &str) -> u8 {
        // Give legacy groups a stable accent even when their order changes.
        let seed = name
            .chars()
            .fold(0u32, |n, c| n.wrapping_mul(31).wrapping_add(c as u32));
        (seed % PALETTE_SIZE as u32) as u8
    }
    pub fn initial(space: u32, name: &str) -> Self {
        Self {
            space,
            name: name.into(),
            color: Self::default_color(name),
            collapsed: false,
        }
    }
}

/// Space IDs are stable across renames. Older sessions belong to space 0.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Space {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub color: u8,
}
impl Space {
    pub fn initial() -> Vec<Self> {
        vec![Self {
            id: 0,
            name: "Personal".into(),
            color: 0,
        }]
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Link {
    #[serde(default)]
    pub space: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub last_in_space: bool,
    pub title: String,
    pub url: String,
    pub group: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_choice: Option<crate::model::Engine>,
}
impl Link {
    pub fn from_tab(t: &Tab) -> Self {
        // A blank popup is a live WebView, never a restorable address. Do
        // not replay long transient redirects or common sign-in callbacks.
        let blank = (!t.url.is_empty() && !web(&t.url))
            || (t.opener.is_some() && crate::model::sensitive(&t.url));
        Self {
            title: if blank {
                "New tab".into()
            } else {
                t.title.clone()
            },
            url: if blank { String::new() } else { t.url.clone() },
            space: t.space,
            pinned: t.pinned,
            last_in_space: t.last_in_space,
            group: t.group.clone(),
            engine_choice: t.engine_choice,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
    /// Local tab indices, never live controller IDs or Play credentials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<sable_core::split::Node>,
    pub tabs: Vec<Link>,
    pub active: usize,
}
/// Positions are indices in this session's open array. The window converts
/// them to stable tab identities and never serializes WebView handles.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct CanvasView {
    pub enabled: bool,
    pub pair: bool,
    #[serde(skip_serializing_if = "sable_core::canvas::Sizes::automatic")]
    pub sizes: sable_core::canvas::Sizes,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<u64>,
}
pub type CanvasViews = std::collections::BTreeMap<u32, CanvasView>;

/// Canvas keeps several browser tabs behind one pane. On disk every ID in
/// this record is a position in Session.open, never a renderer ticket.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct CanvasStack {
    pub space: u32,
    pub tabs: Vec<u64>,
    pub active: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<(u64, u64)>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Session {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub canvas: CanvasViews,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stacks: Vec<CanvasStack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_styles: Vec<GroupStyle>,
    #[serde(default = "Space::initial")]
    pub spaces: Vec<Space>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub layouts: sable_core::split::Layouts,
    /// Other split sets remain grouped while browsing a different tab.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub background_layouts: Vec<(u32, sable_core::split::Node)>,
    pub open: Vec<Link>,
    pub active: usize,
    pub saved: Vec<Snapshot>,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            canvas: CanvasViews::new(),
            stacks: Vec::new(),
            spaces: Space::initial(),
            group_styles: vec![],
            layouts: Default::default(),
            background_layouts: Vec::new(),
            open: vec![],
            active: 0,
            saved: vec![],
        }
    }
}
pub fn group_name(raw: &str) -> Option<String> {
    let name: String = raw
        .trim()
        .chars()
        .filter(|&c| !crate::model::display_control(c))
        .take(36)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}
pub fn distinct(used: &[String], name: &str) -> String {
    unique_name(name, |s| used.iter().any(|n| n == s))
}
pub fn reserve_name(used: &mut std::collections::HashSet<String>, name: &str) -> String {
    let name = unique_name(name, |s| used.contains(s));
    used.insert(name.clone());
    name
}
fn unique_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let prefix = name.chars().take(26).collect::<String>();
    for i in 2usize.. {
        let candidate = format!("{prefix} ({i})");
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}
pub const PENDING: &str = "PendingGroups.json";

#[derive(Serialize, Deserialize)]
struct Recovery {
    #[serde(flatten)]
    session: Session,
    // Old recovery files stored the session alone.
    #[serde(default)]
    archive_digest: Option<String>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn archive_matches(base: &Path, expected: &str) -> Result<bool, String> {
    let mut file = match fs::File::open(base.join("Imported.json")) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hash.finalize()) == expected)
}

pub fn require_saved_groups(base: &Path) -> Result<(), String> {
    if base.join(PENDING).try_exists().map_err(|e| e.to_string())? {
        return Err(
            "A previous import is awaiting recovery. Reopen Sable before changing the archive."
                .into(),
        );
    }
    Ok(())
}
impl Session {
    /// An import affects both the archive and the session. Recover only saved
    /// snapshots if a previous session write was interrupted or superseded.
    pub fn open_profile(base: &Path) -> Result<Self, String> {
        let file = base.join("Session.json");
        let mut session = Self::read(&file)?;
        let pending = base.join(PENDING);
        if !pending.try_exists().map_err(|e| e.to_string())? {
            return Ok(session);
        }
        let bytes = fs::read(&pending).map_err(|e| e.to_string())?;
        let record: Recovery =
            serde_json::from_slice(&bytes).map_err(|_| "Cannot read the import recovery file.")?;
        let queued = record.session;
        queued.validate()?;
        if let Some(digest) = record.archive_digest {
            if !archive_matches(base, &digest)? {
                // Interrupted before the archive was committed. Keep the old session.
                fs::remove_file(pending).map_err(|e| e.to_string())?;
                return Ok(session);
            }
        }
        if !queued.open.is_empty() || queued.saved.len() > 2000 {
            return Err("Invalid pending groups. Your session was preserved.".into());
        }
        let n = session.saved.len();
        for mut group in queued.saved {
            // Replay is idempotent even if recovery previously resolved a
            // name collision and the process exited before removing the file.
            let original = group.name.clone();
            let prefix = original.chars().take(26).collect::<String>();
            for i in 1usize.. {
                if i > 1 {
                    group.name = format!("{prefix} ({i})");
                }
                if session.saved.contains(&group) {
                    break;
                }
                if !session.saved.iter().any(|g| g.name == group.name) {
                    session.saved.push(group);
                    break;
                }
            }
        }
        if n != session.saved.len() {
            session.write(&file)?;
        }
        fs::remove_file(pending).map_err(|e| e.to_string())?;
        Ok(session)
    }
    pub fn publish_import(base: &Path, archive: &[u8], groups: &[Snapshot]) -> Result<(), String> {
        require_saved_groups(base)?;
        let pending = base.join(PENDING);
        if !groups.is_empty() {
            let entry = Recovery {
                session: Self {
                    saved: groups.to_vec(),
                    ..Default::default()
                },
                archive_digest: Some(digest(archive)),
            };
            entry.session.validate()?;
            let bytes = serde_json::to_vec(&entry).map_err(|e| e.to_string())?;
            write_atomic(&pending, &bytes).map_err(|e| e.to_string())?;
        }
        if let Err(error) = write_atomic(&base.join("Imported.json"), archive) {
            if !groups.is_empty() {
                let _ = fs::remove_file(pending);
            }
            return Err(error.to_string());
        }
        Ok(())
    }
    pub fn read(file: &Path) -> Result<Self, String> {
        let bytes = match fs::read(file) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut s: Session = serde_json::from_slice(&bytes)
            .map_err(|_| "Cannot read Session.json. Your saved tabs have been preserved.")?;
        s.validate()?;
        // Styling metadata is optional. An orphan or a repeated style must
        // never prevent recovery of otherwise valid tabs.
        let open: std::collections::HashSet<_> = s
            .open
            .iter()
            .filter(|l| l.group != DEFAULT)
            .map(|l| (l.space, l.group.as_str()))
            .collect();
        let mut seen = std::collections::HashSet::new();
        s.group_styles.retain(|g| {
            open.contains(&(g.space, g.name.as_str())) && seen.insert((g.space, g.name.clone()))
        });
        Ok(s)
    }
    fn validate(&self) -> Result<(), String> {
        let mut ids = std::collections::HashSet::new();
        if self.spaces.is_empty()
            || self
                .spaces
                .iter()
                .any(|s| !ids.insert(s.id) || group_name(&s.name).as_ref() != Some(&s.name))
            || self.open.iter().any(|t| !ids.contains(&t.space))
        {
            return Err(
                "Cannot read the saved spaces. Your original session has been preserved.".into(),
            );
        }
        if self
            .open
            .iter()
            .chain(self.saved.iter().flat_map(|g| g.tabs.iter()))
            .any(|link| {
                (!link.url.is_empty() && !web(&link.url))
                    || group_name(&link.group).as_ref() != Some(&link.group)
            })
            || self
                .saved
                .iter()
                .any(|g| g.tabs.is_empty() || group_name(&g.name).as_ref() != Some(&g.name))
        {
            return Err("This session contains a link or tab group Sable cannot open.".into());
        }
        Ok(())
    }
    pub fn write(&self, file: &Path) -> Result<(), String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        write_atomic(file, &bytes).map_err(|e| e.to_string())
    }
    pub fn snapshot(&self, name: String) -> Option<Snapshot> {
        let a = self.open.get(self.active)?;
        let mut tabs = Vec::new();
        let mut active = 0;
        for (i, l) in self.open.iter().enumerate() {
            if l.space == a.space && l.group == a.group && !l.url.is_empty() {
                if i == self.active {
                    active = tabs.len();
                }
                // A saved group can be reopened in any space.
                tabs.push(Link {
                    space: 0,
                    last_in_space: false,
                    ..l.clone()
                });
            }
        }
        let color = (a.group != DEFAULT).then(|| {
            self.group_styles
                .iter()
                .find(|g| g.space == a.space && g.name == a.group)
                .map_or_else(|| GroupStyle::initial(a.space, &a.group).color, |g| g.color)
        });
        (!tabs.is_empty()).then_some(Snapshot {
            layout: None,
            name,
            color,
            tabs,
            active,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn link(name: &str, url: &str) -> Link {
        Link {
            group: name.into(),
            engine_choice: None,
            url: url.into(),
            title: "閱讀".into(),
            ..Default::default()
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
            ..Default::default()
        };
        let b = s.snapshot("Weekend".into()).unwrap();
        assert_eq!(b.active, 1);
        assert_eq!(b.tabs.len(), 2);
        s.saved.push(b);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Session.json");
        s.write(&path).unwrap();
        assert_eq!(Session::read(&path).unwrap(), s);
        let valid = fs::read(&path).unwrap();
        s.open[1].url = "file:///Windows".into();
        assert!(s.write(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), valid);
        // A damaged or externally edited file must still be rejected on load.
        let invalid = serde_json::to_vec(&s).unwrap();
        fs::write(&path, &invalid).unwrap();
        assert!(Session::read(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), invalid);
    }
    #[test]
    fn recover_only_missing_imports_preserves_active_tab_and_user_saved_groups() {
        let dir =
            crate::private::Scratch::new(&std::env::current_dir().unwrap().join("target")).unwrap();
        let s = Session {
            open: vec![
                link("Main", "https://example.com/"),
                link("Main", "https://example.net/"),
            ],
            active: 1,
            saved: vec![],
            ..Default::default()
        };
        let own = s.snapshot("Personal".into()).unwrap();
        let imported = s.snapshot("Imported".into()).unwrap();
        let mut old = s.clone();
        old.saved.push(own.clone());
        old.write(&dir.path().join("Session.json")).unwrap();
        // An older version may have left a plain Session as its recovery file.
        Session {
            saved: vec![own.clone(), imported.clone()],
            ..Default::default()
        }
        .write(&dir.path().join(PENDING))
        .unwrap();
        let restored = Session::open_profile(dir.path()).unwrap();
        assert_eq!(restored.open, s.open);
        assert_eq!(restored.active, 1);
        assert_eq!(restored.saved, vec![own, imported]);
        assert!(!dir.path().join(PENDING).exists());
        assert_eq!(restored, Session::open_profile(dir.path()).unwrap());
    }
    #[test]
    fn interrupted_publication_never_mixes_the_wrong_archive_or_repeats_groups() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let old = Snapshot {
            layout: None,
            name: "Group".into(),
            color: None,
            tabs: vec![link("Main", "https://one.example/")],
            active: 0,
        };
        let imported = Snapshot {
            layout: None,
            name: "Group".into(),
            color: None,
            tabs: vec![link("Main", "https://two.example/")],
            active: 0,
        };
        let saved = Session {
            saved: vec![old],
            ..Default::default()
        };
        saved.write(&base.join("Session.json")).unwrap();
        Session::publish_import(base, b"new", std::slice::from_ref(&imported)).unwrap();
        let journal = fs::read(base.join(PENDING)).unwrap();
        assert!(Session::publish_import(base, b"other", &[]).is_err());
        assert_eq!(fs::read(base.join("Imported.json")).unwrap(), b"new");
        // Simulate exit between the journal and archive replaces.
        fs::write(base.join("Imported.json"), b"old").unwrap();
        assert_eq!(saved, Session::open_profile(base).unwrap());
        Session::publish_import(base, b"new", &[imported]).unwrap();
        let once = Session::open_profile(base).unwrap();
        assert_eq!(once.saved.len(), 2);
        assert_eq!(once.saved[1].name, "Group (2)");
        // Simulate exit after saving Session.json but before acknowledging it.
        fs::write(base.join(PENDING), journal).unwrap();
        assert_eq!(Session::open_profile(base).unwrap(), once);
        assert!(!base.join(PENDING).exists());
    }

    #[test]
    fn group_name_at_a_space_boundary_roundtrips_and_invalid_updates_are_rejected() {
        let base = tempfile::tempdir().unwrap();
        let path = base.path().join("Session.json");
        let label = "中".repeat(35);
        let clean = group_name(&format!("{label} end")).unwrap();
        assert_eq!(clean, label);
        let mut session = Session {
            open: vec![link(&clean, "https://example.org/")],
            ..Default::default()
        };
        session.write(&path).unwrap();
        let old = Session::read(&path).unwrap();
        assert_eq!(old, session);
        session.open[0].url = "file:///local".into();
        assert!(session.write(&path).is_err());
        assert_eq!(Session::read(&path).unwrap(), old);
    }
    #[test]
    fn sessions_before_spaces_stay_readable_and_snapshots_do_not_mix_spaces() {
        let raw = br#"{"open":[{"title":"Old","url":"https://example.org/","group":"Main","engine_choice":"Chromium"}],"active":0,"saved":[]}"#;
        let mut s: Session = serde_json::from_slice(raw).unwrap();
        s.validate().unwrap();
        assert_eq!(s.spaces, Space::initial());
        assert_eq!(s.open[0].space, 0);
        assert!(!s.open[0].pinned);
        s.spaces.push(Space {
            id: 4,
            name: "工作".into(),
            color: 2,
        });
        s.open.push(Link {
            space: 4,
            pinned: true,
            last_in_space: true,
            ..link("Main", "https://example.net/")
        });
        s.active = 1;
        let snapshot = s.snapshot("Reading".into()).unwrap();
        assert_eq!(snapshot.tabs.len(), 1);
        assert_eq!(snapshot.tabs[0].space, 0);
        assert!(snapshot.tabs[0].pinned && !snapshot.tabs[0].last_in_space);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Session.json");
        s.write(&path).unwrap();
        assert_eq!(Session::read(&path).unwrap(), s);
        s.spaces.pop();
        assert!(s.write(&path).is_err());
        s.spaces.push(s.spaces[0].clone());
        assert!(s.validate().is_err());
        assert_eq!(Session::read(&path).unwrap().spaces[1].name, "工作");
    }
    #[test]
    fn old_sessions_and_stale_styles_never_hide_loose_or_unrelated_tabs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Session.json");
        let mut s = Session {
            open: vec![link(DEFAULT, ""), link("News", "https://example.org/")],
            active: 1,
            ..Default::default()
        };
        let mut news = GroupStyle::initial(0, "News");
        news.collapsed = true;
        news.color = 4;
        s.group_styles = vec![
            news.clone(),
            GroupStyle::initial(0, "News"),
            GroupStyle::initial(1, "News"),
            GroupStyle::initial(0, "Closed"),
            GroupStyle::initial(0, DEFAULT),
        ];
        s.write(&path).unwrap();
        let clean = Session::read(&path).unwrap();
        assert_eq!(clean.group_styles, [news]);
        assert_eq!(clean.open, s.open);
        assert_eq!(clean.snapshot("Later".into()).unwrap().color, Some(4));
    }
    #[test]
    fn restored_names_are_unique() {
        assert_eq!(distinct(&["A".into(), "A (2)".into()], "A"), "A (3)");
        assert!(group_name("  ").is_none());
    }
}
