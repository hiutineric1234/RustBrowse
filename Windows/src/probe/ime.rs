//! Publish a temporary test candidate list to THIS debug process's TSF
//! document. No input profile, keyboard layout, keyboard driver or external
//! desktop is opened. The Rich Edit field deliberately remains empty.
#![allow(non_snake_case)]
use std::{cell::Cell, rc::Rc};
use windows::{
    core::{implement, Interface, Result, BOOL, BSTR, GUID},
    Win32::{
        Foundation::{E_INVALIDARG, HWND},
        UI::TextServices::*,
    },
};

#[implement(ITfCandidateListUIElement)]
struct LocalCandidates {
    doc: ITfDocumentMgr,
    phrase: Rc<Cell<&'static str>>,
    visible: Cell<bool>,
}
impl ITfUIElement_Impl for LocalCandidates_Impl {
    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("Sable temporary candidate list"))
    }
    fn GetGUID(&self) -> Result<GUID> {
        Ok(GUID::from_u128(0x6af113a0_8a14_4b86_92a6_7a32929f0051))
    }
    fn Show(&self, show: BOOL) -> Result<()> {
        self.visible.set(show.as_bool());
        Ok(())
    }
    fn IsShown(&self) -> Result<BOOL> {
        Ok(BOOL::from(self.visible.get()))
    }
}
impl ITfCandidateListUIElement_Impl for LocalCandidates_Impl {
    fn GetUpdatedFlags(&self) -> Result<u32> {
        Ok(TF_CLUIE_STRING | TF_CLUIE_COUNT)
    }
    fn GetDocumentMgr(&self) -> Result<ITfDocumentMgr> {
        Ok(self.doc.clone())
    }
    fn GetCount(&self) -> Result<u32> {
        Ok(1)
    }
    fn GetSelection(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetString(&self, n: u32) -> Result<BSTR> {
        if n == 0 {
            Ok(BSTR::from(self.phrase.get()))
        } else {
            Err(E_INVALIDARG.into())
        }
    }
    fn GetPageIndex(&self, indices: *mut u32, size: u32, pages: *mut u32) -> Result<()> {
        if pages.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            *pages = 1;
            if size > 0 && !indices.is_null() {
                *indices = 0
            }
        }
        Ok(())
    }
    fn SetPageIndex(&self, _: *const u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn GetCurrentPage(&self) -> Result<u32> {
        Ok(0)
    }
}

pub(super) struct Fixture {
    manager: ITfUIElementMgr,
    _element: ITfUIElement,
    id: u32,
    phrase: Rc<Cell<&'static str>>,
}
impl Fixture {
    pub(super) fn start(hwnd: HWND, word: &'static str) -> std::result::Result<Self, String> {
        let thread =
            crate::edit::preedit::thread_manager().ok_or("No TSF manager for test RichEdit")?;
        let doc = unsafe { thread.GetFocus() }.map_err(|e| format!("No TSF focus {e}"))?;
        let owner = unsafe {
            doc.GetTop()
                .and_then(|x| x.GetActiveView())
                .and_then(|x| x.GetWnd())
        }
        .map_err(|e| format!("No TSF owner {e}"))?;
        if hwnd != owner {
            return Err(format!("Unexpected TSF owner {owner:?}, expected {hwnd:?}"));
        }
        let manager = thread
            .cast::<ITfUIElementMgr>()
            .map_err(|e| e.to_string())?;
        let phrase = Rc::new(Cell::new(word));
        let candidates: ITfCandidateListUIElement = LocalCandidates {
            doc,
            phrase: phrase.clone(),
            visible: Cell::new(true),
        }
        .into();
        let element = candidates
            .cast::<ITfUIElement>()
            .map_err(|e| e.to_string())?;
        let mut show = BOOL::from(true);
        let mut id = 0;
        unsafe { manager.BeginUIElement(&element, &mut show, &mut id) }
            .map_err(|e| format!("BeginUIElement {e}"))?;
        if !show.as_bool() {
            unsafe {
                let _ = manager.EndUIElement(id);
            }
            return Err("Candidate UI was suppressed by the application".into());
        }
        Ok(Self {
            manager,
            _element: element,
            id,
            phrase,
        })
    }
    pub(super) fn update(&self, word: &'static str) {
        self.phrase.set(word);
        unsafe { self.manager.UpdateUIElement(self.id).unwrap() }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        unsafe {
            let _ = self.manager.EndUIElement(self.id);
        }
    }
}
