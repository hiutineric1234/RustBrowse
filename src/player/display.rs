//! A request belongs to one visible game, not the whole browser or a
//! system power plan. Each successful acquisition is paired with a release.
use windows::{
    core::{Result, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            Power::{
                PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired,
                PowerRequestSystemRequired, PowerSetRequest,
            },
            SystemServices::POWER_REQUEST_CONTEXT_VERSION,
            Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0},
        },
    },
};

struct Request(HANDLE);
impl Request {
    fn acquire() -> Result<Self> {
        let mut reason: Vec<_> = "Sable Play is displaying a game in Focus mode.\0"
            .encode_utf16()
            .collect();
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: PWSTR(reason.as_mut_ptr()),
            },
        };
        unsafe {
            let handle = PowerCreateRequest(&context)?;
            if let Err(e) = PowerSetRequest(handle, PowerRequestSystemRequired) {
                let _ = CloseHandle(handle);
                return Err(e);
            }
            if let Err(e) = PowerSetRequest(handle, PowerRequestDisplayRequired) {
                let _ = PowerClearRequest(handle, PowerRequestSystemRequired);
                let _ = CloseHandle(handle);
                return Err(e);
            }
            Ok(Self(handle))
        }
    }
}
impl Drop for Request {
    fn drop(&mut self) {
        unsafe {
            let _ = PowerClearRequest(self.0, PowerRequestDisplayRequired);
            let _ = PowerClearRequest(self.0, PowerRequestSystemRequired);
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Default)]
pub struct Display {
    request: Option<Request>,
    failed: bool,
    sleeping: bool,
}
impl Display {
    pub fn suspend(&mut self, sleeping: bool) {
        // Manual sleep cancels OS requests. Wait for an interactive resume
        // instead of forcing the display on during background maintenance.
        self.sleeping = sleeping;
        self.request = None;
        self.failed = false;
    }
    pub fn update(&mut self, wanted: bool) -> Result<()> {
        if !wanted || self.sleeping {
            self.request = None;
            self.failed = false;
        } else if self.request.is_none() && !self.failed {
            match Request::acquire() {
                Ok(r) => self.request = Some(r),
                Err(e) => {
                    self.failed = true;
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    #[cfg(debug_assertions)]
    pub fn held(&self) -> bool {
        self.request.is_some()
    }
}
