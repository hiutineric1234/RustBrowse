//! User-initiated changes to bookmarks and shared tabs. A sync code is scoped to this window.
use super::*;

impl App {
    pub(super) fn add(&mut self, kind: &str) {
        if !web(&self.current().url) {
            self.notice("Open a web page first.");
            return;
        }
        let t = self.current();
        let result = {
            let mut lib = self.library.lock().unwrap();
            let remove =
                kind == "bookmark" && self.panel == Panel::Page && lib.data.contains(kind, &t.url);
            lib.update(kind, &t.url, &t.title, remove).map(|_| remove)
        };
        match result {
            Ok(true) => self.notice("Bookmark removed"),
            Ok(false) if kind == "tab" => {
                self.notice("Shared tab saved. Choose Sync to send to your phone.")
            }
            Ok(_) => self.notice("Bookmark saved"),
            Err(e) => self.notice(e),
        }
    }
    pub(super) fn start_pairing(&mut self) {
        self.pairing = None;
        self.pair_status = None;
        self.set_panel(Panel::Sync);
        match pair::local_ip().and_then(|ip| pair::Pair::open(self.library.clone(), ip, ip)) {
            Ok(p) => self.pairing = Some(p),
            Err(e) => self.pair_status = Some(e),
        }
    }
    pub(super) fn poll_pairing(&mut self, now: Instant) {
        if let Some(p) = &self.pairing {
            let done = p.done.try_recv();
            if done.is_ok() || now >= p.until {
                self.pair_status = Some(match done {
                    Ok(Ok(n)) => format!("Synced {n} links. This code has been retired."),
                    Ok(Err(msg)) => msg,
                    _ => "Code expired. Request a new code.".to_string(),
                });
                self.pairing = None;
            }
            self.refresh();
        }
    }
}
