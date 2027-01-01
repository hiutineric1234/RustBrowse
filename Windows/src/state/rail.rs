//! Visual order and moves for a single space. Open tabs keep their controllers,
//! IDs and engine choices. Older sessions may interleave members of a group,
//! so build the same contiguous blocks for painting, keyboard travel and drops.
use super::{
    session::{GroupStyle, DEFAULT},
    App, Tab,
};
use sable_core::{
    geometry::Area,
    split::{Node, Pane},
};
use std::collections::HashMap;
mod sets;
mod travel;
pub use travel::TabSlot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitRow {
    Heading {
        count: usize,
        mixed: bool,
        follows: bool,
        active: bool,
    },
    Play {
        main: bool,
    },
    Member {
        main: bool,
        number: usize,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Header {
    pub count: usize,
    pub collapsed: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub index: usize,
    pub header: Option<Header>,
    pub split: Option<SplitRow>,
    pub color: Option<u8>,
}
pub struct Rail {
    pub rows: Vec<Row>,
    pub order: Vec<usize>,
    pub current: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Tab(u64),
    Group(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// An existing group header, or DEFAULT for the loose area below the tabs.
    Append(String),
    /// Drop above a header to leave a group at that exact position.
    BeforeGroup(String),
    /// Relative to a live tab. Group moves snap to whole blocks.
    Near { id: u64, after: bool },
    /// A drop on the split heading appends, a member provides an insertion edge.
    Split { id: u64, after: Option<bool> },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reorder {
    pub space: u32,
    pub source: Source,
    pub destination: Destination,
}

impl Rail {
    fn build(tabs: &[Tab], sel: usize, styles: &[GroupStyle]) -> Self {
        Self::with_sets(tabs, sel, styles, std::iter::empty(), Area::default())
    }
    fn with_sets<'a>(
        tabs: &[Tab],
        sel: usize,
        styles: &[GroupStyle],
        sets: impl Iterator<Item = &'a Node>,
        bounds: Area,
    ) -> Self {
        let active = &tabs[sel];
        let space = active.space;
        let mut split = sets::Sections::collect(sets);
        let mut pinned = Vec::new();
        let mut blocks = Vec::new();
        let mut groups = HashMap::<&str, Vec<usize>>::new();
        for (i, t) in tabs.iter().enumerate().filter(|(_, t)| t.space == space) {
            if split.include(t.id, i) {
                continue;
            }
            if t.group == DEFAULT {
                if t.pinned {
                    pinned.push(i);
                } else {
                    blocks.push(i);
                }
            } else {
                let members = groups.entry(&t.group).or_default();
                if members.is_empty() {
                    blocks.push(i);
                }
                members.push(i);
            }
        }
        let styles: HashMap<_, _> = styles
            .iter()
            .filter(|s| s.space == space)
            .map(|s| (s.name.as_str(), s))
            .collect();
        let mut rows = Vec::with_capacity(blocks.len() + pinned.len());
        let mut order = Vec::with_capacity(rows.capacity());
        let mut current = split.append(&mut rows, &mut order, tabs, sel, bounds);
        for i in pinned.into_iter().chain(blocks) {
            let name = tabs[i].group.as_str();
            let Some(members) = groups.get_mut(name) else {
                if i == sel {
                    current = rows.len();
                }
                rows.push(Row {
                    index: i,
                    header: None,
                    split: None,
                    color: None,
                });
                order.push(i);
                continue;
            };
            let style = styles.get(name);
            let color = Some(style.map_or_else(|| GroupStyle::default_color(name), |g| g.color));
            let collapsed = style.is_some_and(|g| g.collapsed);
            if collapsed && members.contains(&sel) {
                current = rows.len();
            }
            let header = Header {
                count: members.len(),
                collapsed,
            };
            rows.push(Row {
                index: i,
                header: Some(header),
                split: None,
                color,
            });
            members.sort_by_key(|&j| !tabs[j].pinned);
            for &index in members.iter() {
                order.push(index);
                if !collapsed {
                    if index == sel {
                        current = rows.len();
                    }
                    rows.push(Row {
                        index,
                        header: None,
                        split: None,
                        color,
                    });
                }
            }
        }
        Self {
            rows,
            order,
            current,
        }
    }

    /// Resolve both ends again on the UI thread. Losing a tab, changing spaces
    /// or releasing on the source is a no-op, never a move of a neighbour.
    fn relocate(self, tabs: &mut [Tab], sel: &mut usize, change: &Reorder) -> Option<String> {
        if tabs[*sel].space != change.space {
            return None;
        }
        let whole = matches!(change.source, Source::Group(_));
        let original_gap = if let Destination::BeforeGroup(name) = &change.destination {
            self.order.iter().position(|&i| tabs[i].group == *name)
        } else {
            None
        };
        let (moving, mut rest): (Vec<_>, Vec<_>) =
            self.order.into_iter().partition(|&i| match &change.source {
                Source::Tab(id) => tabs[i].id == *id,
                Source::Group(g) => g != DEFAULT && tabs[i].group == *g,
            });
        if moving.is_empty() {
            return None;
        }
        let (at, group) = match &change.destination {
            Destination::Append(name) => {
                let at = if name == DEFAULT {
                    rest.len()
                } else {
                    if whole {
                        return None;
                    }
                    rest.iter().rposition(|&i| tabs[i].group == *name)? + 1
                };
                (at, name.clone())
            }
            Destination::BeforeGroup(name) => {
                if name == DEFAULT {
                    return None;
                }
                let at = if !whole && tabs[moving[0]].group == *name {
                    original_gap?
                } else {
                    rest.iter().position(|&i| tabs[i].group == *name)?
                };
                (at, DEFAULT.into())
            }
            Destination::Split { .. } => return None,
            Destination::Near { id, after } => {
                let j = rest.iter().position(|&i| tabs[i].id == *id)?;
                let name = &tabs[rest[j]].group;
                let at = if whole && name != DEFAULT {
                    if *after {
                        rest.iter().rposition(|&i| tabs[i].group == *name)? + 1
                    } else {
                        rest.iter().position(|&i| tabs[i].group == *name)?
                    }
                } else {
                    j + usize::from(*after)
                };
                (at, name.clone())
            }
        };
        if !whole {
            tabs[moving[0]].group.clone_from(&group);
        }
        rest.splice(at..at, moving);
        place(tabs, sel, change.space, rest);
        Some(if whole { DEFAULT.into() } else { group })
    }
}

fn place(tabs: &mut [Tab], sel: &mut usize, space: u32, order: Vec<usize>) {
    // Only slots owned by this space participate. Split layouts use IDs,
    // while the persisted session uses tab ordinals calculated after this swap.
    let mut dest: Vec<usize> = (0..tabs.len()).collect();
    for (now, was) in tabs
        .iter()
        .enumerate()
        .filter_map(|(i, t)| (t.space == space).then_some(i))
        .zip(order)
    {
        dest[was] = now;
    }
    *sel = dest[*sel];
    for from in 0..dest.len() {
        while dest[from] != from {
            let to = dest[from];
            tabs.swap(from, to);
            dest.swap(from, to);
        }
    }
}

impl App {
    pub(super) fn normalize_space(&mut self) {
        let order = self.group_rail().order;
        let space = self.current().space;
        place(&mut self.tabs, &mut self.sel, space, order);
    }
    pub fn rail(&self) -> Rail {
        Rail::with_sets(
            &self.tabs,
            self.sel,
            &self.group_styles,
            self.split_sets(),
            self.split_bounds(),
        )
    }
    // Group moves use the underlying order even when a tab is displayed in
    // a split section. A focus swap must never rewrite its named group.
    fn group_rail(&self) -> Rail {
        Rail::build(&self.tabs, self.sel, &self.group_styles)
    }
    pub(super) fn reorder(&mut self, change: Reorder) {
        if let Destination::Split { id, after } = change.destination {
            if let Source::Tab(source) = change.source {
                if change.space == self.current().space {
                    self.drop_in_split(source, id, after);
                }
            }
            return;
        }
        let anchor = match change.source {
            Source::Tab(id) if self.can_reopen() => self
                .rail_index(id)
                .map(|i| (id, self.group_style(&self.tabs[i].group))),
            _ => None,
        };
        if let Some(name) = self
            .group_rail()
            .relocate(&mut self.tabs, &mut self.sel, &change)
        {
            if let Some((id, old)) = anchor.filter(|(_, g)| g.name != name) {
                self.closed.moved(id, &old, &self.tabs);
            }
            if let Source::Tab(id) = change.source {
                self.take_out_of_split(id);
            }
            self.expand_group(&name);
            self.hover = None;
            self.pressed = None;
            self.refresh();
        }
    }
}

#[cfg(test)]
mod tests;
