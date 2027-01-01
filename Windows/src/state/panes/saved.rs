//! Named splits use the existing local saved list. Each layout addresses its
//! own links only. A Play marker can never identify a URL, tab or profile.
use super::*;

fn snapshot(tree: &Node, tabs: &[Tab], sel: usize, name: String) -> Option<Snapshot> {
    let space = tabs.get(sel)?.space;
    if !(2..=MAX).contains(&tree.count()) || !tree.contains(Slot(tabs[sel].id)) {
        return None;
    }
    // Preserve the vertical tab order even after a focus swap.
    let members: Vec<_> = tabs
        .iter()
        .enumerate()
        .filter(|(_, t)| t.space == space && tree.contains(Slot(t.id)))
        .collect();
    let active = members.iter().position(|(i, _)| *i == sel)?;
    let mut layout = tree.remap(&|p| match p {
        Pane::Play => Some(p),
        Slot(id) => members
            .iter()
            .position(|(_, t)| t.id == id)
            .map(|i| Slot(i as u64)),
    })?;
    if layout.count() != members.len() + usize::from(layout.contains(Pane::Play))
        || layout.count() != tree.count()
    {
        return None;
    }
    // The saved item already owns its name. Copies can be named independently.
    layout.set_title(None);
    let tabs = members
        .into_iter()
        .map(|(_, t)| {
            let mut link = Link::from_tab(t);
            if sensitive(&link.url) {
                link.title = "New tab".into();
                link.url.clear();
            }
            link.space = 0;
            link.last_in_space = false;
            link.group = session::DEFAULT.into();
            link
        })
        .collect();
    Some(Snapshot {
        name,
        color: None,
        layout: Some(layout),
        tabs,
        active,
    })
}

fn local_tree(tree: &Node, tabs: &[Tab]) -> Option<Node> {
    if !(2..=MAX).contains(&tree.count())
        || tabs.is_empty()
        || tree.count() != tabs.len() + usize::from(tree.contains(Pane::Play))
    {
        return None;
    }
    let panes = tree.panes();
    if panes
        .iter()
        .enumerate()
        .any(|(i, p)| panes[..i].contains(p))
    {
        return None;
    }
    let mapped = tree.remap(&|p| match p {
        Pane::Play => Some(p),
        Slot(i) => tabs.get(usize::try_from(i).ok()?).map(|t| Slot(t.id)),
    })?;
    (tree.count() == mapped.count()).then_some(mapped)
}

impl App {
    pub(in crate::state) fn save_split(&mut self) {
        if self.private || self.isolated || self.panel != Panel::SaveSplit {
            return;
        }
        let Some(title) = self.read_name() else {
            self.notice("Enter a name for this split.");
            return;
        };
        let names = self
            .saved()
            .iter()
            .map(|item| item.name.clone())
            .collect::<Vec<_>>();
        let name = session::distinct(&names, &title);
        let Some(saved) = self
            .split_tree()
            .and_then(|tree| snapshot(tree, &self.tabs, self.sel, name.clone()))
        else {
            self.set_panel(Panel::Page);
            self.notice("The split changed. Select the panes to save again.");
            return;
        };
        let space = self.current().space;
        if let Some(tree) = self.splits.get_mut(&space) {
            tree.set_title(Some(name.clone()));
        }
        self.store.insert(saved);
        self.set_panel(Panel::Groups(true));
        self.notice(format!("Saved {name}"));
    }

    pub(in crate::state) fn open_saved_split(
        &mut self,
        stored: &Node,
        first: usize,
        active: usize,
        name: String,
    ) {
        let Some(mut tree) = local_tree(stored, &self.tabs[first..]) else {
            for tab in &mut self.tabs[first..] {
                tab.group.clone_from(&name);
            }
            self.select(active);
            self.notice("Opened the tabs as a group. The saved layout was unavailable.");
            return;
        };
        let space = self.tabs[active].space;
        tree.set_title(Some(name));
        if let Some(regular) = tree
            .remap(&|p| (p != Pane::Play).then_some(p))
            .filter(|n| n.count() > 1)
        {
            self.background_splits.push((space, regular));
        }
        self.select_restored(active);
        if tree.contains(Pane::Play) {
            self.resume_split_game(tree);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(url: &str) -> Tab {
        Tab {
            title: url.into(),
            url: url.into(),
            space: 3,
            group: "Study".into(),
            last_in_space: true,
            ..Tab::home()
        }
    }

    #[test]
    fn named_mixed_copy_contains_only_its_own_links_and_preserves_slot_geometry() {
        let mut tabs = [
            member("https://a.example/notes"),
            member("https://private.example/other"),
            member("https://b.example/video"),
            member("https://c.example/auth/callback?code=secret"),
        ];
        tabs[2].engine_choice = Some(Engine::Servo);
        let mut tree = Node::pair(
            Axis::Across,
            Node::Leaf(Slot(tabs[2].id)),
            Node::Leaf(Pane::Play),
        );
        tree.arrange_main(Slot(tabs[2].id));
        for i in [0, 3] {
            assert!(tree.split(Slot(tabs[2].id), Slot(tabs[i].id), Axis::Down));
        }
        tree.set_ratio(1, 7240);
        tree.set_title(Some("Old desk".into()));
        let copy = snapshot(&tree, &tabs, 2, "Desk".into()).unwrap();
        let json = serde_json::to_string(&copy).unwrap();
        assert!(
            !json.contains("secret")
                && !json.contains("private.example")
                && !json.contains("Old desk")
        );
        let saved: Snapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(saved.name, "Desk");
        assert_eq!(saved.active, 1);
        assert_eq!(saved.tabs.len(), 3);
        assert_eq!(saved.tabs[0].url, tabs[0].url);
        assert_eq!(saved.tabs[1].engine_choice, Some(Engine::Servo));
        assert_eq!(saved.tabs[2].url, "");
        assert!(saved
            .tabs
            .iter()
            .all(|t| t.space == 0 && t.group == session::DEFAULT && !t.last_in_space));
        let reopened = saved
            .tabs
            .into_iter()
            .map(Tab::from_link)
            .collect::<Vec<_>>();
        let live = local_tree(saved.layout.as_ref().unwrap(), &reopened).unwrap();
        let bounds = bx(22, 40, 1280, 730);
        assert!(live.contains(Pane::Play) && live.follows_focus());
        assert!(!live.contains(Slot(tabs[0].id)));
        assert_eq!(
            live.plan(bounds).main,
            Some(Slot(reopened[saved.active].id))
        );
        assert_eq!(live.plan(bounds).dividers, tree.plan(bounds).dividers);
        assert_eq!(
            live.plan(bounds).cell(Pane::Play),
            tree.plan(bounds).cell(Pane::Play)
        );
    }

    #[test]
    fn invalid_saved_layouts_cannot_reference_other_tabs_or_duplicate_play() {
        let pair = |a, b| Node::pair(Axis::Down, Node::Leaf(a), Node::Leaf(b));
        let tabs = [Tab::home(), Tab::home()];
        for invalid in [
            pair(Slot(0), Slot(0)),
            pair(Slot(0), Slot(2)),
            pair(Slot(u64::MAX), Slot(1)),
            pair(Pane::Play, Slot(1)),
        ] {
            assert!(local_tree(&invalid, &tabs).is_none());
        }
        assert!(local_tree(&pair(Pane::Play, Pane::Play), &tabs[..1]).is_none());
        assert!(snapshot(
            &pair(Slot(tabs[0].id), Slot(tabs[0].id)),
            &tabs,
            0,
            "duplicate".into()
        )
        .is_none());
        assert!(snapshot(
            &pair(Pane::Play, Slot(tabs[1].id)),
            &tabs,
            0,
            "inactive".into()
        )
        .is_none());
    }
}
