//! Local address-bar visits. Never put this file into the sync library, a
//! session snapshot, the import archive, or a private/Play profile.
use crate::model;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use url::Url;

pub(super) const FILE: &str = "AddressHistory.json";
pub(super) const LIMIT: usize = 256;
const MAX_FILE: u64 = 2 * 1024 * 1024;
const FORMAT: u8 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub(super) struct Visit {
    pub url: String,
    pub title: String,
    pub stamp: u64,
    pub visits: u32,
}

#[derive(Serialize, Deserialize, Clone)]
struct Data {
    version: u8,
    disabled: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    hide_popular: bool,
    recent: Vec<Visit>,
    hidden: Vec<[u8; 32]>,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            version: FORMAT,
            disabled: false,
            hide_popular: false,
            recent: vec![],
            hidden: vec![],
        }
    }
}

pub(super) fn key(url: &str) -> [u8; 32] {
    Sha256::digest(url.as_bytes()).into()
}

// Apply the same credential, sign-in and control-character checks to ALL
// sources, including imported rows and tabs restored from previous versions.
pub(super) fn allowed(url: &str) -> bool {
    normalized(url).is_some()
}

pub(super) fn normalized(url: &str) -> Option<Url> {
    if url.len() > 2048 || !model::web(url) || model::sensitive(url) {
        return None;
    }
    let parsed = Url::parse(url).ok()?;
    if parsed.as_str().len() > 2048 {
        return None;
    }
    if parsed.path().split('/').any(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "login"
                | "signin"
                | "sign-in"
                | "logout"
                | "reset"
                | "verify"
                | "verification"
                | "oauth"
                | "oauth2"
                | "authorize"
                | "callback"
                | "auth"
                | "password"
                | "recover"
                | "sso"
                | "magic-link"
        )
    }) {
        return None;
    }
    let private_param = |k: &str| {
        matches!(
            k.to_ascii_lowercase().as_str(),
            "ticket"
                | "state"
                | "samlresponse"
                | "samlrequest"
                | "session"
                | "sid"
                | "key"
                | "sig"
                | "auth"
                | "secret"
                | "access_key"
                | "token"
                | "reset_token"
                | "authkey"
                | "pass"
                | "pwd"
                | "password"
                | "code"
                | "otp"
                | "login_hint"
                | "access_token"
                | "refresh_token"
                | "id_token"
                | "nonce"
                | "credential"
        )
    };
    if parsed.query_pairs().any(|(k, _)| private_param(&k)) {
        return None;
    }
    if let Some(hash) = parsed.fragment() {
        let tail = hash.split_once('?').map_or(hash, |(_, tail)| tail);
        if url::form_urlencoded::parse(tail.as_bytes()).any(|(k, _)| private_param(&k)) {
            return None;
        }
    }
    Some(parsed)
}
fn read(path: &Path) -> io::Result<Data> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Data::default()),
        Err(e) => return Err(e),
    };
    let mut bytes = vec![];
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data: Data = serde_json::from_slice(&bytes)?;
    if data.version != FORMAT || data.recent.len() > LIMIT || data.hidden.len() > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut seen = HashSet::new();
    data.recent.retain_mut(|record| {
        let Some(url) = normalized(&record.url) else {
            return false;
        };
        record.url = url.into();
        record.title = model::clean_title(&record.title);
        seen.insert(record.url.clone())
    });
    Ok(data)
}

pub(super) struct History {
    file: Option<PathBuf>,
    data: Data,
    dirty: bool,
    pub due: Option<Instant>,
    pub unreadable: bool,
}
impl History {
    pub fn open(base: &Path, normal: bool) -> Self {
        let file = normal.then(|| base.join(FILE));
        let loaded = file.as_deref().map(read).transpose();
        let unreadable = loaded.is_err();
        let data = loaded.ok().flatten().unwrap_or_default();
        Self {
            file,
            data,
            dirty: false,
            due: None,
            unreadable,
        }
    }
    pub fn enabled(&self) -> bool {
        self.file.is_some() && !self.unreadable && !self.data.disabled
    }
    pub fn popular(&self) -> bool {
        self.enabled() && !self.data.hide_popular
    }
    pub fn records(&self) -> &[Visit] {
        &self.data.recent
    }
    pub fn hidden(&self) -> HashSet<[u8; 32]> {
        self.data.hidden.iter().copied().collect()
    }
    fn save(&self, data: &Data) -> io::Result<()> {
        let path = self
            .file
            .as_deref()
            .filter(|_| !self.unreadable)
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let bytes = serde_json::to_vec(data)?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        model::write_atomic(path, &bytes)
    }
    // Explicit removal/disable operations commit before updating the UI.
    // A failed write leaves the original and the last good in-memory state.
    fn commit(&mut self, next: Data) -> io::Result<()> {
        self.save(&next)?;
        self.data = next;
        self.dirty = false;
        self.due = None;
        Ok(())
    }
    pub fn toggle(&mut self) -> io::Result<()> {
        let mut next = self.data.clone();
        next.disabled = !next.disabled;
        self.commit(next)
    }
    pub fn toggle_popular(&mut self) -> io::Result<()> {
        if !self.enabled() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut next = self.data.clone();
        next.hide_popular = !next.hide_popular;
        self.commit(next)
    }
    pub fn clear(&mut self) -> io::Result<()> {
        let mut next = self.data.clone();
        next.recent.clear();
        self.commit(next)
    }
    pub fn forget(&mut self, url: &str) -> io::Result<()> {
        let canonical = normalized(url).ok_or(io::ErrorKind::InvalidInput)?;
        let url = canonical.as_str();
        let mut next = self.data.clone();
        next.recent.retain(|r| r.url != url);
        // A hidden bookmark, import or open tab remains intact in its own
        // source. Keep only a digest to suppress duplicate suggestions.
        let id = key(url);
        next.hidden.retain(|k| *k != id);
        next.hidden.insert(0, id);
        next.hidden.truncate(LIMIT);
        self.commit(next)
    }
    pub fn visit(&mut self, url: &str, title: &str) {
        if !self.enabled() {
            return;
        }
        let Some(canonical) = normalized(url) else {
            return;
        };
        let url = canonical.as_str();
        let mut count = 1;
        let mut name = model::clean_title(title.trim());
        if let Some(i) = self.data.recent.iter().position(|v| v.url == url) {
            let prev = self.data.recent.remove(i);
            count = prev.visits.saturating_add(1);
            if name.is_empty() {
                name = prev.title;
            }
        }
        let id = key(url);
        self.data.hidden.retain(|k| *k != id);
        self.data.recent.insert(
            0,
            Visit {
                url: url.into(),
                title: name,
                stamp: model::now(),
                visits: count,
            },
        );
        self.data.recent.truncate(LIMIT);
        self.dirty = true;
        self.due
            .get_or_insert_with(|| Instant::now() + Duration::from_millis(700));
    }
    // A title often arrives after NavigationCompleted. A title-only update
    // cannot add a record, change its rank, or recreate a forgotten URL.
    pub fn title(&mut self, url: &str, title: &str) {
        if self.enabled() && !title.trim().is_empty() {
            let Some(canonical) = normalized(url) else {
                return;
            };
            if let Some(v) = self
                .data
                .recent
                .iter_mut()
                .find(|v| v.url == canonical.as_str() && v.title.is_empty())
            {
                v.title = model::clean_title(title.trim());
                self.dirty = true;
                self.due
                    .get_or_insert_with(|| Instant::now() + Duration::from_millis(700));
            }
        }
    }
    pub fn flush(&mut self) -> io::Result<()> {
        // On errors, disarm the timer but keep unsaved visits for the next
        // write or an orderly shutdown. A locked file must not cause a loop.
        self.due = None;
        if self.dirty {
            self.save(&self.data)?;
            self.dirty = false;
        }
        Ok(())
    }
}
