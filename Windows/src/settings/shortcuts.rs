//! Local list navigation and binding capture. The visible index may change
//! with a filter. Capture and reset always use the stable command index.
use super::*;
use crate::{
    commands::{self, Command, Menu},
    keys,
    model::Prefs,
};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub enum Filter {
    #[default]
    All,
    Tabs,
    Play,
    Assigned,
    Custom,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum KeyNav {
    Filter(Filter),
    Category(bool),
    Move(bool),
    Edge(bool),
    Choose,
}

impl Filter {
    pub(crate) const ALL: [Self; 5] = [
        Self::All,
        Self::Tabs,
        Self::Play,
        Self::Assigned,
        Self::Custom,
    ];
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Tabs => "Tabs & split",
            Self::Play => "Play",
            Self::Assigned => "Assigned",
            Self::Custom => "Custom",
        }
    }
    pub(crate) fn includes(self, cmd: &Command, prefs: &Prefs) -> bool {
        use crate::tools::Tool::*;
        match self {
            Self::All => true,
            Self::Tabs => {
                cmd.menu == Menu::Tabs
                    || matches!(
                        cmd.tool,
                        New | Close | Next | Previous | Save | Saved | NextSpace | PreviousSpace
                    )
                    || matches!(cmd.action, Action::JumpTab(_) | Action::CyclePane(_))
            }
            Self::Play => {
                cmd.menu == Menu::Playback
                    || matches!(
                        cmd.tool,
                        PinPlaySettings | Afk | Full | Borderless | Bitwarden
                    )
            }
            Self::Assigned => prefs.binding(cmd).is_some(),
            Self::Custom => prefs.keys.contains_key(cmd.id),
        }
    }
    fn adjacent(self, forward: bool) -> Self {
        let i = Self::ALL.iter().position(|&f| f == self).unwrap();
        let n = Self::ALL.len();
        Self::ALL[(i + if forward { 1 } else { n - 1 }) % n]
    }
}

impl Window {
    fn navigate_keys(&mut self, prefs: &Prefs, op: KeyNav) {
        if self.capture.is_some() {
            return;
        }
        if let KeyNav::Category(forward) = op {
            return self.navigate_keys(prefs, KeyNav::Filter(self.filter.adjacent(forward)));
        }
        if let KeyNav::Filter(filter) = op {
            self.filter = filter;
            self.scroll = 0;
            self.focused = None;
            self.hover = None;
            self.pressed = None;
            self.hits.clear();
            return;
        }
        let list = commands::COMMANDS
            .iter()
            .enumerate()
            .filter_map(|(i, c)| self.filter.includes(c, prefs).then_some(i))
            .collect::<Vec<_>>();
        let Some(last) = list.len().checked_sub(1) else {
            self.focused = None;
            return;
        };
        let current = self
            .focused
            .and_then(|id| list.iter().position(|&x| x == id));
        let next = match op {
            KeyNav::Move(forward) => current.map(|row| {
                if forward {
                    (row + 1).min(last)
                } else {
                    row.saturating_sub(1)
                }
            }),
            KeyNav::Edge(end) => Some(if end { last } else { 0 }),
            _ => current,
        }
        .unwrap_or(self.scroll.min(last));
        self.focused = Some(list[next]);
        if op == KeyNav::Choose {
            self.capture = self.focused;
        }
    }
}

pub fn key_event(owner: HWND, msg: &MSG, key: u32) -> bool {
    let focus = try_with_app(|app| {
        app.settings
            .as_ref()
            .filter(|w| w.hwnd == msg.hwnd)
            .map(|w| (w.capture.is_some(), w.section == Section::Shortcuts))
    })
    .flatten();
    let Some((capturing, shortcuts)) = focus else {
        return false;
    };
    if capturing {
        let chord = keys::Chord::read(key);
        if !chord.modifier() && msg.lParam.0 & (1 << 30) == 0 {
            post(owner, Event::Preference(Action::Captured(chord)));
        }
        return true;
    }
    if shortcuts && msg.message != WM_SYSKEYDOWN {
        let nav = match key {
            0x25 => Some(KeyNav::Category(false)),
            0x27 => Some(KeyNav::Category(true)),
            0x26 => Some(KeyNav::Move(false)),
            0x28 => Some(KeyNav::Move(true)),
            0x24 => Some(KeyNav::Edge(false)),
            0x23 => Some(KeyNav::Edge(true)),
            13 | 32 => Some(KeyNav::Choose),
            _ => None,
        };
        if let Some(nav) = nav {
            if nav != KeyNav::Choose || msg.lParam.0 & (1 << 30) == 0 {
                post(owner, Event::Preference(Action::BrowseKeys(nav)));
            }
            return true;
        }
    }
    let action = match key {
        27 => Action::ExitPanel,
        0x21 => Action::Scroll(-6),
        0x22 => Action::Scroll(6),
        0x26 => Action::Scroll(-1),
        0x28 => Action::Scroll(1),
        _ => return msg.message != WM_SYSKEYDOWN,
    };
    post(owner, Event::Preference(action));
    true
}

impl App {
    pub(super) fn save_bindings(&mut self) {
        self.save_prefs();
        if !self.isolated && !self.private {
            self.notify_options_changed();
        }
    }

    pub(super) fn edit_shortcuts(&mut self, w: &mut Window, a: Action) {
        match a {
            Action::BrowseKeys(op) => w.navigate_keys(&self.prefs, op),
            Action::Bind(i)
                if commands::COMMANDS
                    .get(i)
                    .is_some_and(|c| w.filter.includes(c, &self.prefs)) =>
            {
                w.focused = Some(i);
                w.capture = (w.capture != Some(i)).then_some(i);
            }
            Action::Captured(chord) => {
                if let Some(i) = w.capture.take().filter(|_| chord.key != 27) {
                    let binding = (!matches!(chord.key, 8 | 46)).then_some(chord);
                    match self.prefs.bind(i, binding) {
                        Ok(()) => self.save_bindings(),
                        Err(e) => {
                            w.capture = Some(i);
                            w.message = Some(e.to_string());
                        }
                    }
                }
            }
            Action::DefaultKey(i)
                if commands::COMMANDS
                    .get(i)
                    .is_some_and(|c| w.filter.includes(c, &self.prefs)) =>
            {
                w.capture = None;
                if let Some(cmd) = commands::COMMANDS.get(i) {
                    match self.prefs.bind(i, cmd.default) {
                        Ok(()) => self.save_bindings(),
                        Err(e) => w.message = Some(e.to_string()),
                    }
                }
            }

            _ => {}
        }
    }
}
