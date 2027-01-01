//! Only this pass positions web content. Reuse each tab's existing controller
//! and distinguish hidden, manually paused and externally hosted pages.
use super::*;

#[derive(Default)]
pub(super) struct PlaybackErrors {
    pub pause: bool,
    pub mute: bool,
}
impl App {
    pub(super) fn position_views(
        &mut self,
        split: Option<&split::Plan>,
        show: bool,
    ) -> PlaybackErrors {
        let mut failed = PlaybackErrors::default();
        let bounds = self.bounds();
        let guard = self.on_canvas();
        let mut guards = Vec::new();
        for (index, t) in self.tabs.iter_mut().enumerate() {
            let rect = split.and_then(|layout| layout.content(t.id));
            let visible = show
                && if split.is_some() {
                    rect.is_some()
                } else {
                    index == self.sel
                };
            let bounds = rect.map_or(bounds, |area| area.pixels(self.scale));
            if visible {
                t.hidden = None
            } else if t.live() && t.hidden.is_none() {
                t.hidden = Some(Instant::now());
            }
            if let Some(p) = t.page.as_mut() {
                if let Some(player) = self
                    .player
                    .as_ref()
                    .filter(|_| self.isolated || index == self.sel)
                {
                    if player.mode != Profile::Pause {
                        p.resume();
                    }
                    if !p.mute(player.muted()) {
                        failed.mute = true;
                    }
                    p.position(bounds, visible, player.mode == Profile::Afk);
                    if player.mode == Profile::Pause
                        && !t.loading
                        && !p.suspend(self.hwnd, t.ticket, true)
                    {
                        failed.pause = true;
                    }
                } else if let Some(mode) = t.parked {
                    if mode != Profile::Pause {
                        p.resume();
                    }
                    if mode == Profile::Focus && !p.mute(t.held_for_game) {
                        failed.mute = true;
                    }
                    p.position(bounds, false, false);
                    if mode == Profile::Pause && !t.loading && !p.suspend(self.hwnd, t.ticket, true)
                    {
                        t.parked = Some(Profile::Focus);
                        if !p.mute(t.held_for_game) {
                            failed.mute = true;
                        }
                    }
                } else {
                    p.position(bounds, visible, self.prefs.saver);
                }
            }
            if let Some(s) = t.servo.as_mut() {
                s.position(bounds, visible);
            }
            if guard && visible && index != self.sel && t.needs_canvas_guard() {
                guards.push(bounds);
            }
        }
        self.place_canvas_guards(&guards);
        failed
    }
}
