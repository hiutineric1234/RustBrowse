//! Legacy or bridged Windows IMEs can keep the entire draft outside Rich Edit.
use super::{ImeText, CANDIDATES, MAX};
use windows::Win32::{Foundation::HWND, UI::Input::Ime::*};
const LIST_LIMIT: usize = 64 * 1024;

struct Context(HWND, HIMC);
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            let _ = ImmReleaseContext(self.0, self.1);
        }
    }
}

fn string(context: HIMC, kind: IME_COMPOSITION_STRING) -> Option<String> {
    let bytes = unsafe { ImmGetCompositionStringW(context, kind, None, 0) };
    if bytes <= 0 || bytes % 2 != 0 || bytes as usize > MAX * 2 {
        return None;
    }
    let mut data = vec![0u16; bytes as usize / 2];
    let actual = unsafe {
        ImmGetCompositionStringW(context, kind, Some(data.as_mut_ptr().cast()), bytes as u32)
    };
    if actual != bytes {
        return None;
    }
    String::from_utf16(&data).ok()
}

pub(super) fn read(hwnd: HWND, ime: &mut ImeText) {
    let raw = unsafe { ImmGetContext(hwnd) };
    if raw.0.is_null() {
        return;
    }
    let context = Context(hwnd, raw);
    ime.composition = string(context.1, GCS_COMPSTR).unwrap_or_default();
    ime.reading = string(context.1, GCS_COMPREADSTR).unwrap_or_default();
    let bytes = unsafe { ImmGetCandidateListW(raw, 0, None, 0) } as usize;
    if !(std::mem::size_of::<CANDIDATELIST>()..=LIST_LIMIT).contains(&bytes) {
        return;
    }
    // The header contains DWORDs, so keep the buffer suitably aligned.
    let mut words = vec![0u32; bytes.div_ceil(4)];
    let actual =
        unsafe { ImmGetCandidateListW(raw, 0, Some(words.as_mut_ptr().cast()), bytes as u32) }
            as usize;
    if actual == 0 || actual > bytes {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), actual) };
    candidates(data, ime);
}

// Offset table and UTF-16 strings are both variable-length. Validate every
// offset against the actual buffer and never walk an unterminated string.
fn candidates(data: &[u8], ime: &mut ImeText) {
    let word = |i: usize| {
        data.get(i * 4..i * 4 + 4)
            .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
    };
    let (Some(size), Some(count), Some(selected), Some(start), Some(page)) =
        (word(0), word(2), word(3), word(4), word(5))
    else {
        return;
    };
    if size > data.len()
        || size > LIST_LIMIT
        || count == 0
        || count > size.saturating_sub(24) / 4
        || start >= count
    {
        return;
    }
    let end = if page == 0 {
        count
    } else {
        start.saturating_add(page).min(count)
    };
    for i in std::iter::once(selected).chain((start..end).take(CANDIDATES)) {
        if i < start || i >= end {
            continue;
        }
        let Some(pos) = word(6 + i) else { continue };
        if pos < 24 + 4 * count || pos >= size || pos % 2 != 0 {
            continue;
        }
        let mut utf16 = Vec::new();
        for pair in data[pos..size].as_chunks::<2>().0.iter().take(MAX + 1) {
            let unit = u16::from_le_bytes(*pair);
            if unit == 0 {
                if let Ok(s) = String::from_utf16(&utf16) {
                    ime.candidate(s)
                }
                break;
            }
            utf16.push(unit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_complete_in_bounds_visible_candidates_in_selection_order() {
        let mut buf = Vec::new();
        for value in [48u32, 1, 3, 2, 1, 2, 36, 40, 44] {
            buf.extend(value.to_le_bytes())
        }
        for unit in "一\0港\0香\0".encode_utf16() {
            buf.extend(unit.to_le_bytes())
        }
        let mut ime = ImeText::default();
        candidates(&buf, &mut ime);
        assert_eq!(ime.candidates, ["香", "港"]);
        for n in 0..buf.len() {
            let mut empty = ImeText::default();
            candidates(&buf[..n], &mut empty);
            assert!(empty.candidates.is_empty());
        }
        buf[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
        buf[46] = 1;
        let mut empty = ImeText::default();
        candidates(&buf, &mut empty);
        assert!(empty.candidates.is_empty());
    }
}
