//! Address suggestions use only local, already available browser data.
//! Build normalized text once per editor interaction, never per keystroke.
use super::{store, Kind};
use crate::{model, state::finder, transfer};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    path::Path,
};
use url::Url;
mod popular;

pub(super) const IMPORT_LIMIT: usize = 4096;
const IMPORT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub url: String,
    pub title: String,
    pub display: String,
    pub kind: Kind,
}
pub(super) struct Candidate {
    row: Row,
    text: String,
    stamp: u64,
    visits: u64,
    id: [u8; 32],
}

fn search_label(url: &Url) -> Option<String> {
    let host = url
        .host_str()?
        .strip_prefix("www.")
        .unwrap_or(url.host_str()?);
    if !matches!(
        (host, url.path()),
        (
            "google.com" | "google.com.hk" | "bing.com" | "search.brave.com",
            "/search"
        ) | ("duckduckgo.com", "/")
    ) {
        return None;
    }
    url.query_pairs().find_map(|(k, v)| {
        let query = model::clean_title(v.trim());
        (k == "q" && !query.is_empty()).then_some(query)
    })
}
fn bare(s: &str) -> &str {
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    s.strip_prefix("www.").unwrap_or(s)
}

pub(super) fn providers() -> impl Iterator<Item = Candidate> {
    model::Search::ALL.into_iter().filter_map(|search| {
        let host = model::host(search.base());
        let domain = host.strip_prefix("www.").unwrap_or(&host);
        Candidate::new(
            &format!("https://{domain}/"),
            search.label(),
            Kind::Shortcut,
            0,
            0,
        )
    })
}

// Only complete a literal prefix of the visible destination. Never copy an
// undisplayed query, fragment, sign-in parameter, or a match in the page title.
pub(super) fn suffix<'a>(typed: &str, row: &'a Row) -> Option<&'a str> {
    if typed.is_empty()
        || !typed.is_ascii()
        || typed.chars().any(char::is_whitespace)
        || row.url.contains(['?', '#'])
    {
        return None;
    }
    let lower = typed.to_ascii_lowercase();
    let input = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    if input.is_empty() {
        return None;
    }
    let scheme = if row.url.starts_with("https://") {
        "https://"
    } else {
        "http://"
    };
    if lower.contains("://") && !lower.starts_with(scheme) {
        return None;
    }
    let original = row.url.strip_prefix(scheme)?.trim_end_matches('/');
    let host_path = original;
    let index = input.len();
    let prefix = host_path.get(..index)?;
    let path = prefix.find('/').unwrap_or(index);
    let typed_part = &typed[typed.len() - index..];
    if !prefix[..path].eq_ignore_ascii_case(&typed_part[..path])
        || prefix[path..] != typed_part[path..]
        || prefix.len() == host_path.len()
    {
        return None;
    }
    Some(&host_path[index..])
}
impl Candidate {
    pub fn new(url: &str, title: &str, mut kind: Kind, stamp: u64, visits: u64) -> Option<Self> {
        let parsed = store::normalized(url)?;
        // Label the actual destination, even when a document supplies a
        // misleading title. Avoid exposing arbitrary query strings here.
        let display = finder::address(parsed.as_str())
            .trim_start_matches("https://")
            .trim_end_matches('/')
            .to_owned();
        let mut label = model::clean_title(finder::title(title.trim()));
        if let Some(q) = search_label(&parsed) {
            if matches!(kind, Kind::Recent | Kind::Imported) {
                kind = Kind::Search
            }
            label = q;
        }
        if label.is_empty() || label == "New tab" {
            label = parsed.host_str()?.to_owned();
        }
        let text = format!("{}\n{}", bare(&display), label).to_lowercase();
        let url: String = parsed.into();
        let id = store::key(&url);
        Some(Self {
            row: Row {
                url,
                title: label,
                display,
                kind,
            },
            text,
            stamp,
            visits,
            id,
        })
    }
    fn score(&self, query: &str, words: &[&str]) -> Option<u8> {
        if query.is_empty() {
            return match self.row.kind {
                Kind::Bookmark | Kind::Shortcut | Kind::Popular => None,
                Kind::Tab(_) => Some(1),
                _ => Some(2),
            };
        }
        let (addr, title) = self.text.split_once('\n')?;
        let addr = bare(addr);
        if addr == query || title == query {
            return Some(8);
        }
        if addr.starts_with(query) {
            // A full origin can be completed safely. Prefer it to a deep
            // link or a previous search with hidden query parameters.
            return Some(
                if !addr.contains('/')
                    && !self.row.url.contains(['?', '#'])
                    && self.row.display.to_ascii_lowercase().starts_with(query)
                {
                    7
                } else {
                    6
                },
            );
        }
        if title.starts_with(query) {
            return Some(5);
        }
        if addr.contains(query) || title.contains(query) {
            return Some(4);
        }
        (words.len() > 1 && words.iter().all(|w| self.text.contains(w))).then_some(3)
    }
}
pub(super) fn imported(base: &Path) -> Vec<Candidate> {
    let mut archive = transfer::Archive::default();
    if archive.load(base).is_err() {
        return vec![];
    }
    archive.items.retain(|item| {
        matches!(
            item.kind,
            transfer::Kind::History
                | transfer::Kind::Bookmark
                | transfer::Kind::Top
                | transfer::Kind::Recent
        )
    });
    archive.items.sort_by_key(|r| Reverse((r.stamp, r.visits)));
    let mut budget = IMPORT_BYTES;
    let now = model::now();
    let mut seen = HashSet::new();
    archive
        .items
        .into_iter()
        .filter_map(|r| {
            Candidate::new(
                &r.url,
                &r.title,
                if r.kind == transfer::Kind::Bookmark {
                    Kind::Bookmark
                } else {
                    Kind::Imported
                },
                r.stamp.min(now),
                r.visits,
            )
        })
        .filter(|c| seen.insert((c.id, c.row.kind == Kind::Bookmark)))
        .take_while(|c| {
            let cost = std::mem::size_of::<Candidate>()
                + c.row.url.capacity()
                + c.row.title.capacity()
                + c.row.display.capacity()
                + c.text.capacity();
            if cost > budget {
                return false;
            }
            budget -= cost;
            true
        })
        .take(IMPORT_LIMIT)
        .collect()
}

// Match the displayed spelling first, then tentative readings or characters
// offered by the focused input method. No candidate ever becomes an action.
pub(super) fn matching<'a>(
    pool: impl Iterator<Item = &'a Candidate> + Clone,
    input: &crate::edit::preedit::Query,
    hidden: &HashSet<[u8; 32]>,
    limit: usize,
    include_popular: bool,
) -> Vec<Row> {
    let mut rows = best(pool.clone(), &input.text, hidden, limit, include_popular);
    if input.composing {
        for value in &input.alternatives {
            if rows.len() >= limit {
                break;
            }
            for row in best(pool.clone(), value, hidden, limit, include_popular) {
                if !rows.iter().any(|r| r.url == row.url) {
                    rows.push(row)
                }
                if rows.len() == limit {
                    break;
                }
            }
        }
    }
    rows
}

// Reuse an existing tab where possible. A URL can also occur in recent
// visits and in an import, so choose the strongest match before deduplication.
pub(super) fn best<'a>(
    pool: impl Iterator<Item = &'a Candidate>,
    input: &str,
    hidden: &HashSet<[u8; 32]>,
    limit: usize,
    include_popular: bool,
) -> Vec<Row> {
    let normalized = input.trim().to_lowercase();
    let query = bare(&normalized).trim_end_matches('/');
    if limit == 0 || query.len() > 1024 || (!normalized.is_empty() && query.is_empty()) {
        return vec![];
    }
    // Only matching roots get an alias score. A tab, bookmark, shortcut or
    // real visit at the same root inherits it and outranks the fallback.
    let mut roots = HashMap::new();
    let mut defaults = Vec::new();
    if include_popular && !query.is_empty() {
        for (site, score) in popular::hits(query, hidden) {
            let id = site.candidate.id;
            roots.insert(id, (id, score));
            if let Some(other) = site.alternate {
                roots.insert(other, (id, score));
            }
            defaults.push(&site.candidate);
        }
    }
    let words: Vec<_> = query.split_whitespace().collect();
    let mut scored = Vec::new();
    let mut open = HashMap::new();
    for (i, c) in pool.chain(defaults).enumerate() {
        if !hidden.is_empty() && hidden.contains(&c.id) {
            continue;
        }
        if let Kind::Tab(id) = c.row.kind {
            open.entry(c.id).or_insert(id);
        }
        let site = roots.get(&c.id);
        let score = if c.row.kind == Kind::Popular {
            site.map(|&(_, score)| score)
        } else {
            c.score(query, &words).max(site.map(|&(_, score)| score))
        };
        if let Some(score) = score {
            let rank = if query.is_empty() {
                (score, 0, c.stamp, c.visits, Reverse(i))
            } else {
                (
                    score,
                    match c.row.kind {
                        Kind::Tab(_) => 5,
                        Kind::Recent | Kind::Search => 4,
                        Kind::Bookmark => 3,
                        Kind::Imported => 2,
                        Kind::Shortcut => 1,
                        Kind::Popular => 0,
                    },
                    c.stamp,
                    c.visits,
                    Reverse(i),
                )
            };
            scored.push((rank, c));
        }
    }
    let mut result = Vec::with_capacity(limit);
    let mut seen = HashSet::new();
    // The list has at most seven visible rows. Pull only the best candidates
    // instead of sorting every imported entry on each input change.
    while !scored.is_empty() && result.len() < limit {
        let take = limit.min(scored.len());
        if take < scored.len() {
            scored.select_nth_unstable_by_key(take, |(key, _)| Reverse(*key));
        }
        scored[..take].sort_unstable_by_key(|(key, _)| Reverse(*key));
        for (_, c) in scored.drain(..take) {
            let root = roots.get(&c.id).map_or(c.id, |&(id, _)| id);
            if !seen.insert(root) {
                continue;
            }
            let mut row = c.row.clone();
            if let Some(id) = open.get(&c.id) {
                row.kind = Kind::Tab(*id)
            }
            result.push(row);
            if result.len() == limit {
                break;
            }
        }
    }
    result
}
