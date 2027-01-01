//! Window decoration and Windows accessibility preferences.
use super::Palette;
use crate::paint;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            WindowsAndMessaging::*,
        },
    },
    UI::ViewManagement::UISettings,
};

pub(crate) const RETRY_TIMER: usize = 2;

// A rename notification can arrive while ReplaceFileW still denies readers.
// Yield to Windows instead of blocking the UI or polling a file at idle.
pub(super) fn retry_locked(owner: HWND, error: &std::io::Error, attempt: u32) -> bool {
    let Some(code) = error.raw_os_error() else {
        return false;
    };
    if attempt >= 6
        || !matches!(
            WIN32_ERROR(code as u32),
            ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION | ERROR_DELETE_PENDING
        )
    {
        return false;
    }
    unsafe {
        SetTimer(
            Some(owner),
            RETRY_TIMER,
            USER_TIMER_MINIMUM << attempt,
            None,
        ) != 0
    }
}
pub(crate) fn cancel_retry(owner: HWND) {
    unsafe {
        let _ = KillTimer(Some(owner), RETRY_TIMER);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Desktop {
    pub contrast: Option<Palette>,
    pub effects: bool,
    pub motion: bool,
}
impl Desktop {
    pub fn current() -> Self {
        let mut info = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        let high = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                info.cbSize,
                Some((&raw mut info).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
                && info.dwFlags.contains(HCF_HIGHCONTRASTON)
        };
        let get = |index| paint::color(unsafe { GetSysColor(index) }).0;
        let contrast = high.then(|| {
            Palette::high_contrast(
                get(COLOR_WINDOW),
                get(COLOR_WINDOWTEXT),
                get(COLOR_HIGHLIGHT),
                get(COLOR_HIGHLIGHTTEXT),
            )
        });
        let effects = !high
            && UISettings::new()
                .and_then(|ui| ui.AdvancedEffectsEnabled())
                .unwrap_or(false);
        let motion = effects
            && UISettings::new()
                .and_then(|ui| ui.AnimationsEnabled())
                .unwrap_or(false);
        Self {
            contrast,
            effects,
            motion,
        }
    }
}

pub(crate) fn caption(hwnd: HWND, colors: Palette, fallback: u32) {
    let color = |c| paint::color(c).0;
    let auto = 0xffff_ffff;
    let background = if colors.high() {
        auto
    } else {
        color(colors.or(fallback, colors.background))
    };
    let text = if colors.native() && !colors.high() {
        color(colors.text)
    } else {
        auto
    };
    for (attr, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(colors.dark())),
        (DWMWA_CAPTION_COLOR, background),
        (DWMWA_TEXT_COLOR, text),
    ] {
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                attr,
                (&raw const value).cast(),
                size_of::<u32>() as u32,
            );
        }
    }
}
