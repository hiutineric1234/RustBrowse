//! Visual order and moves for a single space. Open tabs keep their controllers,
//! IDs and engine choices. Older sessions may interleave members of a group,
//! so build the same contiguous blocks for painting, keyboard travel and drops.
use super::{
    session::{GroupStyle, DEFAULT},
    App, Tab,
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Header {
    pub count: usize,
    pub collapsed: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub index: usize,
    pub header: Option<Header>,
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
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reorder {
    pub space: u32,
    pub source: Source,
    pub destination: Destination,
}

impl Rail {
    fn build(tabs: &[Tab], sel: usize, styles: &[GroupStyle]) -> Self {
        let active = &tabs[sel];
        let space = active.space;
        let mut pinned = Vec::new();
        let mut blocks = Vec::new();
        let mut groups = HashMap::<&str, Vec<usize>>::new();
        for (i, t) in tabs.iter().enumerate().filter(|(_, t)| t.space == space) {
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
        let mut current = 0;
        for i in pinned.into_iter().chain(blocks) {
            let name = tabs[i].group.as_str();
            let Some(members) = groups.get_mut(name) else {
                if i == sel {
                    current = rows.len();
                }
                rows.push(Row {
                    index: i,
                    header: None,
                    color: None,
                });
                order.push(i);
                continue;
            };
            let style = styles.get(name);
            let color = Some(style.map_or_else(|| GroupStyle::default_color(name), |g| g.color));
            let collapsed = style.is_some_and(|g| g.collapsed);
            if collapsed && name == active.group {
                current = rows.len();
            }
            let header = Header {
                count: members.len(),
                collapsed,
            };
            rows.push(Row {
                index: i,
                header: Some(header),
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
        let order = self.rail().order;
        let space = self.current().space;
        place(&mut self.tabs, &mut self.sel, space, order);
    }
    pub fn rail(&self) -> Rail {
        Rail::build(&self.tabs, self.sel, &self.group_styles)
    }
    pub(super) fn reorder(&mut self, change: Reorder) {
        let anchor = match change.source {
            Source::Tab(id) if self.can_reopen() => self
                .rail_index(id)
                .map(|i| (id, self.group_style(&self.tabs[i].group))),
            _ => None,
        };
        if let Some(name) = self.rail().relocate(&mut self.tabs, &mut self.sel, &change) {
            if let Some((id, old)) = anchor.filter(|(_, g)| g.name != name) {
                self.closed.moved(id, &old, &self.tabs);
            }
            self.expand_group(&name);
            self.hover = None;
            self.pressed = None;
            self.refresh();
        }
    }
    pub(super) fn cycle_tab(&mut self, forward: bool) {
        let order = self.rail().order;
        let Some(i) = order.iter().position(|&j| j == self.sel) else {
            return;
        };
        let next = if forward {
            (i + 1) % order.len()
        } else {
            (i + order.len() - 1) % order.len()
        };
        let j = order[next];
        self.expand_group(&self.tabs[j].group.clone());
        self.select(j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<Tab> {
        [
            (0, "News"),
            (1, "News"),
            (0, DEFAULT),
            (0, "Code"),
            (0, "News"),
            (0, DEFAULT),
            (1, DEFAULT),
            (0, "Code"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (space, group))| Tab {
            space,
            group: group.into(),
            ticket: i as u64 + 1,
            last_in_space: i == 1 || i == 4,
            ..Tab::home()
        })
        .collect()
    }
    fn tickets(tabs: &[Tab]) -> Vec<u64> {
        tabs.iter().map(|t| t.ticket).collect()
    }

    #[test]
    fn interleaved_groups_and_pins_have_one_header_per_space() {
        let mut tabs = fixture();
        tabs[4].pinned = true;
        tabs[5].pinned = true;
        let view = Rail::build(&tabs, 4, &[]);
        assert_eq!(view.order, [5, 4, 0, 2, 3, 7]);
        assert_eq!(view.rows.len(), 8);
        assert_eq!(view.current, 2);
        assert_eq!(view.rows[1].header.unwrap().count, 2);
        assert_eq!(view.rows[5].header.unwrap().count, 2);
        let style = GroupStyle {
            space: 0,
            name: "News".into(),
            collapsed: true,
            color: 4,
        };
        let view = Rail::build(&tabs, 4, std::slice::from_ref(&style));
        assert_eq!(view.rows.len(), 6);
        assert_eq!(view.current, 1);
        assert_eq!(view.rows[1].color, Some(4));
        assert_eq!(view.order, [5, 4, 0, 2, 3, 7]);
        let other = Rail::build(&tabs, 1, &[style]);
        assert_eq!(other.order, [1, 6]);
        assert_eq!(other.rows.len(), 3);
        assert!(!other.rows[0].header.unwrap().collapsed);
    }

    #[test]
    fn entire_group_moves_as_one_without_merging_or_switching_space() {
        let mut tabs = fixture();
        let mut sel = 4;
        let op = Reorder {
            space: 0,
            source: Source::Group("News".into()),
            destination: Destination::Near {
                id: tabs[3].id,
                after: true,
            },
        };
        Rail::build(&tabs, sel, &[])
            .relocate(&mut tabs, &mut sel, &op)
            .unwrap();
        assert_eq!(tickets(&tabs), [3, 2, 4, 8, 1, 5, 7, 6]);
        assert_eq!(sel, 5);
        assert!(tabs[sel].last_in_space);
        assert_eq!(tabs[sel].group, "News");
        assert_eq!(tabs[1].space, 1);
    }

    #[test]
    fn only_member_can_leave_above_its_own_header() {
        let mut tabs = [
            Tab::home(),
            Tab {
                group: "Video".into(),
                ..Tab::home()
            },
            Tab::home(),
        ];
        let mut sel = 1;
        let id = tabs[1].id;
        let op = Reorder {
            space: 0,
            source: Source::Tab(id),
            destination: Destination::BeforeGroup("Video".into()),
        };
        Rail::build(&tabs, sel, &[])
            .relocate(&mut tabs, &mut sel, &op)
            .unwrap();
        assert_eq!(tabs[1].group, DEFAULT);
        assert_eq!(tabs[sel].id, id);
        assert_eq!(Rail::build(&tabs, sel, &[]).rows.len(), 3);
    }

    #[test]
    fn stale_drops_never_apply_to_an_adjacent_or_foreign_tab() {
        let mut tabs = fixture();
        let before = tickets(&tabs);
        let mut sel = 4;
        let id = tabs[4].id;
        for (space, source, destination) in [
            (0, Source::Tab(id), Destination::Near { id, after: false }),
            (
                0,
                Source::Tab(id),
                Destination::Near {
                    id: tabs[1].id,
                    after: true,
                },
            ),
            (1, Source::Tab(id), Destination::Append(DEFAULT.into())),
            (
                0,
                Source::Tab(u64::MAX),
                Destination::Append(DEFAULT.into()),
            ),
            (
                0,
                Source::Group("News".into()),
                Destination::Append("Code".into()),
            ),
            (
                0,
                Source::Group(DEFAULT.into()),
                Destination::Append(DEFAULT.into()),
            ),
            (0, Source::Tab(id), Destination::Append("Closed".into())),
        ] {
            let op = Reorder {
                space,
                source,
                destination,
            };
            assert!(Rail::build(&tabs, sel, &[])
                .relocate(&mut tabs, &mut sel, &op)
                .is_none());
            assert_eq!(tickets(&tabs), before);
            assert_eq!(sel, 4);
            assert_eq!(tabs[4].group, "News");
        }
    }

    #[test]
    fn repeated_moves_preserve_all_view_identities_and_one_selection() {
        let mut tabs = fixture();
        tabs[4].pinned = true;
        tabs[4].engine_choice = Some(crate::model::Engine::Servo);
        tabs[4].opener = Some(1);
        let mut sel = 4;
        let ids: Vec<_> = tabs.iter().map(|t| t.id).collect();
        for source in ids.iter().copied() {
            for anchor in ids.iter().copied() {
                for after in [true, false] {
                    let op = Reorder {
                        space: 0,
                        source: Source::Tab(source),
                        destination: Destination::Near { id: anchor, after },
                    };
                    Rail::build(&tabs, sel, &[]).relocate(&mut tabs, &mut sel, &op);
                    assert_eq!(tabs[sel].id, ids[4]);
                    assert!(tabs[sel].pinned);
                    assert_eq!(tabs[sel].opener, Some(1));
                    assert_eq!(tabs[sel].engine_choice, Some(crate::model::Engine::Servo));
                    assert_eq!((tabs[1].id, tabs[6].id), (ids[1], ids[6]));
                    let mut all = tickets(&tabs);
                    all.sort();
                    assert_eq!(all, [1, 2, 3, 4, 5, 6, 7, 8]);
                    assert!(tabs.iter().all(|t| ids[t.ticket as usize - 1] == t.id));
                }
            }
        }
    }
}
