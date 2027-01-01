//! Local import selection, asynchronous preview and archive search.
use super::*;

/// Selection and preview jobs exist for one window only.
#[derive(Default)]
pub(crate) struct ImportState {
    pub(crate) archive: transfer::Archive,
    pub(crate) source_root: PathBuf,
    pub(crate) sources: Vec<transfer::local::Source>,
    pub(super) review: Option<transfer::Review>,
}

impl ImportState {
    pub(super) fn new(base: &std::path::Path) -> Result<Self, String> {
        Ok(Self {
            source_root: base
                .parent()
                .ok_or("Missing local data folder.")?
                .to_path_buf(),
            ..Self::default()
        })
    }

    // A running review finishes in the background. Its result is accepted
    // only while the matching preview is still open.
    pub(super) fn retain_for_panel(&mut self, panel: &Panel) {
        if *panel != Panel::Sources && *panel != Panel::Reading && *panel != Panel::Preview {
            self.sources.clear();
        }
        if !matches!(panel, Panel::Archive | Panel::Preview | Panel::ClearArchive) {
            self.archive = Default::default();
        }
    }
}

impl App {
    pub fn archive_field(&self) -> Area {
        let width = (self.w - 80).min(728);
        bx((self.w - width) / 2, HEADER + 82, width - 112, 39)
    }
    pub(super) fn find_imported(&mut self, filter: usize) {
        let Some(query) = edit::submitted_text(self.edit) else {
            return;
        };
        self.imports.archive.search(filter, &query);
        self.scroll = 0;
    }
    pub fn begin_review(&mut self, input: transfer::Input) {
        if self.imports.review.is_some() {
            self.notice("The previous preview is finishing. Try again shortly.");
            return;
        }
        let library = self.library.lock().unwrap().data.clone();
        match input.review(self.base.clone(), library) {
            Ok(job) => {
                self.imports.review = Some(job);
                self.set_panel(Panel::Reading);
            }
            Err(_) => self.notice("Could not start the preview. Try again."),
        }
    }
    pub(super) fn review_back(&mut self) {
        self.set_panel(if self.imports.sources.is_empty() {
            Panel::Import
        } else {
            Panel::Sources
        });
    }
    pub(super) fn open_archive(&mut self, filter: usize) {
        if self.panel == Panel::Archive {
            self.find_imported(filter);
        } else {
            match self.imports.archive.load(&self.base) {
                Ok(()) => {
                    self.imports.archive.search(filter, "");
                    self.set_panel(Panel::Archive);
                }
                Err(e) => self.notice(e),
            }
        }
    }
    pub(super) fn choose_import_file(&mut self) {
        if self.panel == Panel::Import {
            if let Some(file) = transfer::choose(self.hwnd) {
                self.begin_review(transfer::Input::File(file));
            }
        }
    }
    pub(super) fn toggle_import_kind(&mut self, i: usize) {
        if let Some(plan) = self.imports.archive.preview.as_mut() {
            if i < plan.counts.len() && plan.counts[i] > 0 {
                plan.chosen[i] = !plan.chosen[i];
            }
        }
    }
    pub(super) fn toggle_import_sync(&mut self) {
        if let Some(plan) = self.imports.archive.preview.as_mut() {
            if plan.can_share && plan.chosen[0] {
                plan.library = !plan.library;
            }
        }
    }
    pub(super) fn poll_import(&mut self) {
        if self
            .imports
            .review
            .as_ref()
            .is_some_and(|job| job.is_finished())
        {
            let result = self
                .imports
                .review
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Unable to prepare a preview.".into()));
            // Leaving the preview before the read completes discards its result.
            if self.panel == Panel::Reading {
                match result {
                    Ok(archive) => {
                        self.imports.archive = archive;
                        self.set_panel(Panel::Preview);
                    }
                    Err(e) => {
                        self.review_back();
                        self.notice(e);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_search_survives_confirmation_and_clears_on_exit() {
        let mut imports = ImportState::default();
        imports.archive.query = "fixture".into();
        for panel in [Panel::Preview, Panel::Archive, Panel::ClearArchive] {
            imports.retain_for_panel(&panel);
            assert_eq!(imports.archive.query, "fixture");
        }
        imports.retain_for_panel(&Panel::Page);
        assert!(imports.archive.query.is_empty());
    }
}
