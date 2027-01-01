//! Convert between process-local tab IDs and the session's tab positions.
//! A missing tab must never select an unrelated tab, even in another space.
use super::*;
use session::{CanvasView, CanvasViews};
use std::collections::{HashMap, HashSet};

fn remap(view: CanvasView, find: impl Fn(u64) -> Option<u64>) -> CanvasView {
    CanvasView {
        left: view.left.filter(|_| view.pair).and_then(&find),
        original: view.original.filter(|_| view.enabled).and_then(find),
        ..view
    }
}

pub(in crate::state) fn restore_views(previous: &Session, tabs: &[Tab]) -> CanvasViews {
    if previous.canvas.is_empty() {
        return CanvasViews::default();
    }
    let spaces: HashSet<_> = previous.spaces.iter().map(|s| s.id).collect();
    previous
        .canvas
        .iter()
        .filter(|(space, _)| spaces.contains(*space))
        .map(|(&space, &view)| {
            let find = |index| {
                let tab = tabs.get(usize::try_from(index).ok()?)?;
                (tab.space == space).then_some(tab.id)
            };
            (space, remap(view, find))
        })
        .collect()
}

pub(in crate::state) fn save_views(views: &CanvasViews, tabs: &[Tab]) -> CanvasViews {
    // The usual single-page view needs no reverse index, even with a large
    // tab library. Build one only if several spaces hold references.
    let positions = (views.len() > 1
        && views
            .values()
            .any(|v| v.left.is_some() || v.original.is_some()))
    .then(|| {
        tabs.iter()
            .enumerate()
            .map(|(i, t)| ((t.space, t.id), i as u64))
            .collect::<HashMap<_, _>>()
    });
    views
        .iter()
        .map(|(&space, &view)| {
            let find = |id| match positions.as_ref() {
                Some(index) => index.get(&(space, id)).copied(),
                None => tabs
                    .iter()
                    .position(|t| t.space == space && t.id == id)
                    .map(|i| i as u64),
            };
            (space, remap(view, find))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tab(space: u32) -> Tab {
        Tab {
            space,
            ..Tab::home()
        }
    }
    fn second_space() -> session::Space {
        session::Space {
            id: 5,
            name: "Notes".to_string(),
            color: 1,
        }
    }
    #[test]
    fn reload_pair_after_reorder_uses_fresh_ids_and_preserves_explicit_exit() {
        let mut tabs = vec![tab(0), tab(5), tab(0), tab(0)];
        let v = CanvasView {
            enabled: true,
            pair: true,
            sizes: sable_core::canvas::Sizes::default().dragged(
                Strip::new(1120, 3, true),
                sable_core::canvas::Grip::Middle,
                111,
            ),
            left: Some(tabs[3].id),
            original: Some(tabs[0].id),
        };
        let off = CanvasView {
            pair: true,
            ..Default::default()
        };
        tabs.swap(0, 3);
        let mut data = Session::default();
        data.spaces.push(second_space());
        data.canvas = save_views(&CanvasViews::from([(0, v), (5, off)]), &tabs);
        data.open = tabs.iter().map(Link::from_tab).collect();
        assert_eq!(data.canvas[&0].left, Some(0));
        assert_eq!(data.canvas[&0].original, Some(3));
        let dir = tempfile::tempdir().unwrap();
        data.write(&dir.path().join("Session.json")).unwrap();
        let read = Session::open_profile(dir.path()).unwrap();
        let fresh: Vec<_> = read.open.iter().cloned().map(Tab::from_link).collect();
        let live = restore_views(&read, &fresh);
        assert_eq!(live[&0].left, Some(fresh[0].id));
        assert_eq!(live[&0].original, Some(fresh[3].id));
        assert_eq!(live[&0].sizes, v.sizes);
        assert!(!v.sizes.automatic());
        assert!(live[&5].sizes.automatic());
        assert_ne!(live[&0].left, v.left);
        assert_eq!(live[&5], off);
        assert_eq!(save_views(&live, &fresh), data.canvas);
    }
    #[test]
    fn stale_and_cross_space_references_are_discarded() {
        let tabs = vec![tab(0), tab(5)];
        let mut data = Session::default();
        data.spaces.push(second_space());
        let v = CanvasView {
            enabled: true,
            pair: true,
            left: Some(1),
            original: Some(u64::MAX),
            ..Default::default()
        };
        data.canvas = CanvasViews::from([(0, v), (88, v)]);
        let views = restore_views(&data, &tabs);
        assert_eq!(views.len(), 1);
        assert_eq!(
            views[&0],
            CanvasView {
                enabled: true,
                pair: true,
                ..Default::default()
            }
        );
        let invalid = CanvasView {
            left: Some(tabs[1].id),
            original: Some(tabs[0].id),
            ..v
        };
        let saved = save_views(&CanvasViews::from([(0, invalid)]), &tabs[1..]);
        assert_eq!(saved[&0], views[&0]);
    }
    #[test]
    fn older_sessions_need_no_migration_or_extra_settings_file() {
        let legacy: CanvasView =
            serde_json::from_str(r#"{"enabled":true,"pair":true,"left":1}"#).unwrap();
        assert!(legacy.sizes.automatic());
        assert!(serde_json::to_value(legacy).unwrap().get("sizes").is_none());
        let data: Session = serde_json::from_str(r#"{"open":[],"active":0,"saved":[]}"#).unwrap();
        assert!(restore_views(&data, &[]).is_empty());
        assert!(serde_json::to_value(&data).unwrap().get("canvas").is_none());
    }
}
