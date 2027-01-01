//! Play can use the current tab or a separate WebView2 data directory via --play.
//! These controls only affect the game view.
mod alarm;
mod budget;
mod display;
pub use display::Display;
mod timer;
pub(crate) mod usage;
use crate::model::{self, write_atomic};
pub use alarm::{Alarm, Tone, Voice};
pub use budget::{Budget, GameJob};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{Duration, Instant},
};
pub use timer::{Command as TimerCommand, Countdown, Part, Timer};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub enum Profile {
    #[default]
    Focus,
    Afk,
    Pause,
}
impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Focus => "Focus",
            Self::Afk => "AFK",
            Self::Pause => "Pause",
        }
    }
}
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum Trigger {
    #[default]
    Manual,
    Minimize,
    Blur60,
    Blur300,
}
impl Trigger {
    pub fn next(self) -> Self {
        match self {
            Self::Manual => Self::Minimize,
            Self::Minimize => Self::Blur60,
            Self::Blur60 => Self::Blur300,
            Self::Blur300 => Self::Manual,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Manual => "Off",
            Self::Minimize => "When minimized",
            Self::Blur60 => "Away for 1 min",
            Self::Blur300 => "Away for 5 min",
        }
    }
    pub fn delay(self) -> Option<Duration> {
        match self {
            Self::Blur60 => Some(Duration::from_secs(60)),
            Self::Blur300 => Some(Duration::from_secs(300)),
            _ => None,
        }
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    pub keep_screen_on: bool,
    pub fullscreen_on_start: bool,
    pub mute: bool,
    pub trigger: Trigger,
    pub cpu: Budget,
    pub timer: Timer,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            keep_screen_on: true,
            fullscreen_on_start: false,
            mute: true,
            trigger: Trigger::Manual,
            cpu: Budget::Auto,
            timer: Timer::default(),
        }
    }
}
impl Options {
    fn normalized(self) -> Self {
        Self {
            timer: self.timer.normalized(),
            ..self
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Transition {
    Stable,
    Automatic,
    Elapsed(Alarm),
}

pub struct Player {
    pub mode: Profile,
    pub options: Options,
    settings_readable: bool,
    pub automatic: bool,
    pub pending_full: bool,
    pub away: Option<Instant>,
    pub countdown: Option<Countdown>,
    wait_for_return: bool,
}
impl Player {
    pub fn new(base: &Path) -> Self {
        let loaded = model::read_options::<Options>(&base.join("Play.json"));
        Self {
            mode: Profile::Focus,
            settings_readable: loaded.is_ok(),
            options: loaded.unwrap_or_default().normalized(),
            automatic: false,
            pending_full: false,
            away: None,
            countdown: None,
            wait_for_return: false,
        }
    }
    pub fn reload_options(&mut self, base: &Path) -> Result<(), String> {
        self.options = model::read_options::<Options>(&base.join("Play.json"))
            .map_err(|_| "Play settings could not be read. Original preserved.".to_string())?
            .normalized();
        self.settings_readable = true;
        Ok(())
    }
    // Both the browser's Settings window and the separate Play process can
    // edit this profile. Merge the selected field into the latest revision.
    pub fn change_options(
        &mut self,
        base: &Path,
        change: impl FnOnce(&mut Options),
    ) -> Result<(), String> {
        let update = || -> Result<std::fs::File, String> {
            std::fs::create_dir_all(base).map_err(|e| e.to_string())?;
            let lock = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(base.join("Play.lock"))
                .map_err(|e| e.to_string())?;
            lock.try_lock()
                .map_err(|_| "Play settings are busy. Please try again.".to_string())?;
            Ok(lock)
        };
        let _lock = update()?;
        self.reload_options(base)?;
        change(&mut self.options);
        self.save(base)
    }
    pub fn save(&self, base: &Path) -> Result<(), String> {
        if !self.settings_readable {
            return Err("Play settings could not be read. Original preserved. Changes last for this window.".into());
        }
        write_atomic(
            &base.join("Play.json"),
            &serde_json::to_vec_pretty(&self.options).unwrap(),
        )
        .map_err(|e| e.to_string())
    }
    pub fn manual(&mut self, next: Profile) {
        self.mode = next;
        self.automatic = false;
        self.away = None;
        self.countdown = None;
        self.wait_for_return = false;
    }

    /// Docking is a change of presentation, never an AFK trigger. Drop
    /// transient away state and alarms without changing the saved options
    /// or resuming an explicitly paused game.
    pub fn disable_afk(&mut self) -> bool {
        let resume = self.mode == Profile::Afk;
        if resume
            || self.away.is_some()
            || self.automatic
            || self.countdown.is_some()
            || self.wait_for_return
        {
            self.manual(if resume { Profile::Focus } else { self.mode });
        }
        resume
    }

    pub fn start_timer(&mut self, settings: Timer, now: Instant) {
        self.manual(Profile::Afk);
        self.countdown = Some(Countdown::new(settings, now));
    }

    pub fn update(&mut self, active: bool, minimized: bool, now: Instant) -> Transition {
        let present = active && !minimized;
        if let Some(timer) = self.countdown {
            if !timer.due(now) {
                return Transition::Stable;
            }
            self.manual(Profile::Focus);
            // A minimize/away rule must not immediately undo the deadline.
            self.wait_for_return = !present;
            return Transition::Elapsed(timer.settings.alarm);
        }
        if self.wait_for_return && !present {
            return Transition::Stable;
        }
        self.wait_for_return = false;
        if present {
            self.away = None;
        } else {
            self.away.get_or_insert(now);
        }
        let auto = match self.options.trigger {
            Trigger::Manual => false,
            Trigger::Minimize => minimized,
            t => self
                .away
                .zip(t.delay())
                .is_some_and(|(start, delay)| now.saturating_duration_since(start) >= delay),
        };
        if self.mode == Profile::Focus && auto {
            self.mode = Profile::Afk;
            self.automatic = true;
            return Transition::Automatic;
        }
        if self.automatic && !auto {
            self.mode = Profile::Focus;
            self.automatic = false;
            return Transition::Automatic;
        }
        Transition::Stable
    }
    pub fn needs_clock(&self) -> bool {
        self.mode == Profile::Focus && self.away.is_some() && self.options.trigger.delay().is_some()
    }
    pub fn muted(&self) -> bool {
        self.mode == Profile::Pause || self.mode == Profile::Afk && self.options.mute
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corrupt_play_preferences_are_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Play.json");
        let original = Player::new(dir.path());
        original.save(dir.path()).unwrap();
        std::fs::write(&path, b"{unfinished").unwrap();
        let mut p = Player::new(dir.path());
        p.options.fullscreen_on_start = true;
        assert!(p.save(dir.path()).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"{unfinished");
    }
    #[test]
    fn two_windows_merge_play_settings_without_changing_the_profile() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("Play");
        let mut settings = Player::new(&base);
        let mut game = Player::new(&base);
        game.manual(Profile::Afk);
        game.change_options(&base, |o| o.cpu = Budget::Half)
            .unwrap();
        settings.change_options(&base, |o| o.mute = false).unwrap();
        game.reload_options(&base).unwrap();
        assert!(!game.muted());
        assert_eq!(game.mode, Profile::Afk);
        assert_eq!(game.options.cpu, Budget::Half);
        assert!(!dir.path().join("Play.json").exists());
        let path = base.join("Play.json");
        std::fs::write(&path, b"{invalid").unwrap();
        assert!(settings
            .change_options(&base, |o| o.trigger = Trigger::Minimize)
            .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{invalid");
    }
    #[test]
    fn fullscreen_preference_is_opt_in_and_remembers_other_options() {
        let mut o: Options = serde_json::from_str(r#"{"mute":false,"trigger":"Blur300"}"#).unwrap();
        assert!(!o.fullscreen_on_start);
        assert!(o.keep_screen_on);
        o.keep_screen_on = false;
        assert_eq!(o.cpu, Budget::Auto);
        o.fullscreen_on_start = true;
        let o: Options = serde_json::from_slice(&serde_json::to_vec(&o).unwrap()).unwrap();
        assert!(o.fullscreen_on_start);
        assert!(!o.keep_screen_on);
        assert_eq!(o.trigger, Trigger::Blur300);
        assert!(!o.mute);
    }
    #[test]
    fn docking_disarms_afk_silently_and_preserves_preferences_and_manual_pause() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Player::new(dir.path());
        let now = Instant::now();
        p.options.trigger = Trigger::Blur60;
        p.options.mute = false;
        p.start_timer(
            Timer {
                seconds: 60,
                alarm: Alarm::default(),
            },
            now,
        );
        assert!(p.disable_afk());
        assert!(p.countdown.is_none());
        assert_eq!(p.mode, Profile::Focus);
        assert_eq!(
            p.update(true, false, now + Duration::from_secs(61)),
            Transition::Stable
        );
        assert!(!p.disable_afk());
        p.update(false, false, now);
        assert!(p.needs_clock());
        p.disable_afk();
        assert!(!p.needs_clock());
        assert_eq!(p.options.trigger, Trigger::Blur60);
        assert!(!p.options.mute);
        p.manual(Profile::Pause);
        assert!(!p.disable_afk());
        assert_eq!(p.mode, Profile::Pause);
    }

    #[test]
    fn timed_afk_is_independent_of_minimize_and_away_rules() {
        let dir = tempfile::tempdir().unwrap();
        for trigger in [
            Trigger::Manual,
            Trigger::Minimize,
            Trigger::Blur60,
            Trigger::Blur300,
        ] {
            let mut p = Player::new(dir.path());
            p.options.trigger = trigger;
            let start = Instant::now();
            let end = start + Duration::from_secs(600);
            let alarm = Alarm::default();
            p.start_timer(
                Timer {
                    seconds: 600,
                    alarm,
                },
                start,
            );
            assert_eq!(p.mode, Profile::Afk);
            assert!(p.muted());
            assert!(!p.automatic);
            assert_eq!(p.update(false, true, start), Transition::Stable);
            assert_eq!(
                p.update(true, false, end - Duration::from_nanos(1)),
                Transition::Stable
            );
            assert_eq!(p.mode, Profile::Afk);
            assert_eq!(p.update(false, true, end), Transition::Elapsed(alarm));
            assert_eq!(p.mode, Profile::Focus);
            assert!(!p.muted());
            assert!(p.countdown.is_none());
            let later = end + Duration::from_secs(1000);
            assert_eq!(p.update(false, true, later), Transition::Stable);
            assert!(!p.needs_clock());
            assert_eq!(p.update(true, false, later), Transition::Stable);
            p.update(false, true, later);
            p.update(false, true, later + Duration::from_secs(300));
            assert_eq!(p.automatic, trigger != Trigger::Manual);
        }
    }

    #[test]
    fn manual_switches_cancel_silently_and_restart_replaces_deadline() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Player::new(dir.path());
        let start = Instant::now();
        let settings = Timer {
            seconds: 5,
            ..Timer::default()
        };
        for mode in [Profile::Focus, Profile::Pause, Profile::Afk] {
            p.start_timer(settings, start);
            p.manual(mode);
            assert!(p.countdown.is_none());
            assert_eq!(
                p.update(true, false, start + Duration::from_secs(10)),
                Transition::Stable
            );
            assert_eq!(p.mode, mode);
        }
        p.start_timer(settings, start);
        p.start_timer(settings, start + Duration::from_secs(3));
        assert_eq!(
            p.update(true, false, start + Duration::from_secs(6)),
            Transition::Stable
        );
        assert_eq!(
            p.update(true, false, start + Duration::from_secs(60)),
            Transition::Elapsed(settings.alarm)
        );
        assert_eq!(
            p.update(true, false, start + Duration::from_secs(61)),
            Transition::Stable
        );
    }

    #[test]
    fn old_preferences_and_concurrent_edits_do_not_rearm_or_change_a_live_timer() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        std::fs::write(
            base.join("Play.json"),
            br#"{"mute":false,"trigger":"Blur300"}"#,
        )
        .unwrap();
        let mut game = Player::new(base);
        let mut editor = Player::new(base);
        assert_eq!(game.options.timer, Timer::default());
        let start = Instant::now();
        let settings = Timer {
            seconds: 11,
            ..Timer::default()
        };
        game.start_timer(settings, start);
        editor
            .change_options(base, |o| {
                o.timer.seconds = 20;
                o.timer.alarm.tone = Tone::Off;
            })
            .unwrap();
        game.reload_options(base).unwrap();
        assert_eq!(game.options.trigger, Trigger::Blur300);
        assert!(!game.muted());
        assert_eq!(game.options.timer.seconds, 20);
        assert_eq!(
            game.update(true, false, start + Duration::from_secs(11)),
            Transition::Elapsed(settings.alarm)
        );
        let fresh = Player::new(base);
        assert_eq!(fresh.options.timer.alarm.tone, Tone::Off);
        assert!(fresh.countdown.is_none());
        assert_eq!(fresh.mode, Profile::Focus);
    }

    #[test]
    fn auto_afk_only_resumes_an_automatic_transition() {
        let mut p = Player {
            mode: Profile::Focus,
            automatic: false,
            pending_full: false,
            away: None,
            countdown: None,
            wait_for_return: false,
            options: Options::default(),
            settings_readable: true,
        };
        let t = Instant::now();
        assert_eq!(p.update(false, true, t), Transition::Stable);
        p.options.trigger = Trigger::Blur60;
        assert_eq!(
            p.update(false, false, t + Duration::from_secs(59)),
            Transition::Stable
        );
        assert_eq!(
            p.update(false, false, t + Duration::from_secs(60)),
            Transition::Automatic
        );
        assert_eq!(p.mode, Profile::Afk);
        assert!(p.muted());
        assert_eq!(
            p.update(true, false, t + Duration::from_secs(62)),
            Transition::Automatic
        );
        assert_eq!(p.mode, Profile::Focus);
        p.manual(Profile::Pause);
        assert_eq!(p.update(true, false, t), Transition::Stable);
        assert!(p.muted());
        p.manual(Profile::Afk);
        p.options.mute = false;
        assert_eq!(p.update(true, false, t), Transition::Stable);
        assert!(!p.muted());
        p.options.trigger = Trigger::Minimize;
        p.manual(Profile::Focus);
        assert_eq!(p.update(false, true, t), Transition::Automatic);
        assert_eq!(p.update(false, false, t), Transition::Automatic);
        assert!(!p.needs_clock());
    }
}
