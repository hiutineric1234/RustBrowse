//! Local music playback and the current browser tab's audio controls.
use super::*;

impl App {
    pub(super) fn sound(&mut self, c: music::Control) {
        if self.panel == Panel::Music {
            if let Err(e) = self.music.command(self.hwnd, c) {
                self.notice(e);
            }
        } else if self.panel == Panel::Volume {
            let t = &mut self.tabs[self.sel];
            let Some(page) = t.page.as_mut() else {
                self.notice("Open a Chromium tab to adjust its sound.");
                return;
            };
            let current = t.volume.level;
            t.volume.change(c);
            if current != t.volume.level || matches!(c, music::Control::Level(_)) {
                t.boost_id = (t.boost_id & !1).wrapping_add(2);
                t.retry_volume = None;
                if t.volume.level == 0 && page.mute_tab(true) {
                    // Includes Web Audio, cross-origin frames and future sound.
                    // Keep the mute until a later gain change actually succeeds.
                    t.applied = 0;
                } else if page
                    .volume(self.hwnd, t.ticket, t.boost_id, t.volume.level)
                    .is_err()
                {
                    t.volume.level = t.applied;
                    self.notice("Could not adjust this page.");
                }
            }
        }
        self.refresh();
    }
}
