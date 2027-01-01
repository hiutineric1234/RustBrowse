//! Toolbar lighting is an input effect, never an application-wide clock.
//! Coalesce high-rate mouse input and end the timer on the final paint.
use super::*;
use crate::paint::Highlight;
use crate::paint::ToPixels;

pub(crate) const TIMER: usize = 3;
const FADE_IN: f32 = 0.090;
const FADE_OUT: f32 = 0.150;

#[derive(Default)]
pub(super) struct Shine {
    position: Option<(i32, i32)>,
    target: Option<(i32, i32)>,
    down: bool,
    intensity: f32,
    last: Option<Instant>,
    running: bool,
}

impl Shine {
    fn sample(&self) -> Option<Highlight> {
        let (x, y) = self.position?;
        Some(Highlight {
            x,
            y,
            pressed: self.down,
            intensity: self.intensity,
        })
    }
    fn step(&mut self, now: Instant) {
        let dt = self
            .last
            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f32());
        self.last = Some(now);
        if let Some(next) = self.target {
            self.position = Some(next);
            self.intensity = (self.intensity + dt / FADE_IN).min(1.);
        } else {
            self.intensity = (self.intensity - dt / FADE_OUT).max(0.);
            if self.intensity == 0. {
                self.position = None;
            }
        }
    }
    fn settled(&self) -> bool {
        self.position == self.target && (self.target.is_none() || self.intensity >= 1.)
    }
    fn stop(&mut self, hwnd: HWND) {
        if self.running {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER);
            }
            self.running = false;
        }
        self.last = None;
    }
}

impl App {
    fn light_enabled(&self) -> bool {
        self.active
            && !self.minimized
            && self.player.is_none()
            && self.fullscreen.is_none()
            && self.colors.glass()
            && self.windual.motion()
            && self.tab_drag.is_none()
            && self.drag.is_none()
    }

    pub(crate) fn toolbar_highlight(&self) -> Option<Highlight> {
        self.light_enabled().then(|| self.shine.sample()).flatten()
    }

    pub(crate) fn reset_shine(&mut self) {
        self.shine.stop(self.hwnd);
        self.shine = Shine::default();
    }

    pub(crate) fn refresh_toolbar(&self, x: i32, width: i32) {
        if self.minimized || self.fullscreen.is_some() {
            return;
        }
        let rect = bx(x, 0, width, HEADER).pixels(self.scale);
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), Some(&rect), false);
        }
    }

    pub(crate) fn move_light(&mut self, point: Option<(i32, i32)>, down: bool) {
        let old = self.shine.position;
        if !self.light_enabled() {
            if old.is_some() {
                self.reset_shine();
                self.refresh_toolbar(0, self.w);
            }
            return;
        }
        let next = point.filter(|&(x, y)| (0..self.w).contains(&x) && (0..HEADER).contains(&y));
        let down = down && next.is_some();
        if next == self.shine.target && down == self.shine.down {
            return;
        }
        self.shine.target = next;
        let click = self.shine.down != down;
        self.shine.down = down;
        if !self.shine.running {
            self.shine.last = Some(Instant::now());
            self.shine.running = unsafe { SetTimer(Some(self.hwnd), TIMER, 16, None) != 0 };
            if !self.shine.running {
                self.shine.intensity = if next.is_some() { 1. } else { 0. };
                self.shine.position = next;
                self.refresh_toolbar(0, self.w);
                return;
            }
        }
        if click || old.is_none() {
            self.light_frame();
        }
    }

    pub(crate) fn light_frame(&mut self) {
        if !self.shine.running {
            return;
        }
        let old = self.shine.position;
        if self.light_enabled() {
            self.shine.step(Instant::now());
            if self.shine.settled() {
                self.shine.stop(self.hwnd);
            }
        } else {
            self.reset_shine();
        }
        for (x, _) in [old, self.shine.position].into_iter().flatten() {
            self.refresh_toolbar(x - Highlight::REACH, 2 * Highlight::REACH);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fade_reverses_and_stops_at_rest() {
        let base = Instant::now();
        let mut s = Shine {
            target: Some((50, 5)),
            ..Default::default()
        };
        let at = |ms| base + Duration::from_millis(ms);
        s.step(at(0));
        s.step(at(100));
        assert!(s.settled() && s.sample().unwrap().intensity == 1.);
        s.target = Some((68, 7));
        s.step(at(116));
        assert!(s.settled() && s.sample().unwrap().x == 68);
        s.target = None;
        s.step(at(180));
        let fading = s.sample().unwrap().intensity;
        assert!(fading > 0. && fading < 1.);
        s.target = Some((89, 6));
        s.step(at(195));
        assert!(s.sample().unwrap().intensity > fading);
        s.target = None;
        s.step(at(350));
        assert!(s.settled() && s.sample().is_none());
    }
}
