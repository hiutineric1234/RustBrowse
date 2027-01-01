//! Map exact-host preferences to the inputs used by the pure engine selector.
//! Only deliberate changes here should affect a subsequent navigation.
use crate::model::{host, Engine, Prefs};
pub(crate) use sable_core::engine::Decision;
use sable_core::engine::SitePolicy;

impl Prefs {
    pub(crate) fn policy_for(&self, site: &str, servo_failed: bool) -> SitePolicy {
        SitePolicy {
            rule: self.rules.get(site).copied(),
            prefer_chromium: self.prefer_chromium.contains(site),
            has_extensions: self.has_extensions,
            servo_failed,
        }
    }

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
    use crate::model::Mode;
    fn auto(p: &Prefs, url: &str, failed: bool) -> Engine {
        p.policy_for(&host(url), failed).decide(Mode::Auto).engine
    }
    #[test]
    fn independent_tabs_override_same_site_without_leaking_a_failed_start() {
        let mut prefs = Prefs::default();
        let site = "media.example";
        prefs.set_rule(site, Some(Engine::Chromium));
        let engine = |choice, mode, failed| {
            prefs
                .policy_for(site, false)
                .for_tab(mode, choice, failed)
                .engine
        };
        for mode in [Mode::Auto, Mode::Chromium] {
            assert_eq!(engine(Some(Engine::Servo), mode, false), Engine::Servo);
            assert_eq!(engine(Some(Engine::Servo), mode, true), Engine::Chromium);
            assert_eq!(engine(None, mode, false), Engine::Chromium);
            assert_eq!(engine(Some(Engine::Servo), mode, false), Engine::Servo);
        }
        assert_eq!(
            engine(Some(Engine::Chromium), Mode::Lite, false),
            Engine::Servo
        );
        prefs.set_rule(site, Some(Engine::Servo));
        assert_eq!(
            prefs
                .policy_for(site, false)
                .for_tab(Mode::Auto, Some(Engine::Chromium), false)
                .engine,
            Engine::Chromium
        );
        assert_eq!(prefs.rules[site], Engine::Servo);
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
            p.policy_for(&site, false).decide(Mode::Chromium).engine,
            Engine::Chromium
        );
        assert_eq!(
            p.policy_for(&site, true).decide(Mode::Lite).engine,
            Engine::Servo
        );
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
