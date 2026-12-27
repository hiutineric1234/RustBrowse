//! Route before loading a new address. This never probes a URL or moves a live
//! document because available memory changed. The only automatic retry is a
//! Servo startup failure before its window is attached.
use crate::model::{host, Engine, Mode, Prefs};
use url::Url;

#[derive(Default, Clone, Copy)]
pub struct Context {
    pub chromium_running: bool,
    pub other_servo: bool,
    pub under_pressure: bool,
    pub servo_failed: bool,
    pub servo_seen: bool,
}
pub fn memory_pressure() -> bool {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        GlobalMemoryStatusEx(&mut mem).is_err()
            || mem.dwMemoryLoad >= 80
            || mem.ullAvailPhys < 1536 * 1024 * 1024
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

pub fn reading_host(h: &str) -> bool {
    h.ends_with(".wikipedia.org")
        || matches!(
            h,
            "developer.mozilla.org" | "doc.rust-lang.org" | "www.w3.org" | "servo.org"
        )
}
fn article(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else { return false };
    if u.scheme() != "https" || u.port().is_some() || u.query().is_some() || u.fragment().is_some()
    {
        return false;
    }
    let h = u.host_str().unwrap_or_default();
    let p = u.path();
    if !reading_host(h) || p.contains(':') || p.to_ascii_lowercase().contains("%3a") {
        return false;
    }
    if h.ends_with(".wikipedia.org") {
        let lang = h.strip_suffix(".wikipedia.org").unwrap_or_default();
        (2..=12).contains(&lang.len())
            && lang.bytes().all(|c| c.is_ascii_alphabetic() || c == b'-')
            && p.starts_with("/wiki/")
            && p.len() > 6
    } else {
        match h {
            "developer.mozilla.org" => p.split('/').nth(2) == Some("docs"),
            "doc.rust-lang.org" => p.starts_with("/book/") || p.starts_with("/reference/"),
            "www.w3.org" => p.starts_with("/TR/"),
            "servo.org" => p.starts_with("/blog/"),
            _ => false,
        }
    }
}
pub fn decide(p: &Prefs, mode: Mode, url: &str, c: Context) -> Decision {
    match mode {
        Mode::Chromium => return chromium("Chromium is on for every page."),
        Mode::Lite => return servo("Chromium is off for every page."),
        Mode::Auto => {}
    }
    let key = host(url);
    if let Some(engine) = p.rules.get(&key) {
        return Decision {
            engine: *engine,
            reason: "Using your choice for this site.",
        };
    }
    if p.prefer_chromium.contains(&key) {
        return chromium("You switched back from Servo on this site.");
    }
    if c.servo_failed {
        return chromium("Servo stopped on this site earlier in this session.");
    }
    if p.has_extensions {
        return chromium("Keeping your enabled extensions available.");
    }
    if !article(url) {
        return chromium("Compatibility first for apps, video and unrecognized pages.");
    }
    if p.imported_sites.contains(&key) && !c.servo_seen {
        return chromium("You previously browsed this site in Chromium.");
    }
    if c.chromium_running {
        return chromium("Reusing the running Chromium process group.");
    }
    if c.under_pressure {
        return chromium("Low free memory. Avoiding a separate Servo process.");
    }
    if c.other_servo {
        return chromium("Avoiding another independent Servo process.");
    }
    if c.servo_seen {
        return servo("Servo has already opened this reading site this session.");
    }
    servo("Public reading page. Chromium can stay off.")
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
        self.imported_sites.remove(site);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const DOC: &str = "https://en.wikipedia.org/wiki/Science";
    fn auto(p: &Prefs, url: &str, c: Context) -> Engine {
        decide(p, Mode::Auto, url, c).engine
    }
    #[test]
    fn conservative_automatic_selection() {
        let p = Prefs::default();
        assert_eq!(auto(&p, DOC, Context::default()), Engine::Servo);
        for u in [
            "https://example.com",
            "https://www.youtube.com/watch?v=123",
            "https://login.wikipedia.org/",
            "https://en.wikipedia.org/wiki/Special:UserLogin",
            "https://en.wikipedia.org/wiki/Special%3AUserLogin",
            "https://en.wikipedia.org/wiki/Science?edit=1",
            "https://fakewikipedia.org/wiki/Science",
            "http://en.wikipedia.org/wiki/Test",
        ] {
            assert_eq!(auto(&p, u, Context::default()), Engine::Chromium, "{u}");
        }
        for c in [
            Context {
                under_pressure: true,
                ..Context::default()
            },
            Context {
                other_servo: true,
                ..Context::default()
            },
            Context {
                servo_failed: true,
                ..Context::default()
            },
            Context {
                chromium_running: true,
                ..Context::default()
            },
        ] {
            assert_eq!(auto(&p, DOC, c), Engine::Chromium);
        }
    }
    #[test]
    fn manual_fallback_is_stronger_than_previous_success() {
        let mut p = Prefs::default();
        let site = host(DOC);
        let success = Context {
            servo_seen: true,
            ..Context::default()
        };
        p.imported_sites.insert(site.clone());
        assert_eq!(auto(&p, DOC, Context::default()), Engine::Chromium);
        assert_eq!(auto(&p, DOC, success), Engine::Servo);
        p.prefer_after_switch(DOC);
        let mut p: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(auto(&p, DOC, success), Engine::Chromium);
        assert_eq!(
            auto(&p, "https://zh.wikipedia.org/wiki/Test", success),
            Engine::Servo
        );
        assert_eq!(decide(&p, Mode::Lite, DOC, success).engine, Engine::Servo);
        p.set_rule(&site, Some(Engine::Servo));
        assert_eq!(auto(&p, DOC, success), Engine::Servo);
        assert_eq!(
            decide(&p, Mode::Chromium, DOC, success).engine,
            Engine::Chromium
        );
        p.set_rule(&site, None);
        assert!(!p.prefer_chromium.contains(&site));
        p.has_extensions = true;
        assert_eq!(auto(&p, DOC, success), Engine::Chromium);
    }
}
