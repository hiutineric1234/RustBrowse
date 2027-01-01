//! Only the defaults are written to Play.json. Each live game owns a deadline.
use super::{Alarm, Tone};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const MAX_SECONDS: u32 = 100 * 3600 - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    pub seconds: u32,
    pub alarm: Alarm,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            seconds: 15 * 60,
            alarm: Alarm::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Open,
    Preset(u32),
    Step(Part, i8),
    Tone(Tone),
    Volume(i8),
    Repeats,
    Preview,
    Save,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Hours,
    Minutes,
    Seconds,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Hours, Self::Minutes, Self::Seconds];

    fn units(self) -> (u32, u32) {
        match self {
            Self::Hours => (3600, 100),
            Self::Minutes => (60, 60),
            Self::Seconds => (1, 60),
        }
    }

    pub fn value(self, seconds: u32) -> u32 {
        let (unit, count) = self.units();
        (seconds / unit) % count
    }
}

impl Timer {
    pub fn normalized(self) -> Self {
        Self {
            seconds: self.seconds.clamp(1, MAX_SECONDS),
            alarm: self.alarm.normalized(),
        }
    }

    // A draft may be zero while editing. Only the Start/Save button commits it.
    pub fn edit(&mut self, command: Command) {
        match command {
            Command::Step(part, delta) => {
                let (unit, count) = part.units();
                let old = part.value(self.seconds);
                let new = (old as i32 + i32::from(delta)).rem_euclid(count as i32) as u32;
                self.seconds = self.seconds - old * unit + new * unit;
            }
            Command::Preset(seconds) => self.seconds = seconds.min(MAX_SECONDS),
            Command::Tone(tone) => self.alarm.tone = tone,
            Command::Volume(delta) => {
                self.alarm.level = self.alarm.level.saturating_add_signed(delta).min(100);
            }
            Command::Repeats => self.alarm.plays = self.alarm.plays % 3 + 1,
            Command::Open | Command::Preview | Command::Save => {}
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Countdown {
    pub settings: Timer,
    deadline: Instant,
}

impl Countdown {
    pub fn new(settings: Timer, now: Instant) -> Self {
        let settings = settings.normalized();
        Self {
            settings,
            deadline: now + Duration::from_secs(settings.seconds.into()),
        }
    }

    pub fn due(self, now: Instant) -> bool {
        now >= self.deadline
    }

    pub fn remaining(self, now: Instant) -> u32 {
        let left = self.deadline.saturating_duration_since(now);
        left.as_secs() as u32 + u32::from(left.subsec_nanos() != 0)
    }

    pub fn display(self, now: Instant) -> String {
        let [h, m, s] = Part::ALL.map(|part| part.value(self.remaining(now)));
        format!("{h:02}:{m:02}:{s:02}")
    }

    // With a hidden game, wake only at the deadline. When visible the clock
    // repaints at second boundaries even after a delayed Windows message.
    pub fn wake_ms(self, now: Instant, visible: bool) -> u32 {
        let left = self.deadline.saturating_duration_since(now);
        let ms = left.as_nanos().div_ceil(1_000_000).max(1) as u32;
        if visible {
            (ms - 1) % 1000 + 1
        } else {
            ms
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_fields_wrap_independently_and_bound_untrusted_preferences() {
        let mut t = Timer::default();
        t.edit(Command::Preset(0));
        for part in Part::ALL {
            t.edit(Command::Step(part, -1));
        }
        assert_eq!(t.seconds, MAX_SECONDS);
        let now = Instant::now();
        assert_eq!(Countdown::new(t, now).display(now), "99:59:59");
        t.edit(Command::Step(Part::Minutes, 1));
        assert_eq!(Countdown::new(t, now).display(now), "99:00:59");
        t.edit(Command::Preset(0));
        assert_eq!(t.seconds, 0);
        t.edit(Command::Step(Part::Seconds, 1));
        assert_eq!(t.seconds, 1);
        t.seconds = u32::MAX;
        t.alarm.plays = 0;
        t.alarm.level = 255;
        let t = t.normalized();
        assert_eq!(
            (t.seconds, t.alarm.level, t.alarm.plays),
            (MAX_SECONDS, 100, 1)
        );
    }

    #[test]
    fn clock_uses_deadline_with_ceiling_and_no_hidden_polling() {
        let t = Instant::now();
        let c = Countdown::new(
            Timer {
                seconds: 3661,
                ..Timer::default()
            },
            t,
        );
        assert_eq!(c.display(t), "01:01:01");
        assert_eq!(c.wake_ms(t, false), 3_661_000);
        assert_eq!(c.wake_ms(t, true), 1000);
        assert_eq!(c.wake_ms(t + Duration::from_millis(61055), true), 945);
        assert_eq!(c.display(t + Duration::from_secs(61)), "01:00:00");
        let last = t + Duration::from_secs(3661) - Duration::from_nanos(1);
        assert!(!c.due(last));
        assert_eq!(c.display(last), "00:00:01");
        assert_eq!(c.wake_ms(last, true), 1);
        let late = t + Duration::from_secs(6000);
        assert!(c.due(late));
        assert_eq!(c.display(late), "00:00:00");
    }
}
