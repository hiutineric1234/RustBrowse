//! Single-line Unicode Rich Edit in plain-text mode. TSF owns the composition
//! range and the insertion point, including when punctuation commits a word.
use super::*;
use windows::Win32::UI::{
    Controls::{RichEdit::*, EM_GETMODIFY, EM_SETMODIFY, EM_SETSEL},
    Shell::{DefSubclassProc, SetWindowSubclass},
};
thread_local! {
    static COMPOSING:Cell<bool>=const{Cell::new(false)};
    static HINTS:RefCell<std::collections::BTreeMap<isize,&'static str>>=const{RefCell::new(std::collections::BTreeMap::new())};
}
pub fn composing() -> bool {
    COMPOSING.with(Cell::get)
}
// EN_ENDCOMPOSITION is also emitted for intermediate text updates.
pub unsafe fn rich_notify(lp: LPARAM) {
    let header = std::ptr::read_unaligned(lp.0 as *const windows::Win32::UI::Controls::NMHDR);
    if header.code == EN_STARTCOMPOSITION {
        notification(EN_STARTCOMPOSITION);
    }
    if header.code == EN_ENDCOMPOSITION {
        let event = std::ptr::read_unaligned(lp.0 as *const ENDCOMPOSITIONNOTIFY);
        let code = event.dwCode;
        if code.0 & ECN_ENDCOMPOSITION.0 != 0 {
            notification(EN_ENDCOMPOSITION);
        }
    }
}
pub fn notification(code: u32) {
    match code {
        EN_STARTCOMPOSITION => COMPOSING.with(|c| c.set(true)),
        EN_ENDCOMPOSITION => COMPOSING.with(|c| c.set(false)),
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
    HINTS.with(|s| s.borrow_mut().insert(hwnd.0 as isize, hint));
    unsafe {
        if text != current_text(hwnd) {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(text));
        }
        SendMessageW(hwnd, EM_SETMODIFY, Some(WPARAM(0)), None);
    }
}
pub fn install(hwnd: HWND, changes: bool) -> Result<(), String> {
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
            Some(LPARAM(if changes {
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
        let mut mask = SendMessageW(hwnd, EM_GETEVENTMASK, None, None).0 as u32;
        if changes {
            mask |= ENM_CHANGE;
        }
        SendMessageW(
            hwnd,
            EM_SETEVENTMASK,
            None,
            Some(LPARAM(
                (mask | ENM_STARTCOMPOSITION | ENM_ENDCOMPOSITION) as isize,
            )),
        );
        SetWindowSubclass(hwnd, Some(edit_proc), 1, 0)
            .ok()
            .map_err(|e| e.to_string())
    }
}
pub fn colors(hwnd: HWND, oled: bool) {
    let (bg, fg) = if oled {
        (ui::FIELD, 0xeff6f4)
    } else {
        (ui::FIELD_LIGHT, 0xf6f9f7)
    };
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
        WM_IME_STARTCOMPOSITION => notification(EN_STARTCOMPOSITION),
        WM_IME_ENDCOMPOSITION | WM_KILLFOCUS => notification(EN_ENDCOMPOSITION),
        WM_NCDESTROY => {
            HINTS.with(|s| s.borrow_mut().remove(&(hwnd.0 as isize)));
        }
        _ => {}
    }
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS | WM_IME_STARTCOMPOSITION) {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
    // A cue is a decoration when idle. Never put it under a TSF preedit overlay.
    if msg == WM_PAINT && !composing() && GetFocus() != hwnd && GetWindowTextLengthW(hwnd) == 0 {
        let mut hint: Vec<u16> = HINTS
            .with(|s| s.borrow().get(&(hwnd.0 as isize)).copied().unwrap_or(""))
            .encode_utf16()
            .collect();
        let dc = GetDC(Some(hwnd));
        let font = SendMessageW(hwnd, WM_GETFONT, None, None);
        let old = SelectObject(dc, HGDIOBJ(font.0 as _));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, paint::color(0xb5c7ce));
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
