//! One native, non-activating tooltip for the browser's custom-drawn buttons.
//! Forward only mouse messages for the browser chrome. Nothing hooks the
//! keyboard, inspects web content, polls the pointer or subclasses the editor.
use crate::{
    paint::Area,
    state::{finder, Organize as O},
    *,
};
use windows::{core::PWSTR, Win32::UI::Controls::*};

#[derive(Default)]
pub(crate) struct Hints {
    window: HWND,
    active: Option<(HWND, RECT, Action)>,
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
    fn show(&mut self, owner: HWND, hwnd: HWND, rect: RECT, action: Action, text: &str) {
        let Some(control) = self.window(owner) else {
            return;
        };
        for ch in text.chars().filter(|c| !c.is_control()).take(180) {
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
    fn describe(&self, action: &Action) -> Option<String> {
        use Action as A;
        use Panel as P;
        let cmd = commands::COMMANDS.iter().find(|cmd| &cmd.action == action);
        let mut label = match action {
            A::Organize(O::PreviousSpace | O::NextSpace) => {
                let previous = matches!(action, A::Organize(O::PreviousSpace));
                format!("{}  ·  {}", cmd?.title, self.adjacent_space(previous)?.name)
            }
            A::Show(P::Spaces) => format!("Switch space  ·  {}", self.current_space().name),
            A::Show(P::EditSpace(None)) => "New space".into(),
            A::Show(P::EditSpace(Some(_))) => "Rename or change space color".into(),
            A::Show(P::EditGroup(None)) => "New tab group".into(),
            A::Show(P::Profiles) => "Play settings and profiles".into(),
            A::Show(P::GameUsage) => "Game CPU and memory".into(),
            A::Show(P::FindTabs) if self.private => "Search private tabs".into(),
            A::Show(P::FindTabs) => "Search tabs in all spaces".into(),
            A::ToggleRail if self.w < 820 => "Compact tabs  ·  Widen the window for titles".into(),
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
            A::Select(id) => {
                let tab = self.tabs.iter().find(|t| t.id == *id)?;
                let title = finder::title(&tab.title);
                if title.is_empty() {
                    return None;
                }
                title.to_string()
            }
            A::Close(_) => "Close tab".into(),
            A::PopOut => "Move Play to a separate window".into(),
            A::Timer(player::TimerCommand::Open) => "AFK timer".into(),
            A::OpenExtension(id) => self.extensions.iter().find(|e| e.id == *id)?.name.clone(),
            A::Pin(tool) => if self.prefs.pinned.contains(tool) {
                "Unpin from toolbar"
            } else {
                "Pin to toolbar"
            }
            .into(),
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
        let Some((rect, action)) = target else {
            self.hints.hide();
            return;
        };
        if !self
            .hints
            .active
            .as_ref()
            .is_some_and(|(h, r, a)| *h == msg.hwnd && *r == rect && a == action)
        {
            self.hints.hide();
            let Some(text) = self.describe(action) else {
                return;
            };
            self.hints
                .show(self.hwnd, msg.hwnd, rect, action.clone(), &text);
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
            | crate::WM_MOUSELEAVE
            | WM_LBUTTONDOWN
            | WM_RBUTTONDOWN
            | WM_MBUTTONDOWN
            | WM_MOUSEWHEEL
            | WM_KEYDOWN
            | WM_SYSKEYDOWN
    ) {
        DATA.with(|d| {
            if let Ok(mut state) = d.try_borrow_mut() {
                if let Some(a) = state.as_mut() {
                    a.handle_hint(msg);
                    #[cfg(debug_assertions)]
                    if msg.message == WM_MOUSEMOVE {
                        if let Some(probe) = &mut a.probe {
                            probe.check_space_hint(&a.hints);
                        }
                    }
                }
            }
        });
    }
}
