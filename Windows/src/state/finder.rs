//! A popup over the live browser. Only the query and matching tab IDs live
//! here. Searching never switches Spaces, wakes a renderer or writes history.
use super::*;
use std::collections::HashMap;

pub const ROW: i32 = 55;
pub const FIRST: i32 = 115;
const FOOTER: i32 = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Move(i32),
    Page(i32),
    Pick(u64),
    Enter,
    Clear,
}

#[derive(Default)]
pub struct Finder {
    query: String,
    pub ids: Vec<u64>,
    pub cursor: usize,
}

pub fn address(url: &str) -> &str {
    // Avoid exposing query strings and fragments in the switcher.
    let clean = url.split(['?', '#']).next().unwrap_or_default();
    let Some((scheme, rest)) = clean.split_once("://") else {
        return "";
    };
    if (!scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http"))
        || rest
            .split('/')
            .next()
            .is_none_or(|host| host.is_empty() || host.contains('@'))
    {
        return "";
    }
    clean
}

pub fn title(raw: &str) -> &str {
    // Chromium can supply the full URL as a fallback document title.
    if raw.split_once("://").is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")
    }) {
        return address(raw);
    }
    raw
}

const START: &str = "Start page";

impl Tab {
    pub(crate) fn display_title(&self) -> &str {
        if self.url.is_empty() {
            return START;
        }
        let name = title(&self.title).trim();
        if name.is_empty() {
            "Untitled"
        } else {
            name
        }
    }
}

fn score(title: &str, url: &str, group: &str, space: &str, query: &str) -> Option<u8> {
    if query.is_empty() {
        return Some(0);
    }
    let title = if url.is_empty() {
        // Match both the visible label and the action people used to open it.
        format!("{START} New tab").to_lowercase()
    } else {
        self::title(title).trim().to_lowercase()
    };
    if title == query {
        return Some(0);
    }
    if title.starts_with(query) {
        return Some(1);
    }
    if title.contains(query) {
        return Some(2);
    }
    let url = address(url).to_lowercase();
    if url.contains(query) {
        return Some(3);
    }
    let group = if group == session::DEFAULT {
        "Ungrouped"
    } else {
        group
    }
    .to_lowercase();
    if group == query || space == query {
        return Some(4);
    }
    query
        .split_whitespace()
        .all(|word| [&title, &url, &group].iter().any(|s| s.contains(word)) || space.contains(word))
        .then_some(5)
}

impl Finder {
    fn filter(&mut self, tabs: &[Tab], spaces: &[session::Space], sel: usize, preserve: bool) {
        let previous = preserve
            .then(|| self.ids.get(self.cursor).copied())
            .flatten();
        let spaces: HashMap<_, _> = spaces
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id, (i, s.name.to_lowercase())))
            .collect();
        let active = &tabs[sel];
        let mut matches: Vec<_> = tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let (order, space) = spaces.get(&t.space)?;
                let rank = score(t.display_title(), &t.url, &t.group, space, &self.query)?;
                Some((
                    (
                        rank,
                        i != sel,
                        t.space != active.space,
                        *order,
                        !t.pinned,
                        i,
                    ),
                    t.id,
                ))
            })
            .collect();
        matches.sort_unstable_by_key(|m| m.0);
        self.ids = matches.into_iter().map(|m| m.1).collect();
        self.cursor = previous
            .and_then(|id| self.ids.iter().position(|&i| i == id))
            .unwrap_or(0);
    }
    fn reveal(&self, top: usize, rows: usize) -> usize {
        top.min(self.cursor)
            .max((self.cursor + 1).saturating_sub(rows))
            .min(self.ids.len().saturating_sub(rows))
    }
    fn walk(&mut self, delta: i32) {
        self.cursor = self
            .cursor
            .saturating_add_signed(delta as isize)
            .min(self.ids.len().saturating_sub(1));
    }
    pub fn typed(&self) -> bool {
        !self.query.is_empty()
    }
}

impl App {
    pub(crate) fn finder_height(&self) -> i32 {
        (FIRST + FOOTER + ROW * (self.tabs.len().clamp(3, 7) as i32)).min(self.h - HEADER - 16)
    }
    pub(crate) fn finder_rows(&self) -> usize {
        ((self.finder_height() - FIRST - FOOTER) / ROW).max(1) as usize
    }
    pub(super) fn rebuild_finder(&mut self, preserve: bool) {
        self.finder
            .filter(&self.tabs, &self.spaces, self.sel, preserve);
        self.scroll = self
            .finder
            .reveal(if preserve { self.scroll } else { 0 }, self.finder_rows());
        if let Some(pop) = &self.popup {
            pop.refresh();
        }
    }
    pub(super) fn finder_title_changed(&mut self, index: usize, previous: &str) {
        let t = &self.tabs[index];
        if self.finder.typed() {
            let Some(space) = self.spaces.iter().find(|s| s.id == t.space) else {
                return;
            };
            let space = space.name.to_lowercase();
            let rank = |s| score(s, &t.url, &t.group, &space, &self.finder.query);
            if rank(previous) != rank(&t.title) {
                self.rebuild_finder(true);
                return;
            }
        }
        if self
            .finder
            .ids
            .iter()
            .skip(self.scroll)
            .take(self.finder_rows())
            .any(|&id| id == t.id)
        {
            if let Some(p) = &self.popup {
                p.refresh();
            }
        }
    }
    pub(super) fn read_finder(&mut self) -> bool {
        if self.panel != Panel::FindTabs {
            return false;
        }
        let Some(text) = self
            .popup
            .as_ref()
            .and_then(|p| p.entry)
            .and_then(edit::submitted_text)
        else {
            return false;
        };
        let query = text.trim().to_lowercase();
        if query != self.finder.query {
            self.finder.query = query;
            self.rebuild_finder(false);
        }
        true
    }
    pub(super) fn find_tabs(&mut self, cmd: Command) {
        // Read committed text at Enter too, even if EN_CHANGE is still queued.
        if !self.read_finder() {
            return;
        }
        let rows = self.finder_rows();
        match cmd {
            Command::Clear => {
                if let Some(entry) = self.popup.as_ref().and_then(|p| p.entry) {
                    edit::set(entry, "", "Search open tabs");
                    unsafe {
                        let _ = SetFocus(Some(entry));
                    }
                    self.read_finder();
                }
            }
            Command::Move(n) => self.finder.walk(n),
            Command::Page(n) => self.finder.walk(n * rows as i32),
            Command::Enter | Command::Pick(_) => {
                let id = match cmd {
                    Command::Pick(id) if self.finder.ids.contains(&id) => id,
                    Command::Enter => {
                        let Some(&id) = self.finder.ids.get(self.finder.cursor) else {
                            return;
                        };
                        id
                    }
                    _ => return,
                };
                let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
                    self.rebuild_finder(true);
                    return;
                };
                if i != self.sel {
                    self.leave_inline_game();
                }
                let t = &self.tabs[i];
                if let Some(style) = self
                    .group_styles
                    .iter_mut()
                    .find(|g| g.space == t.space && g.name == t.group)
                {
                    style.collapsed = false;
                }
                if i == self.sel && self.player.is_some() {
                    self.set_panel(Panel::Page);
                } else {
                    self.select(i);
                }
                return;
            }
        }
        self.scroll = self.finder.reveal(self.scroll, rows);
    }
    pub(super) fn scroll_finder(&mut self, delta: i32) {
        let rows = self.finder_rows();
        self.scroll = self
            .scroll
            .saturating_add_signed(delta as isize)
            .min(self.finder.ids.len().saturating_sub(rows));
        self.finder.cursor = self
            .finder
            .cursor
            .clamp(self.scroll, self.scroll + rows - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(space: u32, group: &str, title: &str) -> Tab {
        Tab {
            title: title.into(),
            group: group.into(),
            space,
            url: "https://example.org/notes?token=private#hidden".into(),
            ..Tab::home()
        }
    }

    #[test]
    fn tab_labels_and_search_agree_on_blank_and_hidden_titles() {
        let home = Tab::home();
        assert_eq!(home.display_title(), "Start page");
        for word in ["start page", "new tab"] {
            assert!(score(home.display_title(), "", session::DEFAULT, "personal", word).is_some());
        }
        let page = tab(1, "Work", "https://example.org/?code=private#hash");
        assert_eq!(page.display_title(), "https://example.org/");
        assert_eq!(tab(1, "Work", "  ").display_title(), "Untitled");
        assert_eq!(
            tab(1, "Work", "https://user:pw@example.org/").display_title(),
            "Untitled"
        );
    }

    #[test]
    fn matches_words_across_fields_and_redacts_query_and_fragment() {
        let hits = |query| {
            score(
                "My notebook",
                "https://example.org/notes?token=private#hidden",
                "影片",
                "personal",
                query,
            )
            .is_some()
        };
        assert!(hits("notebook example.org 影片 perso"));
        assert!(hits("notes 影片"));
        assert!(!hits("note missing"));
        assert!(!hits("private"));
        assert!(!hits("hidden"));
        assert_eq!(
            title("https://example.org/signin?code=secret"),
            "https://example.org/signin"
        );
        assert_eq!(address("https://user:secret@example.org/path"), "");
        assert_eq!(address("data:text/plain,private"), "");
        assert_eq!(
            address("https://example.org/path#id?token"),
            "https://example.org/path"
        );
        assert!(score("Page", "", session::DEFAULT, "work", "ungrouped").is_some());
    }

    #[test]
    fn stable_ids_win_over_stale_positions_without_loading_pages() {
        let mut spaces = session::Space::initial();
        spaces.push(session::Space {
            id: 9,
            name: "Études".into(),
            color: 2,
        });
        let mut tabs = vec![
            tab(0, "Docs", "Sable update"),
            tab(9, "影片", "SABLE"),
            tab(9, "影片", "Sable"),
            tab(0, "Docs", "Read Sable"),
        ];
        let mut finder = Finder::default();
        finder.filter(&tabs, &spaces, 0, false);
        assert_eq!(finder.ids[0], tabs[0].id);
        finder.query = "sable".into();
        finder.filter(&tabs, &spaces, 0, false);
        assert_eq!(finder.ids, [tabs[1].id, tabs[2].id, tabs[0].id, tabs[3].id]);
        finder.query = "études 影片".into();
        finder.filter(&tabs, &spaces, 0, false);
        assert_eq!(finder.ids, [tabs[1].id, tabs[2].id]);
        finder.walk(1);
        let selected = tabs[2].id;
        tabs.swap(1, 2);
        finder.filter(&tabs, &spaces, 0, true);
        assert_eq!(finder.ids[finder.cursor], selected);
        tabs.remove(1);
        finder.filter(&tabs, &spaces, 0, true);
        assert_eq!(finder.ids, [tabs[1].id]);
        spaces.pop();
        finder.filter(&tabs, &spaces, 0, true);
        assert!(finder.ids.is_empty());
        assert!(tabs.iter().all(|t| t.ticket == 0 && t.page.is_none()));
    }

    #[test]
    fn navigation_and_scroll_stay_inside_results_after_resize() {
        let mut f = Finder {
            ids: (0..40).collect(),
            ..Default::default()
        };
        f.walk(12);
        assert_eq!(f.reveal(0, 5), 8);
        f.walk(i32::MAX);
        assert_eq!(f.reveal(8, 5), 35);
        assert_eq!(f.reveal(35, 10), 30);
        f.walk(i32::MIN);
        assert_eq!(f.reveal(30, 3), 0);
        f.ids.clear();
        f.walk(1);
        assert_eq!(f.reveal(12, 5), 0);
    }
}
