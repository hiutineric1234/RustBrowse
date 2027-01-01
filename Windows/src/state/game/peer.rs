//! Play protocol and validation of the other Sable process. Keep signal numbers
//! stable and reject unknown messages before dispatch.
use windows::{
    core::PWSTR,
    Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*},
};

pub const MESSAGE: u32 = WM_APP + 76;
pub const USAGE_REPORT: u32 = WM_APP + 78;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Signal {
    Ready,
    Failed,
    Attach,
    Attached,
    Detach,
    Detached,
    Closed,
    Focused,
    Background,
    Hidden,
    Refused,
    Standalone,
    ReloadOptions,
    Usage,
    ConfirmClose,
    NextPane,
    PreviousPane,
}
impl Signal {
    pub fn from_word(value: usize) -> Option<Self> {
        use Signal::*;
        [
            Ready,
            Failed,
            Attach,
            Attached,
            Detach,
            Detached,
            Closed,
            Focused,
            Background,
            Hidden,
            Refused,
            Standalone,
            ReloadOptions,
            Usage,
            ConfirmClose,
            NextPane,
            PreviousPane,
        ]
        .get(value)
        .copied()
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Peer {
    pub hwnd: HWND,
    pub pid: u32,
}
impl Peer {
    pub(super) fn check(window: HWND, game: bool, test: bool) -> Option<Self> {
        if window.is_invalid() {
            return None;
        }
        unsafe {
            let class = match (test, game) {
                (false, false) => "SableCanvas.Window",
                (false, true) => "SableCanvas.Play",
                (true, false) => "Sable.Probe",
                (true, true) => "Sable.ProbePlay",
            };
            let mut name = [0u16; 64];
            let n = GetClassNameW(window, &mut name);
            if n <= 0 || String::from_utf16_lossy(&name[..n as usize]) != class {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&mut pid));
            if pid == std::process::id() || pid == 0 {
                return None;
            }
            // A different executable cannot become the game or browser host by
            // choosing the same window class or sending a launch flag.
            fn image(handle: HANDLE) -> Option<Vec<u16>> {
                let mut path = vec![0u16; 32768];
                let mut n = path.len() as u32;
                unsafe {
                    QueryFullProcessImageNameW(
                        handle,
                        PROCESS_NAME_WIN32,
                        PWSTR(path.as_mut_ptr()),
                        &mut n,
                    )
                    .ok()?;
                }
                path.truncate(n as usize);
                Some(path)
            }
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let other = image(handle);
            let _ = CloseHandle(handle);
            if other? != image(GetCurrentProcess())? {
                return None;
            }
            Some(Self { hwnd: window, pid })
        }
    }
    pub fn alive(self) -> bool {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(self.hwnd, Some(&mut pid));
        }
        pid == self.pid
    }
    pub(in crate::state) fn send(self, from: HWND, signal: Signal) -> bool {
        self.alive()
            && unsafe {
                PostMessageW(
                    Some(self.hwnd),
                    MESSAGE,
                    WPARAM(signal as usize),
                    LPARAM(from.0 as isize),
                )
                .is_ok()
            }
    }
    pub(super) fn focus(self) {
        if !self.alive() {
            return;
        }
        unsafe {
            if IsIconic(self.hwnd).as_bool() {
                let _ = ShowWindowAsync(self.hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_signals_preserve_existing_wire_values_and_reject_unknown_words() {
        use Signal::*;
        let known = [
            Ready,
            Failed,
            Attach,
            Attached,
            Detach,
            Detached,
            Closed,
            Focused,
            Background,
            Hidden,
            Refused,
            Standalone,
            ReloadOptions,
            Usage,
            ConfirmClose,
            NextPane,
            PreviousPane,
        ];
        for (value, signal) in known.into_iter().enumerate() {
            assert_eq!(signal as usize, value);
            assert_eq!(Signal::from_word(value), Some(signal));
        }
        assert_eq!(Signal::from_word(usize::MAX), None);
    }
}
