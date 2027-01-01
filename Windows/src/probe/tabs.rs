//! Exercise the real sidebar and its action popup in a new probe profile.
//! Only the selected loopback fixture gets a renderer. Other entries stand
//! in for restored, sleeping tabs and must never trigger page requests.
use super::*;
use crate::{model::TabFont, settings::Section, state::Organize as O};

const GROUP: &str = "閱讀清單";
const SAMPLES: [(&str, &str); 12] = [
    ("Postbox", "mail.example"),
    ("香港週末行程安排及交通資訊", "city.example"),
    ("Music library", "music.example"),
    ("Book design · Layout and typography", "studio.example"),
    ("咖啡店地圖 · 九龍", "city.example"),
    ("Web Audio API", "docs.example"),
    ("網頁遊戲精選與攻略 | 第一季", "play.example"),
    ("Web Audio API — AudioContext", "docs.example"),
    ("字體和排版", "studio.example"),
    ("Open projects", "work.example"),
    ("Work notes", "work.example"),
    ("Calendar", "agenda.example"),
];

impl Probe {
    pub(crate) fn check_tab_hint(&mut self, hints: &crate::hints::Hints) {
        // The inactive test desktop may immediately send WM_MOUSELEAVE.
        if self.phase == 926 {
            self.saw_tab_hint |= hints.registered(SAMPLES[3].0) && hints.registered(SAMPLES[3].1);
        }
    }

    pub(super) fn tabs_probe(&mut self, a: &mut App) {
        let preview = a.base.join("tab-preview.png");
        let shot = |name: &str| unsafe {
            capture_surfaces(
                a.hwnd,
                &self.folder.join(format!("{name}.bmp")),
                &[(a.bounds(), preview.clone())],
            );
        };
        let active = a.current().ticket;
        if (902..=930).contains(&self.phase)
            && (active != self.ticket
                || a.tabs.len() != 13
                || a.tabs.iter().filter(|t| t.ticket != 0).count() != 1
                || !a
                    .current()
                    .page
                    .as_ref()
                    .is_some_and(|p| p.visible && p.check_bounds(a.bounds()))
                || a.current().loading)
        {
            self.end(
                a,
                "FAIL tab operation replaced the page or woke a sleeping tab",
            );
            return;
        }
        match self.phase {
            900 => {
                for _ in SAMPLES {
                    a.do_action(Action::New);
                }
                a.spaces.push(session::Space {
                    id: 1,
                    name: "Work".into(),
                    color: 1,
                });
                for (i, (title, host)) in SAMPLES.iter().enumerate() {
                    let t = &mut a.tabs[i];
                    t.title = title.to_string();
                    t.url = format!("https://{host}/sample-{i}");
                    if i == 0 {
                        t.pinned = true;
                    }
                    if (3..=5).contains(&i) {
                        t.group = GROUP.to_string();
                    }
                    if i >= 9 {
                        t.space = 1;
                    }
                }
                a.tabs[12].group = GROUP.to_string();
                a.tabs[9].last_in_space = true;
                a.do_action(Action::Go(format!("{}pane-2", self.server)));
                self.advance(901, "Load one local page in a multilingual 13-tab profile");
            }
            901 if a.current().title == "Project notebook" && !a.current().loading => {
                self.ticket = active;
                self.baseline = a.tabs[4].id;
                if a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .test_preview(&preview)
                    .is_err()
                {
                    self.end(a, "FAIL local page preview");
                    return;
                }
                self.advance(902, "Wait for the real page preview");
            }
            902 if preview_size(&preview).is_some() => {
                // The field and its native child must be confined to the
                // same single strip after a cold launch.
                let field = a.address_rect().pixels(a.scale);
                let mut edit_rect = RECT::default();
                if unsafe { GetWindowRect(a.edit, &mut edit_rect) }.is_err() {
                    self.end(a, "FAIL missing native address editor");
                    return;
                }
                let mut corners = [
                    POINT {
                        x: edit_rect.left,
                        y: edit_rect.top,
                    },
                    POINT {
                        x: edit_rect.right,
                        y: edit_rect.bottom,
                    },
                ];
                unsafe {
                    let _ = MapWindowPoints(None, Some(a.hwnd), &mut corners);
                }
                let [start, end] = corners;
                if start.x < field.left
                    || end.x > field.right
                    || start.y < field.top
                    || end.y > field.bottom
                    || end.x <= start.x
                    || end.y <= start.y
                    || a.header() != state::HEADER
                    || a.bounds().top != (state::HEADER as f32 * a.scale).round() as i32
                    || a.hits
                        .iter()
                        .filter(|(_, action)| *action == Action::PlaceEdit(true))
                        .count()
                        != 1
                {
                    self.end(a, "FAIL navigation field or page bounds");
                    return;
                }
                shot("tabs-oled");
                a.do_action(Action::Focus);
                a.notice("Test notification above a live page");
                self.advance(
                    929,
                    "Check that a notification leaves the editor and web page in place",
                );
            }
            929 => {
                if unsafe { GetFocus() } != a.edit || !a.live_notice() {
                    self.end(a, "FAIL notice took focus or hid the address");
                    return;
                }
                if self.click_popup(a, Action::Dismiss) {
                    self.advance(930, "Dismiss the notice through its own native target");
                }
            }
            930 if a.toast.is_none() => {
                if unsafe { GetFocus() } != a.edit
                    || a.popup.as_ref().is_some_and(|p| p.in_front(a.hwnd))
                {
                    self.end(a, "FAIL notice stuck after dismiss");
                    return;
                }
                if let Some(r) = self.target_main(a, Action::Select(a.tabs[3].id)) {
                    Self::point(a.hwnd, WM_MOUSEMOVE, r.x + 20, r.cy(), a.scale);
                    self.advance(
                        926,
                        "Hover a clipped sleeping title to reveal the full name and origin",
                    );
                }
            }
            926 => {
                if !self.saw_tab_hint {
                    self.end(a, "FAIL incomplete tab title or host hint");
                    return;
                }
                a.hover = Some(Action::Select(a.current().id));
                a.refresh();
                self.advance(928, "Reveal current tab options on hover");
            }
            928 => {
                if self.click_main(a, Action::Organize(O::Tab(a.current().id))) {
                    self.advance(903, "Open the current tab's visible options");
                }
            }
            903 if a.panel == Panel::TabGroups && a.subject_index() == Some(a.sel) => {
                self.snap(a, "tabs-options");
                if self.click_main(a, Action::Organize(O::Tab(a.current().id))) {
                    self.advance(904, "Click the same ellipsis again to dismiss it");
                }
            }
            904 if a.panel == Panel::Page => {
                // No active pointer on an isolated desktop. Paint the real
                // hover state then click its registered, non-overlapping hit.
                a.hover = Some(Action::Select(self.baseline));
                a.refresh();
                self.advance(905, "Reveal the sleeping tab controls");
            }
            905 => {
                let Some(r) = self.target_main(a, Action::Organize(O::Tab(self.baseline))) else {
                    return;
                };
                let Some(close) = self.target_main(a, Action::Close(self.baseline)) else {
                    return;
                };
                if r.has(close.mid(), close.cy()) || close.has(r.mid(), r.cy()) {
                    self.end(a, "FAIL overlapping close and menu actions");
                    return;
                }
                Self::click_area(a.hwnd, r, a.scale);
                self.advance(906, "Click background tab options");
            }
            906 if a.panel == Panel::TabGroups && a.subject_index() == Some(4) => {
                self.snap(a, "tabs-background");
                if self.click_main(a, Action::Show(Panel::Groups(false))) {
                    self.advance(922, "Open global Groups from the background tab menu");
                }
            }
            922 if a.panel == Panel::Groups(false) => {
                if a.subject_index() != Some(a.sel) {
                    self.end(a, "FAIL global Groups still targets the background tab");
                    return;
                }
                if self.click_popup(a, Action::ExitPanel) {
                    self.advance(923, "Dismiss global Groups");
                }
            }
            923 if a.panel == Panel::Page => {
                a.hover = Some(Action::Select(self.baseline));
                a.refresh();
                self.advance(924, "Reveal options on the sleeping tab again");
            }
            924 => {
                if self.click_main(a, Action::Organize(O::Tab(self.baseline))) {
                    self.advance(925, "Reopen the background tab menu");
                }
            }
            925 if a.panel == Panel::TabGroups && a.subject_index() == Some(4) => {
                if self.click_popup(a, Action::Show(Panel::TabSpaces)) {
                    self.advance(907, "Choose Move to space");
                }
            }
            907 if a.panel == Panel::TabSpaces && a.subject_index() == Some(4) => {
                self.snap(a, "tabs-move");
                if self.click_popup(a, Action::Show(Panel::TabGroups)) {
                    self.advance(919, "Back to the same background tab");
                }
            }
            919 if a.panel == Panel::TabGroups && a.subject_index() == Some(4) => {
                if self.click_popup(a, Action::Show(Panel::TabSpaces)) {
                    self.advance(920, "Reopen the destination list");
                }
            }
            920 if a.panel == Panel::TabSpaces && a.subject_index() == Some(4) => {
                if self.click_popup(a, Action::Organize(O::Move(1))) {
                    self.advance(908, "Move a sleeping tab without switching spaces");
                }
            }
            908 if a.panel == Panel::Page
                && a.tabs.iter().any(|t| t.id == self.baseline && t.space == 1) =>
            {
                a.do_action(Action::Dismiss);
                a.show_settings(Section::Appearance).unwrap();
                self.advance(909, "Open Appearance");
            }
            909 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.section == Section::Appearance) =>
            {
                if self.click_setting(a, Action::Configure(Section::TabFont)) {
                    self.advance(910, "View real font samples");
                }
            }
            910 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.section == Section::TabFont) =>
            {
                self.snap_settings(a, "tabs-fonts");
                if self.click_setting(a, Action::SetTabFont(TabFont::Rounded)) {
                    self.advance(911, "Change the tab font");
                }
            }
            911 if a.prefs.tab_font == TabFont::Rounded => {
                if !model::Prefs::read(&a.base.join("Preferences.json"))
                    .is_ok_and(|p| p.tab_font == TabFont::Rounded)
                {
                    self.end(a, "FAIL tab font was not saved");
                    return;
                }
                if self.click_setting(a, Action::Configure(Section::Appearance)) {
                    self.advance(912, "Return to Appearance");
                }
            }
            912 if a
                .settings
                .as_ref()
                .is_some_and(|w| w.section == Section::Appearance) =>
            {
                if self.click_setting(a, Action::ToggleOled) {
                    self.advance(913, "Keep the chosen tab style with glass");
                }
            }
            913 if !a.prefs.oled => {
                post(a.hwnd, Event::Preference(Action::ExitPanel));
                self.advance(914, "Close settings without touching page focus");
            }
            914 if a.settings.is_none() => {
                shot("tabs-glass");
                let file = a.base.join("fixtures/Windual/appearance-v1.json");
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                model::write_atomic(&file, include_bytes!("../../tests/appearance-ocean.json"))
                    .unwrap();
                a.sync_appearance(crate::appearance::Trigger::Popup);
                self.advance(927, "Reload the isolated Ocean palette on one-line tabs");
            }
            927 if a.colors.native() && a.colors.accent == 0x7dccff => {
                shot("tabs-ocean");
                if self.click_main(a, Action::Organize(O::ToggleGroup(GROUP.into()))) {
                    self.advance(915, "Collapse the group containing the active tab");
                }
            }
            915 if a.group_style(GROUP).collapsed => {
                shot("tabs-collapsed");
                if self.click_main(a, Action::Organize(O::ToggleGroup(GROUP.into()))) {
                    self.advance(916, "Expand before scrolling the active row out of view");
                }
            }
            916 if !a.group_style(GROUP).collapsed => {
                let size = Self::window(a);
                if unsafe {
                    SetWindowPos(
                        a.hwnd,
                        None,
                        0,
                        0,
                        size.right - size.left,
                        (562. * a.scale) as i32,
                        SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                }
                .is_err()
                {
                    self.end(a, "FAIL resizing the probe");
                    return;
                }
                a.do_action(Action::ScrollRail(-99));
                self.advance(917, "First page of a short sidebar");
            }
            917 if a.first == 0 && a.manual_scroll => {
                if a.current()
                    .page
                    .as_ref()
                    .unwrap()
                    .test_preview(&preview)
                    .is_err()
                {
                    self.end(a, "FAIL resized page preview");
                    return;
                }
                self.advance(921, "Capture the resized sidebar");
            }
            921 if preview_size(&preview).is_some() => {
                shot("tabs-reveal");
                if self
                    .target_main(a, Action::Show(Panel::EditGroup(None)))
                    .is_none()
                {
                    self.end(a, "FAIL scrolling hid the new group button");
                    return;
                }
                if a.hits
                    .iter()
                    .any(|(_, op)| *op == Action::Select(a.current().id))
                {
                    self.end(a, "FAIL current row was not scrolled away");
                    return;
                }
                if self.click_main(a, Action::RevealTab) {
                    self.advance(918, "Jump back without scrolling or reloading a website");
                }
            }
            918 if !a.manual_scroll
                && a.hits
                    .iter()
                    .any(|(_, op)| *op == Action::Select(a.current().id)) =>
            {
                if a.hits.iter().any(|(_, op)| *op == Action::RevealTab) {
                    self.end(a, "FAIL stale jump control");
                    return;
                }
                self.end(a, "PASS");
            }
            _ => {}
        }
    }
}
