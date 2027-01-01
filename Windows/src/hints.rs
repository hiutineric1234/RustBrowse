//! One native, non-activating tooltip for the browser's custom-drawn buttons.
//! Forward only mouse messages for the browser chrome. Nothing hooks the
//! keyboard, inspects web content, polls the pointer or subclasses the editor.
use crate::paint::ToPixels;
use crate::{
    commands, paint::Area, player, runtime::try_with_app_mut, state::Organize as O, Action, App,
    Panel,
};
use windows::Win32::{
    Foundation::*,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};
use windows::{core::PWSTR, Win32::UI::Controls::*};

#[derive(Default)]
pub(crate) struct Hints {
    window: HWND,
    // A draggable divider has an explanatory hint but no button command.
    active: Option<(HWND, RECT, Option<Action>)>,
    // TTTOOLINFOW may keep a pointer until DELTOOL or owner destruction.
    text: Vec<u16>,
}

pub(crate) fn hit(hits: &[(Area, Action)], scale: f32, lp: LPARAM) -> Option<(RECT, &Action)> {
    let x = (lp.0 as i16 as f32 / scale) as i32;
    let y = ((lp.0 >> 16) as i16 as f32 / scale) as i32;
    hits.iter()
        .rev()
        .find(|(r, _)| r.has(x, y))
        .map(|(r, k)| (r.pixels(scale), k))
}

impl Hints {
    fn window(&mut self, owner: HWND) -> Option<HWND> {
        if self.window.is_invalid() {
            unsafe {
                let init = INITCOMMONCONTROLSEX {
                    dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                    dwICC: ICC_BAR_CLASSES,
                };
                if !InitCommonControlsEx(&init).as_bool() {
                    return None;
                }
                // Owned windows go away with the browser before its App is dropped.
                self.window = CreateWindowExW(
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    TOOLTIPS_CLASSW,
                    None,
                    WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    Some(owner),
                    None,
                    None,
                    None,
                )
                .ok()?;
            }
        }
        Some(self.window)
    }
    fn tool(hwnd: HWND) -> TTTOOLINFOW {
        TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_TRANSPARENT,
            hwnd,
            uId: 1,
            ..Default::default()
        }
    }
    pub(crate) fn hide(&mut self) {
        let Some((hwnd, _, _)) = self.active.take() else {
            return;
        };
        let tool = Self::tool(hwnd);
        unsafe {
            SendMessageW(self.window, TTM_POP, None, None);
            SendMessageW(
                self.window,
                TTM_DELTOOLW,
                None,
                Some(LPARAM(&raw const tool as isize)),
            );
        }
        self.text.clear();
    }
    fn show(&mut self, owner: HWND, hwnd: HWND, rect: RECT, action: Option<Action>, text: &str) {
        let Some(control) = self.window(owner) else {
            return;
        };
        // Allow the complete 200-character browser title and its host. Cap
        // unexpected input without splitting a UTF-16 surrogate pair.
        for ch in text.chars().filter(|c| !c.is_control()).take(512) {
            self.text.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
        }
        self.text.push(0);
        let mut tool = Self::tool(hwnd);
        tool.rect = rect;
        tool.lpszText = PWSTR(self.text.as_mut_ptr());
        unsafe {
            let width = (GetDpiForWindow(hwnd) * 330 / 96) as isize;
            SendMessageW(control, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(width)));
            if SendMessageW(
                control,
                TTM_ADDTOOLW,
                None,
                Some(LPARAM(&raw const tool as isize)),
            )
            .0 != 0
            {
                self.active = Some((hwnd, rect, action));
            } else {
                self.text.clear();
            }
        }
    }
    #[cfg(debug_assertions)]
    pub(crate) fn registered(&self, expected: &str) -> bool {
        self.active.is_some()
            && String::from_utf16_lossy(&self.text).contains(expected)
            && unsafe { SendMessageW(self.window, TTM_GETTOOLCOUNT, None, None).0 == 1 }
    }
}

impl App {
    fn tab_hint(&self, tab: &crate::state::Tab) -> String {
        let title = tab.display_title();
        let detail = self.tab_detail(tab);
        if detail.is_empty() || title == detail {
            title.to_string()
        } else {
            format!("{title}  ·  {detail}")
        }
    }
    fn describe(&self, action: &Action) -> Option<String> {
        use crate::state::canvas::StackCommand as S;
        use Action as A;
        use Panel as P;
        let mut cmd = commands::COMMANDS.iter().find(|cmd| &cmd.action == action);
        let mut label = match action {
            A::Organize(O::PreviousSpace | O::NextSpace) => {
                let previous = matches!(action, A::Organize(O::PreviousSpace));
                format!("{}  ·  {}", cmd?.title, self.adjacent_space(previous)?.name)
            }
            A::Show(P::Spaces) => format!("Switch space  ·  {}", self.current_space().name),
            A::Show(P::TabSpaces) => "Move this tab to another space".into(),
            A::Organize(O::Pin) => {
                if self.tabs[self.subject_index()?].pinned {
                    "Unpin this tab".into()
                } else {
                    "Keep this tab at the top of its group".into()
                }
            }
            A::Show(P::EditSpace(None)) => "New space".into(),
            A::Show(P::EditSpace(Some(_))) => "Rename or change space color".into(),
            A::Show(P::EditGroup(None)) => "New tab group".into(),
            A::Show(P::Engines) => {
                let mode = self.prefs.mode.label();
                let tab = self.current();
                let choice = tab.engine_choice.map_or(mode, |e| e.label());
                if let Some(live) = tab.engine.filter(|e| e.label() != choice) {
                    format!("Browser engine  ·  {choice}  ·  {}", live.label())
                } else {
                    format!("Browser engine  ·  {choice}")
                }
            }
            A::Show(P::Profiles) => "Play settings and profiles".into(),
            A::PinProfiles => if self.profiles_pinned {
                "Unpin Play settings"
            } else {
                "Keep settings open while playing"
            }
            .into(),
            A::SetProfile(player::Profile::Focus) => "Resume the game and normal audio".into(),
            A::SetProfile(player::Profile::Pause) => {
                "Pause scripts and animation. Online games may disconnect.".into()
            }
            A::SetProfile(player::Profile::Afk) => {
                "Hide the game and use less memory. The site controls progress.".into()
            }
            A::GameCpu => {
                "Auto uses 75% in front, 25% in the background and 10% when resting.".into()
            }
            A::KeepScreenOn => "Keep the screen on during visible Focus play".into(),
            A::AutoFull => "Start Play in full screen".into(),
            A::AfkSound => "Mute audio during AFK".into(),
            A::AfkTrigger => "Change when standalone Play enters AFK".into(),
            A::Show(P::GameUsage) => "Game CPU and memory".into(),
            A::Show(P::FindTabs) if self.private => "Search private tabs".into(),
            A::Suggest(crate::state::suggest::Command::Hide(..)) => {
                "Remove suggestion  ·  Shift + Delete".into()
            }
            A::Configure(crate::settings::Section::Data) => "Manage address suggestions".into(),
            A::Show(P::FindTabs) => format!("Search tabs in all spaces  ·  {}", self.tabs.len()),
            A::RevealTab => format!("Show current tab  ·  {}", self.current().display_title()),
            A::ToggleRail if self.on_canvas() => "Leave Canvas and show the tab list".into(),
            A::ToggleRail if self.w < 820 => "Compact tabs  ·  Widen the window for titles".into(),
            A::Split(sable_core::split::Command::Canvas(true)) => {
                "Open a scrolling canvas of tabs in this space".into()
            }
            A::Split(sable_core::split::Command::Canvas(false)) => {
                "Leave Canvas and restore the previous layout".into()
            }
            A::Split(sable_core::split::Command::Spread(true)) => {
                "Read two pages side by side and drag the divider to resize".into()
            }
            A::Split(sable_core::split::Command::Spread(false)) => "Focus on one page".into(),
            A::Split(sable_core::split::Command::Pan(true)) => "Slide to the next page".into(),
            A::Split(sable_core::split::Command::Pan(false)) => "Slide to the previous page".into(),
            A::ToggleRail if self.rail_width() == 56 => "Expand vertical tabs".into(),
            A::ToggleRail => "Collapse vertical tabs".into(),
            A::Organize(O::ToggleGroup(group)) => format!(
                "{} group  ·  {group}",
                if self.group_style(group).collapsed {
                    "Expand"
                } else {
                    "Collapse"
                }
            ),
            A::Organize(O::NewTabIn(group)) => format!("New tab in {group}"),
            A::Organize(O::EditGroup(group)) => format!("Edit group  ·  {group}"),
            A::Organize(O::Tab(_)) => "Tab options  ·  Pin, split, group or move to a space".into(),
            A::VideoButton(_, cmd) => cmd.hint().into(),
            A::Stack(S::Tab(_, id)) => {
                let tab = self.tabs.iter().find(|t| t.id == *id)?;
                format!(
                    "{}  ·  Drag to another pane or down to split",
                    self.tab_hint(tab)
                )
            }
            A::Stack(S::Step(_, true)) => "Next tab in this pane".into(),
            A::Stack(S::Step(_, false)) => "Previous tab in this pane".into(),
            A::Stack(S::Detach(_)) => "Move this tab to a new Canvas pane".into(),
            A::Stack(S::Add(_)) => "New tab in this pane".into(),
            A::New if self.on_canvas() => "New Canvas pane".into(),
            A::Select(id) => {
                let index = self.tabs.iter().position(|t| t.id == *id)?;
                cmd = self.rail().slot_for(index).and_then(|slot| {
                    commands::COMMANDS
                        .iter()
                        .find(|c| c.action == A::JumpTab(slot))
                });
                self.tab_hint(&self.tabs[index])
            }
            A::CloseCurrent if self.game.docked() && self.sel == 0 => "Close this Play pane".into(),
            A::Close(_) | A::CloseCurrent => "Close tab".into(),
            A::AskClosePlay(_) => "Close game…".into(),
            A::FocusDock => "Focus this game".into(),
            A::Split(sable_core::split::Command::Focus(id)) => {
                let t = self.tabs.iter().find(|t| t.id == *id)?;
                if self.on_canvas() {
                    let count = self.stacks.count(*id);
                    let name = self.tab_hint(t);
                    let tabs = if count > 1 {
                        format!("  ·  {count} tabs")
                    } else {
                        String::new()
                    };
                    let focus = if self.current().id == *id && t.page.is_some() {
                        "  ·  Click to refocus"
                    } else {
                        ""
                    };
                    format!("{name}{tabs}{focus}  ·  Drag the bottom title to reorder")
                } else if self.main_split()
                    && self.split_plan().and_then(|p| p.main)
                        != Some(sable_core::split::Pane::Tab(*id))
                {
                    format!("Move to main view  ·  {}", self.tab_hint(t))
                } else {
                    self.tab_hint(t)
                }
            }
            A::Split(sable_core::split::Command::Add(Some(id))) => {
                let tab = self.tabs.iter().find(|t| t.id == *id)?;
                format!("Add to split  ·  {}", self.tab_hint(tab))
            }
            A::Split(sable_core::split::Command::Remove(_)) => {
                "Remove from split  ·  Keep tab open".into()
            }
            A::Show(P::SaveSplit) => {
                cmd = commands::Tool::Save.spec();
                "Save these panes and sizes together".into()
            }
            A::Split(sable_core::split::Command::OpenSet(id)) => if self
                .split_tree()
                .is_some_and(|tree| tree.contains(sable_core::split::Pane::Tab(*id)))
            {
                "Split layout and panes"
            } else {
                "Return to this split"
            }
            .into(),
            A::Split(sable_core::split::Command::FocusPlay(_)) => "Focus the Play pane".into(),
            A::PopOut => "Move Play to a separate window".into(),
            A::Timer(player::TimerCommand::Open) => "AFK timer".into(),
            A::OpenExtension(id) => self
                .extensions
                .installed
                .iter()
                .find(|e| e.id == *id)?
                .name
                .clone(),
            A::Pin(tool) => if self.prefs.pinned.contains(tool) {
                "Unpin from toolbar"
            } else {
                "Pin to toolbar"
            }
            .into(),
            A::Dismiss => self.toast.as_ref()?.0.clone(),
            A::ExitPanel => "Close".into(),
            A::EndPrivate => "Close Incognito".into(),
            A::ScrollRail(by) | A::Scroll(by) => {
                if *by < 0 { "Scroll up" } else { "Scroll down" }.into()
            }
            _ => cmd?.title.into(),
        };
        if let Some(key) = cmd.and_then(|c| self.prefs.binding(c)) {
            label.push_str("  ·  ");
            label.push_str(&key.label());
        }
        Some(label)
    }

    fn handle_hint(&mut self, msg: &MSG) {
        if msg.message != WM_MOUSEMOVE
            || msg.wParam.0 != 0
            || self.pressed.is_some()
            || self.tab_drag.is_some()
            || self.drag.is_some()
        {
            self.hints.hide();
            return;
        }
        let target = if msg.hwnd == self.hwnd {
            hit(&self.hits, self.scale, msg.lParam)
        } else {
            self.popup
                .as_ref()
                .filter(|pop| pop.hwnd == msg.hwnd)
                .and_then(|pop| pop.hint_target(msg.lParam))
        };
        let grip = if msg.hwnd == self.hwnd {
            self.divider_hint(msg.lParam)
        } else {
            None
        };
        let target = grip
            .map(|r| (r, None))
            .or_else(|| target.map(|(r, a)| (r, Some(a))));
        let Some((rect, action)) = target else {
            self.hints.hide();
            return;
        };
        if !self
            .hints
            .active
            .as_ref()
            .is_some_and(|(h, r, a)| *h == msg.hwnd && *r == rect && a.as_ref() == action)
        {
            self.hints.hide();
            let text = match action {
                Some(cmd) => match self.describe(cmd) {
                    Some(label) => label,
                    None => return,
                },
                None => "Drag to resize  ·  Double-click to reset".into(),
            };
            self.hints
                .show(self.hwnd, msg.hwnd, rect, action.cloned(), &text);
        }
        if self.hints.active.is_some() {
            unsafe {
                SendMessageW(
                    self.hints.window,
                    TTM_RELAYEVENT,
                    None,
                    Some(LPARAM(msg as *const MSG as isize)),
                );
            }
        }
    }
}

pub(crate) fn relay(msg: &MSG) {
    if matches!(
        msg.message,
        WM_MOUSEMOVE
            | crate::runtime::WM_MOUSELEAVE
            | WM_LBUTTONDOWN
            | WM_RBUTTONDOWN
            | WM_MBUTTONDOWN
            | WM_MOUSEWHEEL
            | WM_KEYDOWN
            | WM_SYSKEYDOWN
    ) {
        try_with_app_mut(|a| {
            a.handle_hint(msg);
            #[cfg(debug_assertions)]
            if msg.message == WM_MOUSEMOVE {
                if let Some(probe) = &mut a.probe {
                    probe.check_space_hint(&a.hints);
                    probe.check_tab_hint(&a.hints);
                }
            }
        });
    }
}
