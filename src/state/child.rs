//! A site may open a tab using the original WebView2 request. Only the
//! registered opener may establish a child. All IDs refer to live views,
//! never positions in the tab strip, which can change while the engine runs.
use super::*;

impl App {
    pub(super) fn request_window(&mut self, source: u64, request: chromium::WindowRequest) {
        if self.tab_index(source) != Some(self.sel)
            || self.current().page.is_none()
            || self.panel != Panel::Page
            || self.adding_bitwarden
            || self.prefs.mode == Mode::Lite
        {
            return;
        }
        // WebView2 has already verified the gesture. A visible game can
        // follow a target=_blank link or open an authentication window too.
        if self.resting() || self.current().parked.is_some() {
            return;
        }
        let Some(env) = self.env.as_ref() else {
            return;
        };
        self.serial += 1;
        let ticket = self.serial;
        match chromium::create(env, self.hwnd, ticket, self.private) {
            Ok(()) => {
                self.pending_windows.insert(ticket, (source, request));
            }
            Err(e) => self.notice(format!("Unable to open a new tab. {e}")),
        }
    }

    pub(super) fn finish_window(
        &mut self,
        id: u64,
        source: u64,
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
        self.tabs.push(Tab {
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
        });
        if parent == self.sel && self.panel == Panel::Page && !edit::modified(self.edit) {
            // Only isolated windows keep the game controls on the new page.
            if !self.isolated {
                self.player = None;
            }
            self.select(self.tabs.len() - 1);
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
        self.pending_windows
            .retain(|_, (opener, _)| *opener != source);
    }
}
