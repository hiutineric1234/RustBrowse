//! Single-line Unicode Rich Edit in plain-text mode. TSF owns the composition
//! range and the insertion point, including when punctuation commits a word.
pub(crate) mod preedit;
use crate::{appearance, model, paint};
use std::cell::{Cell, RefCell};
use windows::Win32::UI::{
    Controls::{RichEdit::*, EM_GETMODIFY, EM_GETSEL, EM_REPLACESEL, EM_SETMODIFY, EM_SETSEL},
    Shell::{DefSubclassProc, SetWindowSubclass},
};
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::*},
    },
};
#[derive(Clone, Copy)]
struct FieldColors {
    bg: u32,
    fg: u32,
    muted: u32,
}
#[derive(Default)]
struct Decoration {
    hint: &'static str,
    current: Option<FieldColors>,
    pending: Option<FieldColors>,
}
thread_local! {
    static COMPOSING:Cell<bool>=const{Cell::new(false)};
    static FIELDS:RefCell<std::collections::BTreeMap<isize,Decoration>>=const{RefCell::new(std::collections::BTreeMap::new())};
}
pub fn composing() -> bool {
    COMPOSING.with(Cell::get) || preedit::candidate_only()
}
// EN_ENDCOMPOSITION is also emitted for intermediate text updates.
pub unsafe fn rich_notify(lp: LPARAM) -> bool {
    let header = std::ptr::read_unaligned(lp.0 as *const windows::Win32::UI::Controls::NMHDR);
    if header.code == EN_STARTCOMPOSITION {
        start_preedit(header.hwndFrom);
        return true;
    }
    if header.code == EN_ENDCOMPOSITION {
        let event = std::ptr::read_unaligned(lp.0 as *const ENDCOMPOSITIONNOTIFY);
        let code = event.dwCode;
        if code.0 & ECN_ENDCOMPOSITION.0 != 0 {
            notification(EN_ENDCOMPOSITION);
            return true;
        }
        return code.0 & ECN_NEWTEXT.0 != 0;
    }
    false
}
pub fn start_preedit(hwnd: HWND) {
    notification(EN_STARTCOMPOSITION);
    preedit::begin(hwnd);
}
pub fn notification(code: u32) {
    match code {
        EN_STARTCOMPOSITION => COMPOSING.with(|c| c.set(true)),
        EN_ENDCOMPOSITION => {
            COMPOSING.with(|c| c.set(false));
            preedit::clear();
        }
        _ => {}
    }
}
/// Read committed text when dispatching the submit command. The keyboard
/// path also leaves Return with the IME while it still owns a composition.
pub fn submitted_text(hwnd: HWND) -> Option<String> {
    if composing() {
        return None;
    }
    Some(unsafe { current_text(hwnd) })
}
unsafe fn current_text(hwnd: HWND) -> String {
    let size = (GetWindowTextLengthW(hwnd).max(0) as usize).min(model::MAX_ADDRESS);
    let mut buffer = vec![0u16; size + 1];
    let n = GetWindowTextW(hwnd, &mut buffer) as usize;
    String::from_utf16_lossy(&buffer[..n])
}
pub fn modified(hwnd: HWND) -> bool {
    composing() || unsafe { SendMessageW(hwnd, EM_GETMODIFY, None, None).0 != 0 }
}
// Complete a visible address without navigating, destroying the undo stack,
// overwriting a selection, or moving text that belongs to a composition.
pub fn append_completion(hwnd: HWND, prefix: &str, suffix: &str) -> bool {
    if prefix.is_empty()
        || suffix.is_empty()
        || prefix.len() + suffix.len() > model::MAX_ADDRESS
        || submitted_text(hwnd).as_deref() != Some(prefix)
    {
        return false;
    }
    unsafe {
        let (mut start, mut end) = (0u32, 0u32);
        SendMessageW(
            hwnd,
            EM_GETSEL,
            Some(WPARAM((&mut start as *mut _) as usize)),
            Some(LPARAM((&mut end as *mut _) as isize)),
        );
        if start != end
            || end as usize != prefix.encode_utf16().count()
            || GetFocus() != hwnd
            || composing()
        {
            return false;
        }
        let tail = HSTRING::from(suffix);
        SendMessageW(
            hwnd,
            EM_REPLACESEL,
            Some(WPARAM(1)),
            Some(LPARAM(tail.as_ptr() as isize)),
        );
        true
    }
}
pub fn select_all(hwnd: HWND) {
    if !composing() {
        unsafe {
            SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }
}
pub fn set(hwnd: HWND, text: &str, hint: &'static str) {
    if composing() && unsafe { GetFocus() } == hwnd {
        return;
    }
    FIELDS.with_borrow_mut(|fields| fields.entry(hwnd.0 as isize).or_default().hint = hint);
    unsafe {
        if text != current_text(hwnd) {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(text));
        }
        SendMessageW(hwnd, EM_SETMODIFY, Some(WPARAM(0)), None);
    }
}
pub fn install(hwnd: HWND, short_field: bool) -> Result<(), String> {
    unsafe {
        if SendMessageW(
            hwnd,
            EM_SETTEXTMODE,
            Some(WPARAM(TM_PLAINTEXT.0 as usize)),
            None,
        )
        .0 != 0
        {
            return Err("Could not start the plain-text address field.".into());
        }
        SendMessageW(
            hwnd,
            EM_EXLIMITTEXT,
            None,
            // The auxiliary field only accepts group/space names and tab queries.
            Some(LPARAM(if short_field {
                512
            } else {
                model::MAX_ADDRESS as isize
            })),
        );
        SendMessageW(hwnd, EM_AUTOURLDETECT, None, None);
        let flags = SES_USECTF | SES_EXTENDBACKCOLOR | SES_NOEALINEHEIGHTADJUST;
        SendMessageW(
            hwnd,
            EM_SETEDITSTYLE,
            Some(WPARAM(flags as usize)),
            Some(LPARAM(flags as isize)),
        );
        // Let the user's keyboard choice stand when the caret moves.
        let language = SendMessageW(hwnd, EM_GETLANGOPTIONS, None, None).0 as u32;
        let options = (language | IMF_AUTOFONT) & !IMF_AUTOKEYBOARD;
        SendMessageW(
            hwnd,
            EM_SETLANGOPTIONS,
            None,
            Some(LPARAM(options as isize)),
        );
        let mut mask = SendMessageW(hwnd, EM_GETEVENTMASK, None, None).0 as u32 | ENM_CHANGE;
        if !short_field {
            mask |= ENM_UPDATE;
        }
        SendMessageW(
            hwnd,
            EM_SETEVENTMASK,
            None,
            Some(LPARAM(
                (mask | ENM_STARTCOMPOSITION | ENM_ENDCOMPOSITION) as isize,
            )),
        );
        // Let a direct-English TIP leave Tab and suggestions to this field.
        // No process-name matching or change to other input methods.
        if !short_field {
            let _ = SetPropW(
                hwnd,
                windows::core::w!("CangjieFlow.HostCompletion.v1"),
                Some(HANDLE(1usize as _)),
            );
        }
        SetWindowSubclass(hwnd, Some(edit_proc), 1, 0)
            .ok()
            .map_err(|e| e.to_string())
    }
}
pub fn colors(hwnd: HWND, oled: bool, palette: appearance::Palette) {
    let next = FieldColors {
        bg: palette.field(oled),
        fg: palette.text_or(if oled { 0xeff6f4 } else { 0xf6f9f7 }),
        muted: palette.muted,
    };
    // Formatting a busy Rich Edit can commit a TSF range or reset edit history.
    // Keep only the latest palette for the next safe focus transition.
    let busy = unsafe { GetFocus() } == hwnd && (composing() || modified(hwnd));
    let deferred = FIELDS.with_borrow_mut(|fields| {
        let field = fields.entry(hwnd.0 as isize).or_default();
        field.pending = (busy && field.current.is_some()).then_some(next);
        field.pending.is_some()
    });
    if !deferred {
        apply_colors(hwnd, next);
    }
}
fn apply_colors(hwnd: HWND, colors: FieldColors) {
    FIELDS.with_borrow_mut(|fields| {
        fields.entry(hwnd.0 as isize).or_default().current = Some(colors)
    });
    let FieldColors { bg, fg, .. } = colors;
    unsafe {
        let modified = SendMessageW(hwnd, EM_GETMODIFY, None, None);
        SendMessageW(
            hwnd,
            EM_SETBKGNDCOLOR,
            None,
            Some(LPARAM(paint::color(bg).0 as isize)),
        );
        let format = CHARFORMATW {
            cbSize: std::mem::size_of::<CHARFORMATW>() as u32,
            dwMask: CFM_COLOR,
            crTextColor: paint::color(fg),
            ..Default::default()
        };
        for scope in [0, SCF_ALL] {
            SendMessageW(
                hwnd,
                EM_SETCHARFORMAT,
                Some(WPARAM(scope as usize)),
                Some(LPARAM(&format as *const _ as isize)),
            );
        }
        SendMessageW(hwnd, EM_SETMODIFY, Some(WPARAM(modified.0 as usize)), None);
    }
}
unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_IME_STARTCOMPOSITION => start_preedit(hwnd),
        WM_IME_ENDCOMPOSITION | WM_KILLFOCUS => notification(EN_ENDCOMPOSITION),
        WM_NCDESTROY => {
            let _ = RemovePropW(hwnd, windows::core::w!("CangjieFlow.HostCompletion.v1"));
            FIELDS.with_borrow_mut(|fields| fields.remove(&(hwnd.0 as isize)));
        }
        _ => {}
    }
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if msg == WM_IME_NOTIFY && GetDlgCtrlID(hwnd) == 301 {
        use windows::Win32::UI::Input::Ime::{
            IMN_CHANGECANDIDATE, IMN_CLOSECANDIDATE, IMN_OPENCANDIDATE,
        };
        if matches!(
            wp.0 as u32,
            IMN_CHANGECANDIDATE | IMN_OPENCANDIDATE | IMN_CLOSECANDIDATE
        ) {
            if let Ok(parent) = GetParent(hwnd) {
                crate::runtime::post(
                    parent,
                    crate::Event::Address(crate::state::suggest::Change::Candidates),
                );
            }
        }
    }
    let changed = matches!(
        msg,
        WM_IME_STARTCOMPOSITION | WM_IME_ENDCOMPOSITION | WM_IME_COMPOSITION
    ) || composing() && matches!(msg, WM_IME_NOTIFY | WM_KEYUP);
    if (changed || msg == WM_LBUTTONUP) && GetDlgCtrlID(hwnd) == 301 {
        if let Ok(parent) = GetParent(hwnd) {
            use crate::state::suggest::Change;
            let change = if msg == WM_LBUTTONUP {
                Change::Open
            } else if msg == WM_IME_COMPOSITION && !composing() {
                Change::Candidates
            } else {
                Change::Composition
            };
            crate::runtime::post(parent, crate::Event::Address(change));
        }
    }
    if msg == WM_KILLFOCUS {
        let deferred =
            FIELDS.with_borrow_mut(|fields| fields.get_mut(&(hwnd.0 as isize))?.pending.take());
        if let Some(colors) = deferred {
            apply_colors(hwnd, colors);
        }
    }
    if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS | WM_IME_STARTCOMPOSITION) {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
    // A cue is a decoration when idle. Never put it under a TSF preedit overlay.
    if msg == WM_PAINT && !composing() && GetFocus() != hwnd && GetWindowTextLengthW(hwnd) == 0 {
        let (hint, ink) = FIELDS.with_borrow(|fields| {
            fields
                .get(&(hwnd.0 as isize))
                .map(|f| (f.hint, f.current.map_or(0xb5c7ce, |c| c.muted)))
                .unwrap_or(("", 0xb5c7ce))
        });
        let mut hint: Vec<u16> = hint.encode_utf16().collect();
        let dc = GetDC(Some(hwnd));
        let font = SendMessageW(hwnd, WM_GETFONT, None, None);
        let old = SelectObject(dc, HGDIOBJ(font.0 as _));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, paint::color(ink));
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        DrawTextW(
            dc,
            &mut hint,
            &mut rect,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
        ReleaseDC(Some(hwnd), dc);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_update_does_not_end_preedit_but_combined_commit_does() {
        notification(EN_STARTCOMPOSITION);
        let mut event = ENDCOMPOSITIONNOTIFY::default();
        event.nmhdr.code = EN_ENDCOMPOSITION;
        event.dwCode = ECN_NEWTEXT;
        unsafe {
            rich_notify(LPARAM(&event as *const _ as isize));
        }
        assert!(composing());
        event.dwCode = ENDCOMPOSITIONNOTIFY_CODE(ECN_NEWTEXT.0 | ECN_ENDCOMPOSITION.0);
        unsafe {
            rich_notify(LPARAM(&event as *const _ as isize));
        }
        assert!(!composing());
    }
}
