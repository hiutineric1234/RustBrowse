//! Session state is divided into the frequently changing live tabs and the
//! saved library. A large imported library has exactly one owner. The file is
//! still a single, backwards-compatible atomic Session.json.
use super::*;

pub(super) struct Store {
    previous: Session,
    saved: Vec<Snapshot>,
    changed: bool,
    import_pending: bool,
    retry_pending: bool,
}
impl Store {
    pub(super) fn new(mut previous: Session) -> Self {
        Self {
            saved: std::mem::take(&mut previous.saved),
            previous,
            changed: false,
            import_pending: false,
            retry_pending: false,
        }
    }
    pub(super) fn insert(&mut self, snapshot: Snapshot) {
        self.saved.insert(0, snapshot);
        self.changed = true;
    }
    pub(super) fn remove(&mut self, index: usize) {
        if index < self.saved.len() {
            self.saved.remove(index);
            self.changed = true;
        }
    }
    pub(super) fn apply_import(
        &mut self,
        base: &std::path::Path,
        archive: &mut transfer::Archive,
        lib: &mut Library,
    ) -> Result<transfer::Applied, String> {
        let result = archive.apply(base, lib, &mut self.saved)?;
        if result.groups > 0 {
            self.import_pending = true;
        }
        Ok(result)
    }
    fn flush(&mut self, base: &std::path::Path, mut live: Session) -> Result<bool, String> {
        debug_assert!(live.saved.is_empty());
        if !self.changed && !self.import_pending && live == self.previous {
            return Ok(false);
        }
        // Lend the vector to the serializer. Take it back before propagating
        // an I/O error so a failed write never discards a group or its edits.
        live.saved = std::mem::take(&mut self.saved);
        let result = live.write(&base.join("Session.json"));
        self.saved = std::mem::take(&mut live.saved);
        result.map_err(|e| format!("Tabs were not saved. {e}"))?;
        self.previous = live;
        self.changed = false;
        if self.import_pending {
            match std::fs::remove_file(base.join(session::PENDING)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err("Could not clear the import recovery file.".into()),
            }
            self.import_pending = false;
        }
        Ok(true)
    }
}

impl Event {
    pub(super) fn affects_session(&self, inline_play: bool) -> bool {
        if matches!(
            self,
            Event::Action(Action::Organize(
                Organize::Color(_) | Organize::Tab(_) | Organize::EditGroup(_)
            ))
        ) {
            return false;
        }
        (inline_play
            && matches!(self, Event::Action(a) if !matches!(a, Action::Timer(_) | Action::Find(_) | Action::Show(Panel::FindTabs) | Action::Scroll(_))))
            || matches!(
                self,
                Event::WindowClosed(_)
                    | Event::Restore
                    | Event::SplitChanged
                    | Event::CanvasPress(_)
                    | Event::Action(
                        Action::Play
                            | Action::ToggleRail
                            | Action::New
                            | Action::Stack(_)
                            | Action::Organize(_)
                            | Action::Split(_)
                            | Action::NewGroup
                            | Action::Close(_)
                            | Action::CloseCurrent
                            | Action::Reopen
                            | Action::Find(finder::Command::Enter | finder::Command::Pick(_))
                            | Action::Suggest(suggest::Command::Pick(..))
                            | Action::Select(_)
                            | Action::Cycle(_)
                            | Action::JumpTab(_)
                            | Action::CyclePane(_)
                            | Action::OpenGroup(_)
                            | Action::OpenExtensionLink(_)
                            | Action::SaveGroup
                            | Action::MoveGroup(_)
                            | Action::Go(_)
                            | Action::Home
                            | Action::Apply
                            | Action::Focus
                            | Action::PlaceEdit(_)
                            | Action::Submit
                            | Action::TabEngine(_)
                            | Action::TryEngine
                            | Action::Mode(_)
                            | Action::Reload
                    )
            )
    }
}

impl App {
    pub(crate) fn save_prefs(&mut self) {
        if let Some(w) = &self.settings {
            w.refresh();
        }
        if self.private {
            return;
        }
        if !self.settings_readable {
            self.notice(
                "Settings file unreadable. Original preserved. Changes last for this window.",
            );
            return;
        }
        if let Err(e) = write_atomic(
            &self.base.join("Preferences.json"),
            &serde_json::to_vec_pretty(&self.prefs).unwrap(),
        ) {
            self.notice(format!("Settings not saved. {e}"));
        }
    }

    pub fn saved(&self) -> &[Snapshot] {
        &self.store.saved
    }
    pub(super) fn live_session(&self) -> Session {
        // Play keeps clicked links and sign-in flows in a transient stack.
        // Its next launch should restore the original game alone.
        if self.isolated {
            return Session {
                open: vec![Link::from_tab(&self.tabs[0])],
                ..Session::default()
            };
        }
        let (layouts, background_layouts) =
            panes::save_sets(&self.splits, &self.background_splits, &self.tabs);
        Session {
            canvas: canvas::save_views(&self.canvas_views, &self.tabs),
            stacks: self.stacks.save(&self.tabs),
            open: self.tabs.iter().map(Link::from_tab).collect(),
            active: self.sel,
            spaces: self.spaces.clone(),
            group_styles: self.group_styles.clone(),
            layouts,
            background_layouts,
            saved: Vec::new(),
        }
    }

    pub(super) fn store_tabs(&mut self) {
        self.pending_save = None;
        if self.private {
            return;
        }
        self.prune_group_styles();
        let live = self.live_session();
        let retry = std::mem::take(&mut self.store.retry_pending);
        if let Err(message) = self.store.flush(&self.base, live) {
            // A reader can briefly prevent Windows from replacing Session.json.
            // Retry at most once on the existing timer, rebuilding live state
            // then so a later drag can never be overwritten by an old snapshot.
            if self.on_canvas() && !retry && !self.store.import_pending {
                self.store.retry_pending = true;
                self.pending_save = Some(Instant::now() + Duration::from_millis(700));
            } else {
                self.notice(message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Snapshot {
        Snapshot {
            layout: None,
            name: "Group".into(),
            color: Some(2),
            active: 0,
            tabs: vec![Link {
                group: "Group".into(),
                url: "https://example.org/".into(),
                ..Link::default()
            }],
        }
    }

    #[test]
    fn unchanged_groups_are_not_copied_and_edits_survive_a_failed_write() {
        let folder = tempfile::tempdir().unwrap();
        let base = folder.path();
        let initial = Session {
            saved: vec![fixture()],
            ..Session::default()
        };
        let address = initial.saved[0].tabs.as_ptr();
        let mut store = Store::new(initial);
        assert_eq!(store.saved[0].tabs.as_ptr(), address);
        assert!(!store.flush(base, Session::default()).unwrap());
        let live = || Session {
            open: fixture().tabs,
            ..Session::default()
        };
        assert!(store.flush(base, live()).unwrap());
        assert!(store.previous.saved.is_empty());
        assert_eq!(store.saved[0].tabs.as_ptr(), address);
        store.insert(Snapshot {
            name: "Second".into(),
            ..fixture()
        });
        let blocked = base.join("regular-file");
        std::fs::write(&blocked, b"preserve").unwrap();
        assert!(store.flush(&blocked, live()).is_err());
        assert_eq!(store.saved.len(), 2);
        assert!(store.flush(base, live()).unwrap());
        assert!(!store.flush(base, live()).unwrap());
        assert_eq!(Session::open_profile(base).unwrap().saved, store.saved);
        store.remove(0);
        assert!(store.flush(base, live()).unwrap());
        assert_eq!(Session::open_profile(base).unwrap().saved, vec![fixture()]);
        assert_eq!(store.saved[0].tabs.as_ptr(), address);
    }
    #[test]
    fn popup_preview_is_transient_but_tab_changes_commit() {
        let saves = |op| Event::Action(Action::Organize(op)).affects_session(false);
        assert!(!saves(Organize::Color(4)));
        assert!(!saves(Organize::Tab(2)));
        assert!(saves(Organize::CommitGroup));
        assert!(saves(Organize::ToggleGroup("Reading".into())));
        assert!(Event::Action(Action::Select(2)).affects_session(false));
    }
}
