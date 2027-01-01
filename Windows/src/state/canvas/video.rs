//! Optional controls for a visible video in the focused document. Detect
//! once on load, selection or audio start. No timers or site-specific styles.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VideoCommand {
    Buttons,
    PlayPause,
    Mute,
    Quieter,
    Louder,
}

impl VideoCommand {
    pub(crate) fn code(self) -> Option<u8> {
        Some(match self {
            Self::Buttons => return None,
            Self::PlayPause => 1,
            Self::Mute => 2,
            Self::Quieter => 3,
            Self::Louder => 4,
        })
    }
    pub(crate) fn hint(self) -> &'static str {
        match self {
            Self::Buttons => "Show or hide video buttons for this tab",
            Self::PlayPause => "Play or pause the main video",
            Self::Mute => "Mute or unmute this video",
            Self::Quieter => "Lower video volume by 10%",
            Self::Louder => "Raise video volume by 10%",
        }
    }
}

fn result_label(result: i32) -> Option<String> {
    match result {
        0..=100 => Some(format!("Video  {result}%")),
        101 => Some("Paused".into()),
        102 => Some("Play requested".into()),
        200..=300 => Some(format!("Muted  {}%", result - 200)),
        _ => None,
    }
}

impl Tab {
    pub(crate) fn video_buttons(&self) -> bool {
        self.page.is_some() && self.video_bar == Some(true)
    }
    fn accept_video(&mut self, generation: u64) -> bool {
        // A navigation or an explicit choice always wins over a late
        // response to a probe of the previous document.
        if self.video_bar.is_some() || self.loading || self.media_generation != generation {
            return false;
        }
        self.video_bar = Some(true);
        true
    }
}

impl App {
    pub(in crate::state) fn detect_video(&self, ticket: u64) {
        let t = self.current();
        if !self.on_canvas()
            || self.minimized
            || t.ticket != ticket
            || t.loading
            || t.video_bar.is_some()
        {
            return;
        }
        if let Some(page) = t.page.as_ref().filter(|p| p.visible) {
            page.detect_video(t.media_generation);
        }
    }
    pub(in crate::state) fn detected_video(&mut self, ticket: u64, generation: u64) {
        if self.current().ticket == ticket
            && self.on_canvas()
            && self.tabs[self.sel].accept_video(generation)
        {
            self.refresh_chrome();
        }
    }
    pub(in crate::state) fn video_action(&mut self, ticket: u64, cmd: VideoCommand) {
        if !self.on_canvas() || self.minimized || ticket == 0 || self.current().ticket != ticket {
            return;
        }
        if cmd == VideoCommand::Buttons {
            if self.panel == Panel::Volume && self.current().page.is_some() {
                self.tabs[self.sel].video_bar = Some(!self.current().video_buttons());
                self.set_panel(Panel::Page);
                self.focus_web();
            }
            return;
        }
        if self.panel != Panel::Page || self.canvas.moving() || !self.current().video_buttons() {
            return;
        }
        let Some(page) = self.current().page.as_ref().filter(|p| p.visible) else {
            return;
        };
        let Some(code) = cmd.code() else {
            return;
        };
        if page.video_action(self.hwnd, ticket, code).is_err() {
            self.notice("The video player could not be reached.");
        }
    }
    pub(in crate::state) fn video_feedback(&mut self, ticket: u64, code: i32) {
        if !self.on_canvas()
            || self.panel != Panel::Page
            || self.current().ticket != ticket
            || !self.current().video_buttons()
        {
            return;
        }
        if let Some(label) = result_label(code) {
            self.canvas.feedback =
                Some((ticket, label, Instant::now() + Duration::from_millis(1450)));
        } else if code == -1 {
            self.notice(
                "No visible video on this page. Embedded players may need their own controls.",
            );
        } else {
            self.notice("This player needs its own controls. Click the video and try again.");
        }
        self.refresh();
    }
    pub(crate) fn video_label(&self, i: usize) -> &str {
        let t = &self.tabs[i];
        if let Some((ticket, label, until)) = &self.canvas.feedback {
            if *ticket == t.ticket && i == self.sel && *until > Instant::now() {
                return label;
            }
        }
        t.display_title()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_controls_respect_user_choice_and_document_lifetime() {
        let mut t = Tab::home();
        let first = t.media_generation;
        t.reset_volume();
        assert!(!t.accept_video(first));
        t.video_bar = Some(false);
        assert!(!t.accept_video(t.media_generation));
        assert_eq!(t.video_bar, Some(false));
        t.reset_volume();
        t.loading = false;
        assert!(t.accept_video(t.media_generation));
        assert_eq!(t.video_bar, Some(true));
        assert!(!t.accept_video(t.media_generation));
    }
    #[test]
    fn a_new_document_drops_the_temporary_control_choice() {
        let mut t = Tab::home();
        t.video_bar = Some(true);
        t.begin_navigation(2);
        t.new_document(1);
        assert_eq!(t.video_bar, Some(true));
        t.new_document(2);
        assert!(t.video_bar.is_none());
        assert!(result_label(301).is_none());
        assert_eq!(result_label(230).as_deref(), Some("Muted  30%"));
    }
}
