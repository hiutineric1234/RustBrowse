//! Read the active URL from the navigation bar of a Servo window we started.
//! The shell's UI Automation provider runs in another process. Keep its COM
//! calls off the window thread and never descend into a web document.
use crate::model::{clean_title, web};
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::Duration,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    System::Com::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

pub struct Bar {
    visibility: Sender<bool>,
    latest: Receiver<(String, String)>,
}
impl Bar {
    pub fn new(child: HWND, host: HWND, pid: u32) -> Option<Self> {
        let (visibility, receive) = mpsc::channel::<bool>();
        let (outgoing, latest) = mpsc::channel();
        let child = child.0 as usize;
        let host = host.0 as usize;
        std::thread::Builder::new()
            .name("Servo address".into())
            .spawn(move || unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
                {
                    let child = HWND(child as _);
                    let host = HWND(host as _);
                    if let Ok(ua) = CoCreateInstance::<_, IUIAutomation>(
                        &CUIAutomation,
                        None,
                        CLSCTX_INPROC_SERVER,
                    ) {
                        let mut visible = false;
                        let mut prior = None;
                        let mut element = None;
                        loop {
                            if visible {
                                match receive.recv_timeout(Duration::from_millis(1150)) {
                                    Ok(show) => visible = show,
                                    Err(RecvTimeoutError::Disconnected) => break,
                                    Err(RecvTimeoutError::Timeout) => {}
                                }
                            } else {
                                let Ok(show) = receive.recv() else { break };
                                visible = show;
                            }
                            let mut actual = 0;
                            GetWindowThreadProcessId(child, Some(&mut actual));
                            if actual != pid || GetParent(child).ok() != Some(host) {
                                break;
                            }
                            if element.is_none() {
                                element = location_control(&ua, child, pid);
                            }
                            if let Some(field) = element.as_ref() {
                                match read(child, field, pid) {
                                    Ok(Some(item)) if prior.as_ref() != Some(&item) => {
                                        prior = Some(item.clone());
                                        if outgoing.send(item).is_err() {
                                            break;
                                        }
                                        let _ = PostMessageW(
                                            Some(host),
                                            crate::runtime::SERVO_LOCATION,
                                            WPARAM(0),
                                            LPARAM(0),
                                        );
                                    }
                                    Err(_) => element = None,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                CoUninitialize();
            })
            .ok()?;
        Some(Self { visibility, latest })
    }
    pub fn show(&self, show: bool) {
        let _ = self.visibility.send(show);
    }
    pub fn take(&self) -> Option<(String, String)> {
        self.latest.try_iter().last()
    }
}
unsafe fn location_control(
    ua: &IUIAutomation,
    child: HWND,
    pid: u32,
) -> Option<IUIAutomationElement> {
    let root = ua.ElementFromHandle(child).ok()?;
    if root.CurrentProcessId().ok()? as u32 != pid {
        return None;
    }
    let walker = ua.RawViewWalker().ok()?;
    let mut item = walker.GetFirstChildElement(&root).ok()?;
    // Servoshell 0.9.0 exposes a row of navigation buttons and one address
    // field as *direct* children of its native window. Fail closed on changes.
    for _ in 0..8 {
        if item.CurrentProcessId().ok()? as u32 != pid {
            return None;
        }
        let role = item.CurrentControlType().ok()?;
        if role == UIA_EditControlTypeId {
            return Some(item);
        }
        if role != UIA_ButtonControlTypeId {
            return None;
        }
        item = walker.GetNextSiblingElement(&item).ok()?;
    }
    None
}
unsafe fn read(
    child: HWND,
    field: &IUIAutomationElement,
    pid: u32,
) -> windows::core::Result<Option<(String, String)>> {
    if field.CurrentProcessId()? as u32 != pid
        || field.CurrentHasKeyboardFocus()?.as_bool()
        || field.CurrentIsPassword()?.as_bool()
    {
        return Ok(None);
    }
    let mut window = RECT::default();
    GetWindowRect(child, &mut window)?;
    let r = field.CurrentBoundingRectangle()?;
    let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(child).max(96) as i32;
    if r.top < window.top
        || r.bottom > window.top + 38 * dpi / 96
        || r.left <= window.left
        || r.right > window.right + 2
        || r.right - r.left < (window.right - window.left) / 3
    {
        return Ok(None);
    }
    let url = field
        .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?
        .CurrentValue()?
        .to_string();
    if !web(&url) {
        return Ok(None);
    }
    let mut title = [0u16; 512];
    let len = GetWindowTextW(child, &mut title) as usize;
    let name = clean_title(&String::from_utf16_lossy(&title[..len]));
    let name = if name.is_empty() || name == url {
        crate::model::host(&url)
    } else {
        name
    };
    Ok(Some((url, name)))
}
