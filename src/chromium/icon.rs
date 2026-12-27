//! Snapshot the first usable browser-provided favicon of each navigation.
//! No separate site requests, disk cache, or animated favicon repaint loop.
use super::*;
use crate::paint::SiteIcon;
use std::{cell::Cell, rc::Rc};

#[derive(Default)]
pub(crate) struct IconSlot {
    pub image: Option<SiteIcon>,
    version: u64,
    busy: Rc<Cell<bool>>,
}
impl IconSlot {
    pub fn reset(&mut self) {
        self.image = None;
        self.version = self.version.wrapping_add(1);
        self.busy.set(false);
    }
    pub fn accept(&mut self, version: u64, image: Option<SiteIcon>) -> bool {
        if version != self.version {
            return false;
        }
        self.busy.set(image.is_some());
        self.image = image;
        self.image.is_some()
    }
}

impl Page {
    pub(crate) fn watch_icons(&self, hwnd: HWND, ticket: u64) {
        let Ok(core) = self.core.cast::<ICoreWebView2_15>() else {
            return;
        };
        let busy = self.icon.busy.clone();
        let callback = FaviconChangedEventHandler::create(Box::new(move |_, _| {
            if !busy.get() {
                post(hwnd, Event::IconChanged(ticket));
            }
            Ok(())
        }));
        unsafe {
            let _ = core.add_FaviconChanged(&callback, &mut 0);
        }
    }
    pub(crate) fn request_icon(&self, hwnd: HWND, ticket: u64) {
        if self.icon.busy.get() {
            return;
        }
        let Ok(core) = self.core.cast::<ICoreWebView2_15>() else {
            return;
        };
        let version = self.icon.version;
        unsafe {
            if !string(|p| core.FaviconUri(p)).is_ok_and(|url| !url.is_empty()) {
                return;
            }
            let handler = GetFaviconCompletedHandler::create(Box::new(move |status, stream| {
                let image = status.ok().and(stream).and_then(SiteIcon::from_stream);
                post(hwnd, Event::SiteIcon(ticket, version, image));
                Ok(())
            }));
            self.icon.busy.set(true);
            if core
                .GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &handler)
                .is_err()
            {
                self.icon.busy.set(false);
            }
        }
    }
}
