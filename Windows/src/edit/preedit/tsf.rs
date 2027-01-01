//! Read the existing thread's candidate and reading UI when a TSF text
//! service opts to publish it. Never create a manager or change any IME UI.
use super::{ImeText, CANDIDATES, MAX};
use windows::core::{implement, BOOL};
use windows::{
    core::{s, w, Interface, HRESULT},
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::TextServices::*,
    },
};

pub(crate) fn thread_manager() -> Option<ITfThreadMgr> {
    type GetManager = unsafe extern "system" fn(*mut *mut std::ffi::c_void) -> HRESULT;
    unsafe {
        // TF_GetThreadMgr has no import library. Only use MSCTF when already
        // loaded for this thread's editor. The returned interface is AddRef'd.
        let module = GetModuleHandleW(w!("msctf.dll")).ok()?;
        let address = GetProcAddress(module, s!("TF_GetThreadMgr"))?;
        let get: GetManager = std::mem::transmute(address);
        let mut raw = std::ptr::null_mut();
        if get(&mut raw).is_err() || raw.is_null() {
            return None;
        }
        Some(ITfThreadMgr::from_raw(raw))
    }
}

// UI-only IMEs can offer a candidate before Rich Edit sees any text or
// composition message. Observe the UI lifetime, keeping the system UI visible.
#[implement(ITfUIElementSink)]
struct UiNotice {
    owner: HWND,
    field: HWND,
}
impl UiNotice {
    fn notify(&self) {
        if unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() } == self.field {
            crate::runtime::post(
                self.owner,
                crate::Event::Address(crate::state::suggest::Change::Candidates),
            );
        }
    }
}
#[allow(non_snake_case)]
impl ITfUIElementSink_Impl for UiNotice_Impl {
    fn BeginUIElement(&self, _: u32, show: *mut BOOL) -> windows_core::Result<()> {
        if !show.is_null() {
            unsafe { *show = BOOL::from(true) }
        }
        self.notify();
        Ok(())
    }
    fn UpdateUIElement(&self, _: u32) -> windows_core::Result<()> {
        self.notify();
        Ok(())
    }
    fn EndUIElement(&self, _: u32) -> windows_core::Result<()> {
        self.notify();
        Ok(())
    }
}
pub(crate) struct Watch {
    source: ITfSource,
    cookie: u32,
}
impl Watch {
    pub(crate) fn attach(owner: HWND, field: HWND) -> Option<Self> {
        let manager = thread_manager()?.cast::<ITfUIElementMgr>().ok()?;
        let source = manager.cast::<ITfSource>().ok()?;
        let sink: ITfUIElementSink = UiNotice { owner, field }.into();
        let cookie = unsafe { source.AdviseSink(&ITfUIElementSink::IID, &sink) }.ok()?;
        Some(Self { source, cookie })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = self.source.UnadviseSink(self.cookie);
        }
    }
}

pub(super) fn read(hwnd: HWND, ime: &mut ImeText) {
    let _ = read_visible(hwnd, ime);
}
fn read_visible(hwnd: HWND, ime: &mut ImeText) -> Option<()> {
    let manager = thread_manager()?;
    unsafe {
        let doc = manager.GetFocus().ok()?;
        let active = doc.GetTop().ok()?;
        if active.GetActiveView().ok()?.GetWnd().ok()? != hwnd {
            return None;
        }
        let elements = manager
            .cast::<ITfUIElementMgr>()
            .ok()?
            .EnumUIElements()
            .ok()?;
        for _ in 0..8 {
            let mut next = [None];
            let mut n = 0;
            if elements.Next(&mut next, &mut n).is_err() || n != 1 {
                break;
            }
            let Some(ui) = next[0].take() else { break };
            if !ui.IsShown().is_ok_and(|s| s.as_bool()) {
                continue;
            }
            if let Ok(read) = ui.cast::<ITfReadingInformationUIElement>() {
                if ime.reading.is_empty() && read.GetContext().ok().as_ref() == Some(&active) {
                    if let Ok(value) = read.GetString() {
                        if value.len() <= MAX {
                            ime.reading = value.to_string()
                        }
                    }
                }
            }
            if let Ok(list) = ui.cast::<ITfCandidateListUIElement>() {
                if list.GetDocumentMgr().ok().as_ref() != Some(&doc) {
                    continue;
                }
                let count = list.GetCount().unwrap_or(0);
                let first = list.GetSelection().ok().filter(|n| *n < count).unwrap_or(0);
                for i in (first..count).take(CANDIDATES) {
                    if let Ok(s) = list.GetString(i) {
                        if s.len() <= MAX {
                            ime.candidate(s.to_string())
                        }
                    }
                }
            }
        }
    }
    Some(())
}
