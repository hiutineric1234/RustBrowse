//! One short selection cue at a time. In a split, draw it next to the page
//! that received input. The rail stays selected without a second timer.
use super::*;
use crate::paint::{Canvas, ToPixels};
use split::Pane;

pub(crate) const TIMER: usize = 4;
const DURATION: Duration = Duration::from_millis(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Position {
    Rail,
    Grid,
    Main,
}

#[derive(Clone, Copy)]
struct Mark {
    position: Position,
    track: Area,
    background: u32,
    ink: u32,
}

#[derive(Default)]
pub(super) struct Selection {
    previous: Option<(Pane, Position)>,
    track: Option<Mark>,
    started: Option<Instant>,
    trim: i32,
    #[cfg(debug_assertions)]
    changes: u32,
    #[cfg(debug_assertions)]
    paints: u32,
}

fn remaining(elapsed: Duration, length: i32) -> i32 {
    let phase = (elapsed.as_secs_f32() / DURATION.as_secs_f32()).min(1.);
    (length.max(0) as f32 * (1. - phase).powi(3)).round() as i32
}

impl Mark {
    fn trim(self, elapsed: Duration) -> i32 {
        let length = match self.position {
            Position::Rail => 8,
            Position::Main | Position::Grid => self.track.w - (self.track.w / 9).max(24),
        };
        remaining(elapsed, length)
    }
    fn paint(self, p: &Canvas, area: Area, trim: i32) {
        if self.position == Position::Rail {
            p.rounded(stripe(area, trim), 1, self.ink);
        } else {
            let keep = (area.w - trim).max(1);
            if trim > 0 {
                p.fill(area, crate::paint::mix(self.background, self.ink, 65));
            }
            p.fill(bx(area.x, area.y, keep, area.h), self.ink);
        }
    }
}

fn stripe(mut area: Area, trim: i32) -> Area {
    let pad = trim.min((area.h - 1).max(0) / 2);
    area.y += pad;
    area.h -= 2 * pad;
    area
}

impl Selection {
    fn stop(&mut self, hwnd: HWND) {
        if self.started.take().is_some() {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER);
            }
        }
        self.trim = 0;
    }

    fn invalidate(&self, hwnd: HWND, scale: f32) {
        if let Some(mark) = self.track {
            let bounds = mark.track.pixels(scale);
            unsafe {
                let _ = InvalidateRect(Some(hwnd), Some(&bounds), false);
            }
        }
    }

    fn should_start(&mut self, pane: Pane, position: Position, motion: bool) -> bool {
        let now = (pane, position);
        let previous = self.previous.replace(now);
        motion && previous.is_some_and(|old| old != now)
    }
}

impl App {
    fn selection_motion(&self) -> bool {
        self.active
            && !self.minimized
            && self.windual.motion()
            && !self.colors.high()
            && self.player.is_none()
            && self.fullscreen.is_none()
            && self.panel == Panel::Page
            && self.tab_drag.is_none()
            && self.drag.is_none()
            && !self.peek_rail
    }

    pub(crate) fn begin_selection_paint(&mut self) {
        self.selection.track = None;
    }
    pub(crate) fn end_selection_paint(&mut self) {
        // The active tab may have scrolled off the sidebar. Never paint at
        // a previous row's coordinates after a scroll, drag or collapse.
        if self.selection.track.is_none() {
            self.selection.stop(self.hwnd);
        }
    }

    pub(crate) fn paint_selection(
        &mut self,
        p: &Canvas,
        pane: Pane,
        area: Area,
        bg: u32,
        accent: u32,
    ) {
        // The popup uses different coordinates. Keep both views static while expanded.
        if self.peek_rail || self.splitting() {
            p.selected_tab(area, bg, accent);
            return;
        }
        let (track, ink) = p.selection_surface(area, bg, accent);
        let mark = Mark {
            position: Position::Rail,
            track,
            background: bg,
            ink,
        };
        let trim = self.start_selection(pane, mark);
        mark.paint(p, track, trim);
    }

    pub(crate) fn paint_split_selection(
        &mut self,
        p: &Canvas,
        pane: Pane,
        cap: Area,
        main: bool,
        background: u32,
        ink: u32,
    ) {
        let height = cap.h.min(2);
        let mark = Mark {
            position: if main { Position::Main } else { Position::Grid },
            track: bx(cap.x, cap.y + cap.h - height, cap.w, height),
            ink,
            background,
        };
        let trim = self.start_selection(pane, mark);
        mark.paint(p, bx(0, cap.h - height, cap.w, height), trim);
    }

    fn start_selection(&mut self, pane: Pane, mark: Mark) -> i32 {
        let motion = self.selection_motion();
        let cue = &mut self.selection;
        if cue.should_start(pane, mark.position, motion) {
            cue.stop(self.hwnd);
            if mark.trim(Duration::ZERO) > 0
                && unsafe { SetTimer(Some(self.hwnd), TIMER, 16, None) } != 0
            {
                cue.started = Some(Instant::now());
                #[cfg(debug_assertions)]
                {
                    cue.changes += 1;
                }
                cue.trim = mark.trim(Duration::ZERO);
            }
        } else if !motion {
            cue.stop(self.hwnd);
        }
        cue.track = Some(mark);
        if let Some(start) = cue.started {
            cue.trim = mark.trim(start.elapsed());
        }
        cue.trim
    }

    pub(crate) fn finish_indicator(&mut self) {
        if self.selection.started.is_some() {
            self.selection.stop(self.hwnd);
            self.selection.invalidate(self.hwnd, self.scale);
        }
    }
    pub(crate) fn indicator_frame(&mut self) {
        let Some(start) = self.selection.started else {
            return;
        };
        let trim = self.selection.track.map_or(0, |m| m.trim(start.elapsed()));
        if trim == 0 || !self.selection_motion() {
            self.finish_indicator();
        } else if trim != self.selection.trim {
            self.selection.trim = trim;
            self.selection.invalidate(self.hwnd, self.scale);
        }
    }

    #[cfg(debug_assertions)]
    pub(crate) fn indicator_probe(&self) -> (bool, u32, u32, bool) {
        let cue = &self.selection;
        (
            self.selection_motion(),
            cue.changes,
            cue.paints,
            cue.started.is_some() || cue.trim != 0,
        )
    }

    pub(crate) fn paint_indicator(&mut self, dc: HDC, damage: RECT) -> bool {
        let Some(mark) = self.selection.track else {
            return false;
        };
        // Any update coalesced with a layout or a larger paint goes through
        // the normal path, which also refreshes all the hit targets.
        if self.minimized
            || (mark.position == Position::Rail && self.rail_width() == 0)
            || (mark.position != Position::Rail && !self.splitting())
            || mark.track.pixels(self.scale) != damage
        {
            return false;
        }
        #[cfg(debug_assertions)]
        {
            self.selection.paints += 1;
        }
        let buffer = Canvas::region(dc, mark.track, self.scale);
        let local = bx(0, 0, mark.track.w, mark.track.h);
        buffer.fill(bx(0, 0, local.w + 1, local.h + 1), mark.background);
        mark.paint(&buffer, local, self.selection.trim);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_motion_initial_and_repeated_paints_are_static() {
        let mut cue = Selection::default();
        use Position::*;
        assert!(!cue.should_start(Pane::Tab(1), Rail, true));
        assert!(!cue.should_start(Pane::Tab(2), Rail, false));
        assert!(!cue.should_start(Pane::Tab(2), Rail, true));
        assert!(cue.should_start(Pane::Tab(1), Rail, true));
        assert!(cue.should_start(Pane::Play, Rail, true));
        assert!(!cue.should_start(Pane::Play, Rail, true));
        assert!(!cue.should_start(Pane::Tab(2), Rail, false));
    }
    #[test]
    fn only_new_pane_or_layout_starts_a_caption_cue() {
        use Position::*;
        let mut cue = Selection::default();
        let first = Pane::Tab(1);
        let second = Pane::Tab(2);
        assert!(!cue.should_start(first, Grid, true));
        assert!(cue.should_start(second, Grid, true));
        assert!(!cue.should_start(second, Grid, true));
        assert!(cue.should_start(second, Main, true));
        assert!(!cue.should_start(first, Main, false));
        assert!(!cue.should_start(first, Main, true));
        assert!(cue.should_start(second, Main, true));
        assert!(cue.should_start(first, Main, true));
    }
    #[test]
    fn underline_fits_small_panes_and_completes_without_a_tail() {
        for w in [1, 16, 24, 25, 148, 480, 1000, 3440] {
            let cue = Mark {
                position: Position::Grid,
                track: bx(100, 40, w, 2),
                ink: 0,
                background: 0,
            };
            let mut last = 0;
            for t in 0..=240 {
                let width = w - cue.trim(Duration::from_millis(t));
                assert!(width >= w.min(24) && width >= last && width <= w);
                last = width;
            }
            assert_eq!(cue.trim(DURATION), 0);
            assert_eq!(last, w);
        }
    }
    #[test]
    fn marker_stays_visible_and_centered_then_stops_in_the_static_position() {
        let target = bx(23, 85, 3, 26);
        let mut last = 0;
        for ms in 0..=300 {
            let r = stripe(target, remaining(Duration::from_millis(ms), 8));
            assert!(r.h >= last && r.h >= 10 && r.h <= target.h);
            assert_eq!((r.x, r.cy(), r.w), (target.x, target.cy(), target.w));
            last = r.h;
        }
        assert_eq!(remaining(DURATION, 8), 0);
        assert_eq!(stripe(target, remaining(Duration::MAX, 8)), target);
    }
}
