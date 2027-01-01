//! Attach asynchronous WebView2 results to the matching window, extension or page.
use super::*;
use std::ops::ControlFlow;

/// Keep WebView2 resources on the apartment that created them. Each window
/// has a single sequence for tabs, popup deferrals and extension controllers.
#[derive(Default)]
pub(crate) struct RendererState {
    pub(crate) chromium_pids: Vec<u32>,
    pub(super) env: Option<chromium::Environment>,
    starting: bool,
    epoch: u64,
    pub(super) tickets: Tickets,
    pub(super) pending_windows:
        std::collections::BTreeMap<u64, (u64, bool, chromium::WindowRequest)>,
    pub(super) servo_failed: std::collections::HashSet<String>,
}

impl RendererState {
    // Multiple tabs can wait on one WebView2 environment.
    fn begin_start(&mut self) -> Option<u64> {
        if self.starting || self.env.is_some() {
            return None;
        }
        self.starting = true;
        self.epoch += 1;
        Some(self.epoch)
    }

    fn complete_start(&mut self, epoch: u64) -> bool {
        if epoch != self.epoch {
            return false;
        }
        self.starting = false;
        true
    }

    pub(super) fn cancel_pending(&mut self) {
        // Ignore late completions after Chromium Off. Keep the monotonically
        // increasing ticket sequence for future visits in the same window.
        self.epoch += 1;
        self.pending_windows.clear();
        self.starting = false;
    }
}

#[derive(Default)]
pub(super) struct Tickets(u64);

impl Tickets {
    // Zero is the inactive ticket for a sleeping tab or a closed controller.
    pub(super) fn issue(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

impl App {
    pub(super) fn init_edge(&mut self, id: u64) {
        if self.prefs.mode == Mode::Lite {
            return;
        }
        let err = if let Some(env) = &self.renderer.env {
            chromium::create(
                env,
                self.hwnd,
                id,
                self.private,
                !self.isolated && self.extensions.host_ticket != id,
            )
            .err()
        } else if let Some(epoch) = self.renderer.begin_start() {
            chromium::start(
                self.hwnd,
                &self.base.join("WebView2"),
                epoch,
                // Play has its own persistent WebView2 folder. Enabling its
                // extension API does not install or share any extensions.
                !self.private,
            )
            .err()
        } else {
            None
        };
        if let Some(e) = err {
            self.renderer.starting = false;
            if id == self.extensions.host_ticket {
                self.extension_host_error(e.to_string());
                return;
            }
            if let Some(i) = self.tab_index(id) {
                self.tabs[i].fail(format!("WebView2 could not start. {e}"));
            }
        }
    }

    pub(super) fn environment_ready(
        &mut self,
        epoch: u64,
        res: Result<chromium::Environment, String>,
    ) -> ControlFlow<()> {
        if !self.renderer.complete_start(epoch) {
            return ControlFlow::Break(());
        }
        match res {
            Ok(env) => {
                let _ = chromium::observe(self.hwnd, &env);
                self.renderer.env = Some(env);
                if self.extensions.host_ticket != 0 {
                    self.init_edge(self.extensions.host_ticket);
                }
                let waiting = self
                    .tabs
                    .iter()
                    .filter(|t| t.engine == Some(Engine::Chromium) && t.loading && t.page.is_none())
                    .map(|t| t.ticket)
                    .collect::<Vec<_>>();
                for id in waiting {
                    self.init_edge(id);
                }
            }
            Err(e) => {
                if self.extensions.host_ticket != 0 {
                    self.extension_host_error(e.clone());
                }
                for t in &mut self.tabs {
                    if t.engine == Some(Engine::Chromium) && t.loading {
                        t.fail(format!("WebView2 unavailable. {e}"));
                    }
                }
                self.game_loaded(false);
            }
        }
        self.layout();
        ControlFlow::Continue(())
    }

    /// Popup and extension requests complete their own lifecycle. Stale tickets
    /// cannot run the normal tab's post-event work after they are discarded.
    pub(super) fn page_created(
        &mut self,
        id: u64,
        res: Result<chromium::Page, String>,
    ) -> ControlFlow<()> {
        if let Ok(p) = &res {
            if !self.isolated && self.extensions.host_ticket != id {
                p.watch_icons(self.hwnd, id);
            }
            if !self.renderer.chromium_pids.contains(&p.pid) {
                self.renderer.chromium_pids.push(p.pid);
            }
        }
        if let Some((source, canvas, request)) = self.renderer.pending_windows.remove(&id) {
            self.finish_window(id, source, canvas, request, res);
            self.schedule();
            return ControlFlow::Break(());
        }
        if id == self.extensions.host_ticket && id != 0 {
            self.extensions.host_ticket = 0;
            match res {
                Ok(page) => {
                    self.extensions.host = Some(page);
                    self.query_extensions();
                    self.refresh();
                }
                Err(e) => self.extension_host_error(e),
            }
            return ControlFlow::Break(());
        }
        let Some(i) = self.tab_index(id) else {
            drop(res);
            self.refresh();
            return ControlFlow::Break(());
        };
        if self.prefs.mode == Mode::Lite {
            return ControlFlow::Break(());
        }
        let t = &mut self.tabs[i];
        match res {
            Ok(page) => {
                page.appearance(self.prefs.oled);
                // An externally hosted runtime must never receive an
                // unrelated process limit or a misleading status label.
                if self
                    .game_job
                    .as_ref()
                    .is_some_and(|job| !job.contains(page.pid))
                {
                    self.game_job = None;
                }
                let result = page.open(&t.url);
                if let Err(e) = result {
                    t.fail(e.to_string());
                } else {
                    t.page = Some(page);
                }
            }
            Err(e) => t.fail(format!("Unable to open Chromium. {e}")),
        }
        if self.isolated && i == self.sel && self.tabs[i].error.is_some() {
            self.game_loaded(false);
        }
        self.layout();
        if !self.isolated
            && !self.private
            && self.tabs[i].page.is_some()
            && self.tabs.iter().filter(|t| t.page.is_some()).count() == 1
        {
            self.query_extensions();
        }
        if self.sel == i
            && self.panel == Panel::Page
            && self.active
            && !edit::modified(self.edit)
            && unsafe { GetFocus() } != self.edit
        {
            self.focus_web();
        }
        ControlFlow::Continue(())
    }

    pub(super) fn renderer_exited(&mut self, pid: u32) {
        self.renderer.chromium_pids.retain(|p| *p != pid);
        if self.renderer.chromium_pids.is_empty()
            && self
                .tabs
                .iter()
                .all(|t| t.engine != Some(Engine::Chromium) || t.ticket == 0)
        {
            self.renderer.env = None;
        }
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::RendererState;

    #[test]
    fn a_late_start_cannot_replace_a_restarted_environment() {
        let mut renderer = RendererState::default();
        let tab = renderer.tickets.issue();
        let first = renderer.begin_start().unwrap();
        assert!(renderer.begin_start().is_none());
        renderer.cancel_pending();
        let restarted = renderer.begin_start().unwrap();
        assert!(!renderer.complete_start(first));
        assert!(renderer.starting);
        assert!(renderer.complete_start(restarted));
        assert!(!renderer.starting);
        assert_ne!(tab, 0);
        assert!(renderer.tickets.issue() > tab);
    }
}
