//! Read-only preview of the focused address field. No result here may be
//! submitted, added to history, copied to another control or sent to a site.
use super::*;
use windows::Win32::UI::Controls::EM_GETSEL;
mod imm;
#[cfg(test)]
mod tests;
mod tsf;
#[cfg(debug_assertions)]
pub(crate) use tsf::thread_manager;
pub(crate) use tsf::Watch;

const MAX: usize = 1024;
const CANDIDATES: usize = 3;

#[derive(Default, PartialEq, Eq)]
pub(crate) struct Query {
    pub text: String,
    pub alternatives: Vec<String>,
    pub composing: bool,
    pub has_candidates: bool,
}
impl Query {
    pub fn committed(text: String) -> Self {
        Self {
            text,
            ..Default::default()
        }
    }
    fn push(&mut self, value: String) {
        if value.trim().is_empty() || value.len() > MAX || value.chars().any(model::display_control)
        {
            return;
        }
        if self.text.is_empty() {
            self.text = value;
        } else if self.text != value && !self.alternatives.contains(&value) {
            self.alternatives.push(value);
        }
    }
}

#[derive(Default)]
struct ImeText {
    composition: String,
    reading: String,
    candidates: Vec<String>,
}
impl ImeText {
    fn empty(&self) -> bool {
        self.composition.is_empty() && self.reading.is_empty() && self.candidates.is_empty()
    }
    fn candidate(&mut self, s: String) {
        if self.candidates.len() < CANDIDATES
            && !s.trim().is_empty()
            && s.len() <= MAX
            && !self.candidates.contains(&s)
            && !s.chars().any(model::display_control)
        {
            self.candidates.push(s);
        }
    }
}

#[derive(Default)]
struct Anchor {
    before: String,
    prefix: String,
    suffix: String,
}
impl Anchor {
    // Rich Edit selection offsets count UTF-16 code units, not bytes.
    fn at(text: &[u16], lo: usize, hi: usize) -> Option<Self> {
        if lo > hi || hi > text.len() || text.len() > MAX {
            return None;
        }
        Some(Self {
            before: String::from_utf16(text).ok()?,
            prefix: String::from_utf16(&text[..lo]).ok()?,
            suffix: String::from_utf16(&text[hi..]).ok()?,
        })
    }
    fn query(&self, visible: &str, ime: ImeText) -> Query {
        let mut result = Query {
            composing: true,
            has_candidates: !ime.candidates.is_empty(),
            ..Default::default()
        };
        let middle = visible
            .strip_prefix(&self.prefix)
            .and_then(|value| value.strip_suffix(&self.suffix));
        // Inline TSF editors already expose the new spelling. Floating IMEs
        // often leave the full old URL selected or the field completely empty.
        let inline = visible != self.before && !visible.is_empty() && middle != Some("");
        if inline {
            result.push(visible.to_owned());
        }
        let mut prefix = self.prefix.as_str();
        if inline {
            if let Some(left) = visible.strip_suffix(&self.suffix) {
                // A partial commit can leave new text before the active syllable.
                if let Some(left) = [&ime.composition, &ime.reading]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .find_map(|s| left.strip_suffix(s.as_str()))
                    .filter(|s| s.starts_with(&self.prefix))
                {
                    prefix = left;
                }
            }
        }
        for term in [ime.composition, ime.reading]
            .into_iter()
            .chain(ime.candidates)
        {
            if !term.trim().is_empty() && !term.chars().any(model::display_control) {
                result.push(format!("{prefix}{term}{}", self.suffix));
            }
        }
        // No text/reading supplied yet. Keep the known prefix or recent
        // entries available instead of hiding the entire native menu.
        if result.text.is_empty() {
            result.push(format!("{}{}", self.prefix, self.suffix));
        }
        result
    }
}

thread_local! {
    static ANCHOR: RefCell<Option<(isize, Anchor)>> = const {RefCell::new(None)};
    static CANDIDATE_ONLY: Cell<bool> = const {Cell::new(false)};
}

fn field_text(hwnd: HWND) -> Option<Vec<u16>> {
    let mut text = vec![0u16; MAX + 2];
    let n = unsafe { GetWindowTextW(hwnd, &mut text) } as usize;
    if n > MAX {
        return None;
    }
    text.truncate(n);
    Some(text)
}

pub(super) fn begin(hwnd: HWND) {
    if unsafe { GetFocus() } != hwnd
        || hwnd.0.is_null()
        || !crate::runtime::try_with_app(|a| {
            a.edit == hwnd && a.panel == crate::Panel::Page && a.remember_addresses()
        })
        .unwrap_or(false)
    {
        return;
    }
    capture_anchor(hwnd);
}
fn capture_anchor(hwnd: HWND) {
    if ANCHOR.with_borrow(|saved| {
        saved
            .as_ref()
            .is_some_and(|(owner, _)| *owner == hwnd.0 as isize)
    }) {
        return;
    }
    let Some(text) = field_text(hwnd) else { return };
    let mut lo = 0u32;
    let mut hi = 0u32;
    unsafe {
        SendMessageW(
            hwnd,
            EM_GETSEL,
            Some(WPARAM(&mut lo as *mut u32 as usize)),
            Some(LPARAM(&mut hi as *mut u32 as isize)),
        );
    }
    if let Some(anchor) = Anchor::at(&text, lo as usize, hi as usize) {
        ANCHOR.with_borrow_mut(|saved| *saved = Some((hwnd.0 as isize, anchor)));
    }
}
pub(super) fn clear() {
    CANDIDATE_ONLY.with(|s| s.set(false));
    ANCHOR.with_borrow_mut(|saved| *saved = None);
}
pub(crate) fn candidate_only() -> bool {
    CANDIDATE_ONLY.with(Cell::get) && !COMPOSING.with(Cell::get)
}
fn sample(hwnd: HWND) -> ImeText {
    let mut ime = ImeText::default();
    imm::read(hwnd, &mut ime);
    tsf::read(hwnd, &mut ime);
    ime
}
// A service may show its own candidate/reading UI before it starts an
// inline composition. Require actual data associated with the focused editor.
pub(crate) fn candidates_changed(hwnd: HWND) -> bool {
    if unsafe { GetFocus() } != hwnd {
        return false;
    }
    if COMPOSING.with(Cell::get) {
        return true;
    }
    let ime = sample(hwnd);
    if unsafe { GetFocus() } != hwnd {
        return false;
    }
    let visible = !ime.empty();
    let previous = CANDIDATE_ONLY.with(|s| s.replace(visible));
    if visible && !previous {
        capture_anchor(hwnd)
    }
    if previous && !visible {
        clear()
    }
    previous || visible
}

pub(crate) fn read(hwnd: HWND) -> Option<Query> {
    if !composing() || unsafe { GetFocus() } != hwnd {
        return None;
    }
    let text = String::from_utf16(&field_text(hwnd)?).ok()?;
    let ime = sample(hwnd);
    // Providers can run nested message loops. Recheck ownership after COM.
    if !composing() || unsafe { GetFocus() } != hwnd {
        return None;
    }
    // A provider may disappear without the final EndUIElement callback.
    // Never leave Return and the navigation keys tied to a vanished list.
    if candidate_only() && ime.empty() {
        clear();
        return None;
    }
    Some(ANCHOR.with_borrow(|saved| {
        let fallback = Anchor::default();
        let anchor = saved
            .as_ref()
            .filter(|(owner, _)| *owner == hwnd.0 as isize)
            .map(|(_, value)| value)
            .unwrap_or(&fallback);
        anchor.query(&text, ime)
    }))
}
