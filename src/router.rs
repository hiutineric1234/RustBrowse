//! Engine choice happens at the start of a navigation. A live page is never
//! swapped out in response to memory pressure. Only explicit per-host rules
//! can send an Auto navigation to the experimental renderer.
use crate::model::{host, Engine, Mode, Prefs};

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

pub fn decide(p: &Prefs, mode: Mode, site: &str, servo_failed: bool) -> Decision {
    match mode {
        Mode::Chromium => return chromium("Chromium is on for every page."),
        Mode::Lite => return servo("Chromium is off for every page."),
        Mode::Auto => {}
    }
    match p.rules.get(site) {
        Some(Engine::Chromium) => chromium("Using your Chromium choice for this site."),
        Some(Engine::Servo) if servo_failed => {
            chromium("Servo failed on this site. Using Chromium until you retry or restart.")
        }
        Some(Engine::Servo) => servo("You selected Servo for this site."),
        None if p.prefer_chromium.contains(site) => {
            chromium("You switched back from Servo on this site.")
        }
        None if p.has_extensions => chromium("Keeping your enabled extensions available."),
        None => chromium("Chromium is the default for website compatibility."),
    }
}

impl Prefs {
    pub fn prefer_after_switch(&mut self, url: &str) {
        let site = host(url);
        if site.is_empty() {
            return;
        }
        if self.rules.get(&site) == Some(&Engine::Servo) {
            self.rules.remove(&site);
        }
        self.prefer_chromium.insert(site);
    }
    pub fn set_rule(&mut self, site: &str, target: Option<Engine>) {
        if site.is_empty() {
            return;
        }
        if let Some(engine) = target {
            self.rules.insert(site.to_owned(), engine);
        } else {
            self.rules.remove(site);
        }
        self.prefer_chromium.remove(site);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn auto(p: &Prefs, url: &str, failed: bool) -> Engine {
        decide(p, Mode::Auto, &host(url), failed).engine
    }
    #[test]
    fn auto_never_guesses_compatibility_from_host_path_or_free_ram() {
        let urls = [
            "https://en.wikipedia.org/wiki/Science",
            "https://doc.rust-lang.org/book/ch01.html",
            "https://app.example/game",
            "https://shop.example/login?state=abc",
            "http://localhost:5050/",
            "https://新網站.example/影片",
        ];
        let mut prefs = Prefs::default();
        for installed in [false, true] {
            prefs.has_extensions = installed;
            for url in urls {
                assert_eq!(auto(&prefs, url, false), Engine::Chromium);
            }
        }
    }
    #[test]
    fn auto_respects_exact_host_choice_and_recovers_from_servo_startup_failure() {
        let url = "https://docs.example/one";
        let site = host(url);
        let mut p = Prefs::default();
        p.set_rule(&site, Some(Engine::Servo));
        assert_eq!(auto(&p, "https://docs.example/two", false), Engine::Servo);
        assert_eq!(
            auto(&p, "https://auth.docs.example/", false),
            Engine::Chromium
        );
        assert_eq!(
            auto(&p, "https://docs.example.test/", false),
            Engine::Chromium
        );
        assert_eq!(auto(&p, url, true), Engine::Chromium);
        assert_eq!(
            decide(&p, Mode::Chromium, &site, false).engine,
            Engine::Chromium
        );
        assert_eq!(decide(&p, Mode::Lite, &site, true).engine, Engine::Servo);
        assert_eq!(p.rules.get(&site), Some(&Engine::Servo));
        p.prefer_after_switch(url);
        assert_eq!(auto(&p, url, false), Engine::Chromium);
        assert!(p.prefer_chromium.contains(&site));
        p.set_rule(&site, None);
        assert!(!p.prefer_chromium.contains(&site));
        assert_eq!(auto(&p, url, false), Engine::Chromium);
    }
    #[test]
    fn existing_profiles_keep_rules_without_duplicating_imported_history() {
        let prefs: Prefs = serde_json::from_str(
            r#"{"imported_sites":["old.example"],"rules":{"chosen.example":"Servo"}}"#,
        )
        .unwrap();
        assert_eq!(
            auto(&prefs, "https://old.example/a", false),
            Engine::Chromium
        );
        assert_eq!(
            auto(&prefs, "https://chosen.example/", false),
            Engine::Servo
        );
        assert!(!serde_json::to_string(&prefs)
            .unwrap()
            .contains("old.example"));
    }
}
