//! Uses only the probe profile. No desktop file, OS settings or user windows.
use super::*;
use crate::appearance::Material;
use settings::Section;
use windows::Win32::UI::Controls::{EM_GETSEL, EM_SETSEL};

const OCEAN: &[u8] = include_bytes!("../../tests/appearance-ocean.json");
const DRAFT: &str = "sample.測試/input";

fn replacement(changes: serde_json::Value) -> Vec<u8> {
    let mut data: serde_json::Value = serde_json::from_slice(OCEAN).unwrap();
    for (key, value) in changes.as_object().unwrap() {
        data[key] = value.clone();
    }
    serde_json::to_vec(&data).unwrap()
}

impl Probe {
    pub(super) fn appearance_probe(&mut self, a: &mut App) {
        use serde_json::json;
        let path = a.base.join("fixtures/Windual/appearance-v1.json");
        let publish = |bytes: &[u8]| model::write_atomic(&path, bytes).unwrap();
        let event = |cmd| post(a.hwnd, Event::Action(cmd));
        let close = || post(a.hwnd, Event::Preference(Action::ExitPanel));
        let ocean = a.colors.native() && a.colors.accent == 0x7dccff;
        let local = !a.colors.native();
        let settings = |section| {
            a.settings
                .as_ref()
                .is_some_and(|w| w.section == section && !w.hits.is_empty())
        };
        if (816..=823).contains(&self.phase) {
            let selection = unsafe { SendMessageW(a.edit, EM_GETSEL, None, None).0 as u32 };
            if a.current().ticket != self.ticket
                || a.tabs.len() != 1
                || !a.current().live()
                || a.current().url != format!("{}pane-1", self.server)
                || a.current().loading
                || a.current().title != "Weekend reading"
                || unsafe { GetFocus() } != a.edit
                || selection != 3 + (9 << 16)
                || !edit::modified(a.edit)
                || edit::submitted_text(a.edit).as_deref() != Some(DRAFT)
            {
                self.end(
                    a,
                    "FAIL page, focus, modified text or selection changed on recolor",
                );
                return;
            }
        }
        match self.phase {
            800 => {
                a.show_settings(Section::General).unwrap();
                // Force WM_PAINT inside dispatch as can happen during ShowWindow.
                let hwnd = a.settings.as_ref().unwrap().hwnd;
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    let _ = UpdateWindow(hwnd);
                }
                self.advance(801, "Synchronous first paint while opening Settings");
            }
            801 => {
                if !settings(Section::General) {
                    self.end(a, "FAIL pending Settings paint lost during dispatch");
                    return;
                }
                self.snap_settings(a, "settings-first-paint");
                if self.click_setting(a, Action::Configure(Section::Appearance)) {
                    self.advance(802, "Open Appearance via first-paint hit targets");
                }
            }
            802 if settings(Section::Appearance) && a.prefs.oled && !a.colors.glass() => {
                self.snap_settings(a, "appearance-oled");
                if self.click_setting(a, Action::ToggleOled) {
                    self.advance(803, "Disable OLED to enable the local glass material");
                }
            }
            803 if !a.prefs.oled && local => {
                let _ = writeln!(
                    self.log,
                    "Local material with OLED disabled: {:?}",
                    a.colors.material
                );
                self.snap_settings(a, "appearance-local");
                close();
                self.advance(804, "Close Settings without touching a tab");
            }
            804 if a.settings.is_none() => {
                self.snap(a, "sable-glass");
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                publish(OCEAN);
                event(Action::Show(Panel::Tools));
                self.advance(805, "Discover a new Windual folder on the next popup");
            }
            805 if a.panel == Panel::Tools && ocean && a.colors.surface == 0x142d48 => {
                self.snap(a, "windual-menu");
                if self.click_popup(a, Action::ExitPanel) {
                    self.advance(806, "Old publishers omit material and syncBrowser");
                }
            }
            806 if a.panel == Panel::Page && ocean => {
                let _ = writeln!(
                    self.log,
                    "Windual default material: {:?}",
                    a.colors.material
                );
                self.snap(a, "windual-ocean");
                event(Action::Configure(Section::Appearance));
                self.advance(807, "Reopen Settings in the synchronized palette");
            }
            807 if settings(Section::Appearance) && ocean => {
                self.snap_settings(a, "windual-settings");
                if self.click_setting(a, Action::ToggleWindual) {
                    self.advance(808, "Opt out locally");
                }
            }
            808 if !a.windual.follow && local => {
                if fs::read(&path).unwrap() != OCEAN {
                    self.end(a, "FAIL browser changed the shared file");
                    return;
                }
                publish(&replacement(
                    json!({"style":"sunset","accent":"#FFAE86","material":"frosted"}),
                ));
                self.advance(809, "File replacement cannot override the saved opt-out");
            }
            809 if !a.windual.follow && local => {
                let mut reader = crate::appearance::Source::new(&a.base, true);
                if reader
                    .refresh(a.hwnd, crate::appearance::Trigger::Refresh, false)
                    .native()
                    || reader.follow
                {
                    self.end(a, "FAIL opt-out did not persist");
                    return;
                }
                if self.click_setting(a, Action::ToggleWindual) {
                    self.advance(810, "Re-enable local follow and read latest file");
                }
            }
            810 if a.windual.follow && a.colors.primary == 0xffae86 => {
                publish(&replacement(json!({"syncBrowser":false})));
                self.advance(
                    811,
                    "Windual pauses sync without changing Sable's saved choice",
                );
            }
            811 if local && a.windual.follow => {
                self.snap_settings(a, "windual-paused");
                publish(&replacement(json!({"syncBrowser":true,"material":"clear"})));
                self.advance(812, "Windual resumes without another click or activation");
            }
            812 if ocean && a.windual.follow => {
                let _ = writeln!(self.log, "Windual clear material: {:?}", a.colors.material);
                self.snap_settings(a, "windual-clear");
                if self.click_setting(a, Action::ToggleOled) {
                    self.advance(813, "OLED supersedes glass while preserving accents");
                }
            }
            813 if a.prefs.oled && ocean && !a.colors.glass() && a.colors.background == 0 => {
                self.snap_settings(a, "windual-oled");
                if self.click_setting(a, Action::ToggleOled) {
                    self.advance(
                        814,
                        "Return to glass without changing the remote preference",
                    );
                }
            }
            814 if !a.prefs.oled && ocean => {
                close();
                event(Action::Go(format!("{}pane-1", self.server)));
                self.advance(815, "Load a real local Chromium page");
            }
            815 if a.settings.is_none()
                && a.current().title == "Weekend reading"
                && !a.current().loading
                // The normal session writer debounces title changes. Start
                // the byte comparison only once that navigation is on disk.
                && fs::read(a.base.join("Session.json")).ok()
                    .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
                    .is_some_and(|doc| doc["open"][0]["title"]=="Weekend reading") =>
            {
                self.ticket = a.current().ticket;
                unsafe {
                    let _ = SetFocus(Some(a.edit));
                    edit::select_all(a.edit);
                    for unit in DRAFT.encode_utf16() {
                        SendMessageW(
                            a.edit,
                            WM_CHAR,
                            Some(WPARAM(unit as usize)),
                            Some(LPARAM(1)),
                        );
                    }
                    SendMessageW(a.edit, EM_SETSEL, Some(WPARAM(3)), Some(LPARAM(9)));
                }
                for name in ["Preferences.json", "Session.json", "Appearance.json"] {
                    let data = fs::read(a.base.join(name)).unwrap();
                    fs::write(a.base.join("fixtures").join(name), data).unwrap();
                }
                self.advance(
                    816,
                    "Leave a mixed-language draft and selection in Rich Edit",
                );
            }
            816 => {
                publish(&replacement(
                    json!({"style":"custom","material":"frosted","accent":"#FF99CC"}),
                ));
                self.advance(817, "Change colors during active typing");
            }
            817 if a.colors.primary == 0xff99cc => {
                publish(&replacement(json!({"glass":false,"material":"clear"})));
                self.advance(818, "A false glass flag takes precedence over clear");
            }
            818 if ocean && a.colors.material == Material::Solid => {
                publish(b"{invalid");
                self.advance(819, "Malformed file falls back without stealing focus");
            }
            819 if local => {
                publish(OCEAN);
                self.advance(820, "Recover on the next atomic replacement");
            }
            820 if ocean => {
                fs::remove_file(&path).unwrap();
                self.advance(821, "Missing file restores local appearance");
            }
            821 if local => {
                publish(&replacement(json!({"material":"frosted"})));
                self.advance(822, "Recreate file and restore synchronized colors");
            }
            822 if ocean => {
                for name in ["Preferences.json", "Session.json", "Appearance.json"] {
                    if fs::read(a.base.join(name)).unwrap()
                        != fs::read(a.base.join("fixtures").join(name)).unwrap()
                    {
                        self.end(
                            a,
                            "FAIL style changes rewrote a local preference or session",
                        );
                        return;
                    }
                }
                self.advance(
                    823,
                    "Profile files, same WebView, selection and draft preserved",
                );
            }
            823 => {
                event(Action::Configure(Section::Appearance));
                self.advance(
                    824,
                    "Open frosted settings after the focused field loses focus",
                );
            }
            824 if settings(Section::Appearance) && ocean => {
                let _ = writeln!(
                    self.log,
                    "Windual frosted material: {:?}",
                    a.colors.material
                );
                self.snap_settings(a, "windual-frosted");
                publish(&replacement(json!({"material":"solid"})));
                self.advance(825, "Select solid without enabling OLED");
            }
            825 if ocean && !a.colors.glass() && !a.prefs.oled => {
                self.snap_settings(a, "windual-solid");
                publish(&replacement(json!({
                    "style":"custom","material":"clear","background":"#F4F8FF","surface":"#E1EEFC",
                    "accent":"#12386C","secondary":"#115751","text":"#E9EEF2","muted":"#CADDEC",
                    "border":"#8AA2BE","glow":"#9BC6EA","shade":"#D6BCDF"
                })));
                let w = a.settings.as_ref().unwrap();
                unsafe {
                    SetWindowPos(
                        w.hwnd,
                        None,
                        0,
                        0,
                        (720. * w.scale()).round() as i32,
                        (494. * w.scale()).round() as i32,
                        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                    .unwrap();
                }
                self.advance(
                    826,
                    "Smallest window, larger labels and a low-contrast light palette",
                );
            }
            826 if settings(Section::Appearance) && a.colors.background == 0xf4f8ff => {
                let w = a.settings.as_ref().unwrap();
                let mut bounds = RECT::default();
                unsafe {
                    GetClientRect(w.hwnd, &mut bounds).unwrap();
                }
                if w.hits.iter().any(|(rect, _)| {
                    let area = rect.pixels(w.scale());
                    area.left < 0
                        || area.top < 0
                        || area.right > bounds.right
                        || area.bottom > bounds.bottom
                }) {
                    self.end(a, "FAIL Settings action outside client bounds");
                    return;
                }
                self.snap_settings(a, "appearance-compact-light");
                if self.click_setting(a, Action::TogglePeek) {
                    self.advance(827, "Click the bottom switch at minimum size");
                }
            }
            827 if !a.prefs.hover_tabs => {
                if self.click_setting(a, Action::TogglePeek) {
                    self.advance(828, "Restore hover and verify nested paint during a resize");
                }
            }
            828 if a.prefs.hover_tabs => {
                let w = a.settings.as_mut().unwrap();
                w.hits.clear();
                unsafe {
                    let _ = InvalidateRect(Some(w.hwnd), None, false);
                    let _ = UpdateWindow(w.hwnd);
                }
                self.advance(
                    829,
                    "No activation or theme message to hide a dropped paint",
                );
            }
            829 if settings(Section::Appearance) => {
                if self.click_setting(a, Action::Configure(Section::General)) {
                    self.advance(830, "Navigate after a deferred redraw");
                }
            }
            830 if settings(Section::General) => {
                self.snap_settings(a, "settings-compact-light");
                publish(&replacement(
                    json!({"transparency":false,"material":"clear"}),
                ));
                self.advance(
                    831,
                    "Honor reduced transparency even when Windual requests clear glass",
                );
            }
            831 if ocean && !a.colors.glass() && !a.prefs.oled => {
                self.appearance_reads = a.windual.shared_reads;
                fs::write(path.with_extension("json.preparing.tmp"), OCEAN).unwrap();
                self.advance(832, "Ignore the publisher's temporary sibling");
            }
            832 => {
                if self.appearance_reads != a.windual.shared_reads {
                    self.end(
                        a,
                        "FAIL unrelated file caused a read of the published theme",
                    );
                    return;
                }
                publish(&replacement(
                    json!({"style":"custom","accent":"#C6EA86","transparency":true,"material":"regular"}),
                ));
                self.advance(
                    833,
                    "Read the final name after ignoring intermediate writes",
                );
            }
            833 if a.colors.primary == 0xc6ea86 => {
                use std::os::windows::fs::OpenOptionsExt;
                // Hold the published file open exclusively without changing its
                // name or contents. Only the retry can make a second read.
                let hold = fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(&path)
                    .unwrap();
                a.sync_appearance(crate::appearance::Trigger::Popup);
                if a.colors.primary != 0xc6ea86 {
                    self.end(a, "FAIL transient lock changed colors");
                    return;
                }
                self.appearance_reads = a.windual.shared_reads;
                drop(hold);
                self.advance(
                    834,
                    "Retry after a sharing violation without waiting for a second rename",
                );
            }
            834 if a.windual.shared_reads > self.appearance_reads
                && a.colors.primary == 0xc6ea86 =>
            {
                self.appearance_reads = a.windual.shared_reads;
                self.advance(
                    835,
                    "Stop retrying as soon as the publisher releases the file",
                );
            }
            835 => {
                if a.windual.shared_reads != self.appearance_reads {
                    self.end(a, "FAIL continued reading at idle");
                    return;
                }
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
