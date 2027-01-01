//! Engine choice happens at the start of a navigation. A live page is never
//! swapped out in response to memory pressure. Auto honors explicit tab
//! choices first, then exact host rules, with Chromium as the default.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Lite,
    #[default]
    Auto,
    Chromium,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lite => "Servo",
            Self::Auto => "Auto",
            Self::Chromium => "Chromium",
        }
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Servo,
    Chromium,
}
impl Engine {
    pub fn label(self) -> &'static str {
        if self == Self::Servo {
            "Servo"
        } else {
            "Chromium"
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Decision {
    pub engine: Engine,
    pub reason: &'static str,
}
fn chromium(reason: &'static str) -> Decision {
    Decision {
        engine: Engine::Chromium,
        reason,
    }
}
fn servo(reason: &'static str) -> Decision {
    Decision {
        engine: Engine::Servo,
        reason,
    }
}

/// Inputs for one exact host. The default is a site with no saved rule or
/// failed Servo launch. No browser preferences are changed by a decision.
#[derive(Clone, Copy, Debug, Default)]
pub struct SitePolicy {
    pub rule: Option<Engine>,
    pub prefer_chromium: bool,
    pub has_extensions: bool,
    pub servo_failed: bool,
}

impl SitePolicy {
    pub fn decide(self, mode: Mode) -> Decision {
        match mode {
            Mode::Chromium => return chromium("Chromium is the browser default."),
            Mode::Lite => return servo("Chromium is off for every page."),
            Mode::Auto => {}
        }
        match self.rule {
            Some(Engine::Chromium) => chromium("Using your Chromium choice for this site."),
            Some(Engine::Servo) if self.servo_failed => {
                chromium("Servo failed on this site. Using Chromium until you retry or restart.")
            }
            Some(Engine::Servo) => servo("You selected Servo for this site."),
            None if self.prefer_chromium => chromium("You switched back from Servo on this site."),
            None if self.has_extensions => chromium("Keeping your enabled extensions available."),
            None => chromium("Chromium is the default for website compatibility."),
        }
    }

    /// A per-tab choice never edits site rules. Chromium Off remains a hard
    /// switch, even when reopening saved tabs with a Chromium preference.
    pub fn for_tab(self, mode: Mode, choice: Option<Engine>, tab_failed: bool) -> Decision {
        match (mode, choice) {
            (Mode::Lite, _) | (_, None) => self.decide(mode),
            (_, Some(Engine::Chromium)) => chromium("Chromium is selected just for this tab."),
            (_, Some(Engine::Servo)) if tab_failed => {
                chromium("Servo could not start. Select Servo to retry in this tab.")
            }
            (_, Some(Engine::Servo)) => servo("Servo is selected just for this tab."),
        }
    }
}
