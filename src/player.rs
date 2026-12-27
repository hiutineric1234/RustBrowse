//! Play can use the current tab or a separate WebView2 data directory via --play.
//! These controls only affect the game view.
mod budget;
use crate::model::{self, write_atomic};
pub use budget::{Budget, GameJob};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::UI::WindowsAndMessaging::*,
};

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
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub fullscreen_on_start: bool,
    pub mute: bool,
    pub trigger: Trigger,
    pub cpu: Budget,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            fullscreen_on_start: false,
            mute: true,
            trigger: Trigger::Manual,
            cpu: Budget::Auto,
        }
    }
}
pub struct Player {
    pub mode: Profile,
    pub options: Options,
    settings_readable: bool,
    pub automatic: bool,
    pub pending_full: bool,
    pub away: Option<Instant>,
}
impl Player {
    pub fn new(base: &Path) -> Self {
        let loaded = model::read_options::<Options>(&base.join("Play.json"));
        Self {
            mode: Profile::Focus,
            settings_readable: loaded.is_ok(),
            options: loaded.unwrap_or_default(),
            automatic: false,
            pending_full: false,
            away: None,
        }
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
    }
    pub fn update(&mut self, active: bool, minimized: bool, now: Instant) -> bool {
        if active && !minimized {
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
            return true;
        }
        if self.automatic && !auto {
            self.mode = Profile::Focus;
            self.automatic = false;
            return true;
        }
        false
    }
    pub fn needs_clock(&self) -> bool {
        self.mode == Profile::Focus && self.away.is_some() && self.options.trigger.delay().is_some()
    }
    pub fn muted(&self) -> bool {
        self.mode == Profile::Pause || self.mode == Profile::Afk && self.options.mute
    }
}
pub fn launch(url: &str) -> Result<bool, String> {
    unsafe {
        if let Ok(w) = FindWindowW(w!("Sable.Play"), PCWSTR::null()) {
            if IsIconic(w).as_bool() {
                let _ = ShowWindow(w, SW_RESTORE);
            }
            let _ = SetForegroundWindow(w);
            return Ok(false);
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&exe);
    cmd.arg("--play");
    if model::web(url) {
        cmd.arg(url);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(true)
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
    fn fullscreen_preference_is_opt_in_and_remembers_other_options() {
        let mut o: Options = serde_json::from_str(r#"{"mute":false,"trigger":"Blur300"}"#).unwrap();
        assert!(!o.fullscreen_on_start);
        assert_eq!(o.cpu, Budget::Auto);
        o.fullscreen_on_start = true;
        let o: Options = serde_json::from_slice(&serde_json::to_vec(&o).unwrap()).unwrap();
        assert!(o.fullscreen_on_start);
        assert_eq!(o.trigger, Trigger::Blur300);
        assert!(!o.mute);
    }
    #[test]
    fn auto_afk_only_resumes_an_automatic_transition() {
        let mut p = Player {
            mode: Profile::Focus,
            automatic: false,
            pending_full: false,
            away: None,
            options: Options::default(),
            settings_readable: true,
        };
        let t = Instant::now();
        assert!(!p.update(false, true, t));
        p.options.trigger = Trigger::Blur60;
        assert!(!p.update(false, false, t + Duration::from_secs(59)));
        assert!(p.update(false, false, t + Duration::from_secs(60)));
        assert_eq!(p.mode, Profile::Afk);
        assert!(p.muted());
        assert!(p.update(true, false, t + Duration::from_secs(62)));
        assert_eq!(p.mode, Profile::Focus);
        p.manual(Profile::Pause);
        assert!(!p.update(true, false, t));
        assert!(p.muted());
        p.manual(Profile::Afk);
        p.options.mute = false;
        assert!(!p.update(true, false, t));
        assert!(!p.muted());
        p.options.trigger = Trigger::Minimize;
        p.manual(Profile::Focus);
        assert!(p.update(false, true, t));
        assert!(p.update(false, false, t));
        assert!(!p.needs_clock());
    }
}
