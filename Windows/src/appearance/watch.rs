//! One outstanding directory read, no timer or dedicated thread. Only a
//! notification for the published name can trigger a file read. In particular,
//! do not open the old file while Windual is preparing its temporary sibling.
use super::PALETTE_NAME;
use std::{cell::UnsafeCell, ffi::c_void, path::Path};
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Threading::*, IO::*},
        UI::WindowsAndMessaging::{PostMessageW, WM_APP},
    },
};

pub(crate) const CHANGED: u32 = WM_APP + 79;

// The kernel needs DWORD alignment and stable writable storage from arm to
// completion. No Rust reference into this allocation is held during the read.
#[derive(Default)]
struct Pending {
    operation: OVERLAPPED,
    names: Names,
}
struct Names([u32; 1024]);
impl Default for Names {
    fn default() -> Self {
        Self([0; 1024])
    }
}

pub(super) struct Watch {
    directory: HANDLE,
    event: HANDLE,
    wait: PTP_WAIT,
    data: Box<UnsafeCell<Pending>>,
    armed: bool,
}

// No process state or kernel buffers are accessed from the pool thread.
unsafe extern "system" fn notify(
    _: PTP_CALLBACK_INSTANCE,
    owner: *mut c_void,
    _: PTP_WAIT,
    _: u32,
) {
    let _ = PostMessageW(Some(HWND(owner)), CHANGED, WPARAM(0), LPARAM(0));
}

impl Watch {
    pub fn start(owner: HWND, dir: &Path) -> Option<Self> {
        unsafe {
            let directory = CreateFileW(
                &HSTRING::from(dir.as_os_str()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
            .ok()?;
            let Ok(event) = CreateEventW(None, true, false, PCWSTR::null()) else {
                let _ = CloseHandle(directory);
                return None;
            };
            let Ok(wait) = CreateThreadpoolWait(Some(notify), Some(owner.0), None) else {
                let _ = CloseHandle(event);
                let _ = CloseHandle(directory);
                return None;
            };
            let mut watch = Self {
                directory,
                event,
                wait,
                data: Box::default(),
                armed: false,
            };
            watch.arm().ok()?;
            Some(watch)
        }
    }
    fn arm(&mut self) -> windows::core::Result<()> {
        unsafe {
            let data = self.data.get();
            ResetEvent(self.event)?;
            (*data).operation = OVERLAPPED {
                hEvent: self.event,
                ..Default::default()
            };
            ReadDirectoryChangesW(
                self.directory,
                (&raw mut (*data).names.0).cast(),
                size_of::<Names>() as u32,
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE,
                None,
                Some(&raw mut (*data).operation),
                None,
            )?;
            self.armed = true;
            SetThreadpoolWait(self.wait, Some(self.event), None);
            Ok(())
        }
    }

    pub fn changed(&mut self) -> Option<bool> {
        unsafe {
            if WaitForSingleObject(self.event, 0) != WAIT_OBJECT_0 {
                return Some(false);
            }
            let data = self.data.get();
            let mut size = 0;
            GetOverlappedResult(
                self.directory,
                &raw const (*data).operation,
                &mut size,
                false,
            )
            .ok()?;
            self.armed = false;
            let len = (size as usize).min(size_of::<Names>());
            let bytes = std::slice::from_raw_parts((&raw const (*data).names.0).cast(), len);
            let changed = published(bytes);
            self.arm().ok()?;
            Some(changed)
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            SetThreadpoolWait(self.wait, None, None);
            WaitForThreadpoolWaitCallbacks(self.wait, true);
            CloseThreadpoolWait(self.wait);
            if self.armed {
                let operation = &raw const (*self.data.get()).operation;
                let _ = CancelIoEx(self.directory, Some(operation));
                // Cancellation is asynchronous. Wait for completion before
                // releasing the OVERLAPPED and its output buffer.
                let _ = GetOverlappedResult(self.directory, operation, &mut 0, true);
            }
            let _ = CloseHandle(self.event);
            let _ = CloseHandle(self.directory);
        }
    }
}

// FILE_NOTIFY_INFORMATION records have a 12-byte prefix and a variable
// UTF-16 name. A zero-length (overflow) or incomplete batch needs a rescan.
fn published(mut bytes: &[u8]) -> bool {
    while bytes.len() >= 12 {
        let next = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if len > bytes.len() - 12 || !len.is_multiple_of(2) {
            return true;
        }
        let filename = &bytes[12..12 + len];
        if len == PALETTE_NAME.len() * 2
            && filename
                .as_chunks::<2>()
                .0
                .iter()
                .zip(PALETTE_NAME.bytes())
                .all(|(unit, c)| unit[1] == 0 && unit[0].eq_ignore_ascii_case(&c))
        {
            return true;
        }
        if next == 0 {
            return false;
        }
        if next < 12 + len || next > bytes.len() {
            return true;
        }
        bytes = &bytes[next..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(name: &str, last: bool) -> Vec<u8> {
        let mut data = vec![0; 12];
        for c in name.encode_utf16() {
            data.extend(c.to_le_bytes());
        }
        let len = data.len();
        data[8..12].copy_from_slice(&((len - 12) as u32).to_le_bytes());
        if !last {
            data[0..4].copy_from_slice(&(len as u32).to_le_bytes());
        }
        data
    }
    #[test]
    fn temporary_files_are_ignored_without_missing_the_final_rename() {
        let temp = "appearance-v1.json.3890.tmp";
        assert!(!published(&record(temp, true)));
        assert!(!published(
            &[record(temp, false), record("other.json", true)].concat()
        ));
        assert!(published(
            &[record(temp, false), record("Appearance-V1.JSON", true)].concat()
        ));
        assert!(published(&record(PALETTE_NAME, true)));
        assert!(published(&[]));
        assert!(published(&[255; 16]));
    }
}
