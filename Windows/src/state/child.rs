//! A site may open a tab using the original WebView2 request. Only the
//! registered opener may establish a child. All IDs refer to live views,
//! never positions in the tab strip, which can change while the engine runs.
use super::*;

impl App {
    pub(super) fn request_window(&mut self, source: u64, request: chromium::WindowRequest) {
        if self.tab_index(source) != Some(self.sel)
            || self.current().page.is_none()
            || self.panel != Panel::Page
            || self.extensions.adding_bitwarden
            || self.prefs.mode == Mode::Lite
        {
            return;
        }
        // WebView2 has already verified the gesture. A visible game can
        // follow a target=_blank link or open an authentication window too.
        if self.resting() || self.current().parked.is_some() {
            return;
        }
        let Some(env) = self.renderer.env.as_ref() else {
            return;
        };
        let ticket = self.renderer.tickets.issue();
        let canvas = self.on_canvas() && !self.isolated;
        match chromium::create(env, self.hwnd, ticket, self.private, !self.isolated) {
            Ok(()) => {
                self.renderer
                    .pending_windows
                    .insert(ticket, (source, canvas, request));
            }
            Err(e) => self.notice(format!("Unable to open a new tab. {e}")),
        }
    }

    pub(super) fn finish_window(
        &mut self,
        id: u64,
        source: u64,
        canvas: bool,
        request: chromium::WindowRequest,
        result: Result<chromium::Page, String>,
    ) {
        let Some(parent) = self.tab_index(source) else {
            return;
        };
        if self.prefs.mode == Mode::Lite
            || (self.isolated
                && (parent != self.sel
                    || self.resting()
                    || self.panel != Panel::Page
                    || edit::modified(self.edit)))
            || self.tabs[parent].page.is_none()
            || self.tabs[parent].parked.is_some()
        {
            return;
        }
        let page = result.and_then(|page| {
            page.appearance(self.prefs.oled);
            request.attach(&page).map_err(|e| e.to_string())?;
            Ok(page)
        });
        let page = match page {
            Ok(p) => p,
            Err(e) => {
                self.notice(format!("Unable to open a new tab. {e}"));
                self.refresh();
                return;
            }
        };
        self.cancel_rail_drag();
        let tab = Tab {
            group: self.tabs[parent].group.clone(),
            space: self.tabs[parent].space,
            url: "about:blank".into(),
            title: "New window".into(),
            ticket: id,
            opener: Some(source),
            return_to: Some(self.tabs[parent].id),
            page: Some(page),
            engine: Some(Engine::Chromium),
            why: "This tab shares Chromium with the page that opened it.",
            ..Tab::home()
        };
        // Keep the real deferred window and its POST body, opener and JS
        // context. Only the way its tab is presented changes on Canvas.
        let focus = parent == self.sel && self.panel == Panel::Page && !edit::modified(self.edit);
        let at = if canvas {
            self.insert_stack_tab(self.tabs[parent].id, tab, true)
        } else {
            self.tabs.push(tab);
            self.tabs.len() - 1
        };
        if focus {
            // Only isolated windows keep the game controls on the new page.
            if !self.isolated {
                self.player = None;
            }
            self.select(at);
        } else {
            // The user may have already switched to another tab or started typing.
            self.layout();
        }
        self.store_tabs();
    }

    pub(super) fn window_closed(&mut self, id: u64) {
        let Some(i) = self.tab_index(id) else {
            return;
        };
        // Ordinary tabs, including restored tabs, cannot close themselves.
        if self.tabs[i].opener.is_some() {
            self.close_tab(i);
        }
    }
    pub(super) fn cancel_windows(&mut self, source: u64) {
        self.renderer
            .pending_windows
            .retain(|_, (opener, _, _)| *opener != source);
    }
}
