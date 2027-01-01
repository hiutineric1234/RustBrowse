//! Debug-only WebView2 checks for the isolated desktop fixtures.
use super::*;

impl Page {
    // Browser-generated pointer events for the local, debug-only popup fixture.
    pub fn test_click(&self) -> WinResult<()> {
        for kind in ["mousePressed", "mouseReleased"] {
            let p = serde_json::json!({"type": kind, "button":"left", "x": 40, "y": 40, "clickCount":1});
            unsafe {
                self.core.CallDevToolsProtocolMethod(
                    &HSTRING::from("Input.dispatchMouseEvent"),
                    &HSTRING::from(p.to_string()),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
                )?;
            }
        }
        Ok(())
    }
    // DirectComposition content can be absent from GetDC on a noninteractive desktop.
    // Only the isolated local regression pages use this in-process preview.
    pub fn test_preview(&self, path: &Path) -> WinResult<()> {
        use windows::Win32::{System::Com::*, UI::Shell::SHCreateStreamOnFileEx};
        unsafe {
            let stream = SHCreateStreamOnFileEx(
                &HSTRING::from(path.as_os_str()),
                (STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE).0,
                0,
                true,
                None,
            )?;
            self.core.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &CapturePreviewCompletedHandler::create(Box::new(|hr| hr)),
            )
        }
    }
    pub fn test_process_ids(&self) -> WinResult<Vec<u32>> {
        let env = unsafe { self.core.cast::<ICoreWebView2_2>()?.Environment()? };
        usage::play_processes(&env)
    }
    pub fn check_bounds(&self, bounds: RECT) -> bool {
        let mut current = RECT::default();
        unsafe { self.ctl.0.Bounds(&mut current).is_ok() && current == bounds }
    }
    // Query the runtime itself so tests cover COM effects, not just UI state.
    pub fn check_profile(&self, visible: bool, low: bool, muted: bool, paused: bool) -> bool {
        let check = || -> WinResult<bool> {
            unsafe {
                let mut shown = BOOL::default();
                let mut silent = BOOL::default();
                let mut suspend = BOOL::default();
                let mut level = COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL;
                self.ctl.0.IsVisible(&mut shown)?;
                self.core.cast::<ICoreWebView2_8>()?.IsMuted(&mut silent)?;
                self.core
                    .cast::<ICoreWebView2_3>()?
                    .IsSuspended(&mut suspend)?;
                self.core
                    .cast::<ICoreWebView2_19>()?
                    .MemoryUsageTargetLevel(&mut level)?;
                Ok(shown.as_bool() == visible
                    && silent.as_bool() == muted
                    && suspend.as_bool() == paused
                    && (level == COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW) == low)
            }
        };
        check().unwrap_or(false)
    }
}
