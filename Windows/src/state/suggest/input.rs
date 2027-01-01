use super::*;

impl App {
    pub(crate) fn close_addresses(&mut self) {
        if self.suggestions.list.tab.is_none() {
            return;
        }
        self.suggestions.close();
        self.hints.hide();
        self.position_popup();
    }
    fn address_query(&self) -> Option<edit::preedit::Query> {
        if !self.address_ready() {
            return None;
        }
        if edit::composing() {
            return edit::preedit::read(self.edit);
        }
        let mut value = edit::submitted_text(self.edit)?;
        if value == self.current().url && !edit::modified(self.edit) {
            value.clear();
        }
        (value.len() <= 1024).then(|| edit::preedit::Query::committed(value))
    }
    pub(super) fn show_addresses(&mut self, force: bool) {
        let Some(input) = self.address_query() else {
            self.close_addresses();
            return;
        };
        let id = self.current().id;
        if self.suggestions.list.tab != Some(id) {
            self.suggestions.load_imports(&self.base);
            let current = self.address_sources();
            self.suggestions.list = SessionList {
                tab: Some(id),
                current,
                hidden: self.suggestions.history.hidden(),
                ..Default::default()
            };
        } else if !force && input == self.suggestions.list.input {
            return;
        }
        self.suggestions.filter(input);
        self.hints.hide();
        self.position_popup();
        self.schedule();
    }
    pub(in crate::state) fn address_change(&mut self, change: Change) {
        match change {
            Change::Focus => {
                if self.suggestions.watch.is_none()
                    && self.remember_addresses()
                    && self.panel == Panel::Page
                    && unsafe { GetFocus() } == self.edit
                {
                    self.suggestions.watch = edit::preedit::Watch::attach(self.hwnd, self.edit);
                }
            }
            Change::Candidates => {
                if self.address_ready() && edit::preedit::candidates_changed(self.edit) {
                    self.show_addresses(false);
                }
            }
            Change::Open => self.show_addresses(true),
            Change::Edit | Change::Composition => self.show_addresses(false),
            Change::Leave => {
                if unsafe { GetFocus() } != self.edit {
                    self.suggestions.watch = None;
                    self.close_addresses()
                }
            }
        }
    }
    pub(crate) fn address_key(&mut self, key: u32, shift: bool) -> bool {
        if edit::composing() || !self.address_ready() {
            return false;
        }
        if key == 9 {
            if shift || self.suggestions.list.tab.is_none() {
                return false;
            }
            self.show_addresses(false);
            let visible = self.address_range();
            let at = self.suggestions.cursor().unwrap_or(visible.start);
            if self.address_menu_rect().is_none() || !visible.contains(&at) {
                return false;
            }
            let prefix = &self.suggestions.list.input.text;
            let row = &self.suggestions.rows()[at];
            let Some(tail) = index::suffix(prefix, row) else {
                return false;
            };
            if edit::append_completion(self.edit, prefix, tail) {
                self.close_addresses();
                return true;
            }
            return false;
        }
        if key == 27 && self.suggestions.list.tab.is_some() {
            self.close_addresses();
            return true;
        }
        if shift && key == 46 {
            let Some(at) = self.suggestions.cursor() else {
                return false;
            };
            self.address_command(Command::Hide(self.suggestions.revision, at));
            return true;
        }
        if shift || !matches!(key, 38 | 40) {
            return false;
        }
        // A quick key repeat can reach this loop before EN_CHANGE dispatches.
        self.show_addresses(false);
        let count = self.suggestions.rows().len();
        if self.address_rows() == 0 {
            return false;
        }
        let range = self.address_range();
        let cursor = &mut self.suggestions.list.cursor;
        *cursor = match (*cursor, key == 40) {
            (None, true) => Some(range.start),
            (None, false) if range.start > 0 => Some(range.end - 1),
            (None, false) => Some(count - 1),
            (Some(at), true) => (at + 1 < count).then_some(at + 1),
            (Some(at), false) => at.min(count - 1).checked_sub(1),
        };
        self.suggestions.list.first = if cursor.is_none() {
            0
        } else {
            self.address_range().start
        };
        if let Some(menu) = &self.popup {
            menu.refresh()
        }
        true
    }
    pub(in crate::state) fn submit_suggestion(&mut self) -> bool {
        if edit::composing() {
            return true;
        }
        if let Some(at) = self.suggestions.cursor() {
            if self.address_range().contains(&at)
                && self.address_query().as_ref() == Some(&self.suggestions.list.input)
            {
                self.address_command(Command::Pick(self.suggestions.revision, at));
                return true;
            }
        }
        self.close_addresses();
        false
    }
    pub(crate) fn toggle_suggestions(&mut self) -> Result<(), String> {
        if self.private || self.isolated || self.player.is_some() {
            return Err("Use the regular browser window.".into());
        }
        self.close_addresses();
        self.suggestions
            .history
            .toggle()
            .map_err(|_| "Could not save address settings. Original file preserved.".to_owned())?;
        self.suggestions.invalidate_imports();
        self.suggestions.watch = None;
        for t in &mut self.tabs {
            t.remember_visit = false;
        }
        Ok(())
    }
    pub(crate) fn toggle_popular(&mut self) -> Result<(), String> {
        if !self.remember_addresses() {
            return Err("Turn on address suggestions in a regular window first.".into());
        }
        self.close_addresses();
        self.suggestions
            .history
            .toggle_popular()
            .map_err(|_| "Could not save address settings. Original file preserved.".to_owned())
    }
    pub(in crate::state) fn address_command(&mut self, command: Command) {
        use Command::*;
        let (revision, at) = match command {
            Toggle => {
                if let Err(e) = self.toggle_suggestions() {
                    self.notice(e)
                }
                return;
            }
            TogglePopular => {
                if let Err(e) = self.toggle_popular() {
                    self.notice(e)
                }
                return;
            }
            Pick(id, i) | Hide(id, i) => (id, i),
        };
        if revision != self.suggestions.revision
            || !self.address_range().contains(&at)
            || self.suggestions.list.tab != Some(self.current().id)
            || self.address_query().as_ref() != Some(&self.suggestions.list.input)
        {
            return;
        }
        let row = self.suggestions.rows()[at].clone();
        if !store::allowed(&row.url) {
            self.close_addresses();
            return;
        }
        if matches!(command, Hide(..)) {
            if edit::composing() {
                return;
            }
            if self.suggestions.history.forget(&row.url).is_err() {
                self.close_addresses();
                self.notice("Could not remove this suggestion. Original file preserved.");
                return;
            }
            self.suggestions.list.hidden = self.suggestions.history.hidden();
            self.show_addresses(true);
            return;
        }
        self.close_addresses();
        // Only an explicit pointer choice can get here while composing.
        // Resolve focus normally and navigate to the stored URL, never to
        // the spelling, reading string or tentative IME candidate.
        if edit::composing() {
            unsafe {
                let _ = SetFocus(Some(self.hwnd));
            }
        }
        if let Kind::Tab(id) = row.kind {
            let space = self.current().space;
            // Recheck the live identity, space and URL. A page could have
            // navigated or closed while the menu was being displayed.
            if let Some(i) = self.tabs.iter().position(|t| {
                t.id == id
                    && t.space == space
                    && !t.held_for_game
                    && t.parked.is_none()
                    && url::Url::parse(&t.url).is_ok_and(|u| u.as_str() == row.url)
            }) {
                self.select(i);
                return;
            }
        }
        self.load(row.url);
    }
}
