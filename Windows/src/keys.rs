//! Keyboard commands belong to the focused Sable window. No global hooks.
use crate::{
    commands::{Command, COMMANDS},
    model::Prefs,
    Action as A,
};
use serde::{Deserialize, Serialize};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub key: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}
pub(crate) const fn key(key: u32) -> Chord {
    Chord {
        key,
        ctrl: false,
        alt: false,
        shift: false,
    }
}
pub(crate) const fn ctrl(k: u32) -> Chord {
    Chord {
        ctrl: true,
        ..key(k)
    }
}
pub(crate) const fn with_shift(k: u32) -> Chord {
    Chord {
        shift: true,
        ..ctrl(k)
    }
}
pub(crate) const fn alt(k: u32) -> Chord {
    Chord {
        alt: true,
        ..key(k)
    }
}
impl Chord {
    pub fn read(key: u32) -> Self {
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
        Self {
            key,
            ctrl: down(VK_CONTROL),
            alt: down(VK_MENU),
            shift: down(VK_SHIFT),
        }
    }
    pub fn modifier(self) -> bool {
        matches!(self.key,0x10..=0x12|0x5b|0x5c|0xa0..=0xa5|0xe5|0xe7)
    }
    pub fn valid(self) -> bool {
        // Leave plain typing, AltGr, clipboard/editing and system keys alone.
        if self.ctrl && self.alt || self.alt && matches!(self.key, 9 | 0x73) {
            return false;
        }
        if (0x70..=0x7b).contains(&self.key) {
            return true;
        }
        if !(self.ctrl || self.alt) {
            return false;
        }
        if self.ctrl && !self.shift && matches!(self.key, 0x41 | 0x43 | 0x56 | 0x58 | 0x59 | 0x5a) {
            return false;
        }
        matches!(self.key,9|0x25..=0x28|0x30..=0x39|0x41..=0x5a)
    }
    pub fn label(self) -> String {
        let name = match self.key {
            9 => "Tab".into(),
            0x25 => "Left".into(),
            0x26 => "Up".into(),
            0x27 => "Right".into(),
            0x28 => "Down".into(),
            0x70..=0x7b => format!("F{}", self.key - 0x6f),
            0x30..=0x39 | 0x41..=0x5a => (self.key as u8 as char).to_string(),
            _ => "Unknown".into(),
        };
        format!(
            "{}{}{}{name}",
            if self.ctrl { "Ctrl + " } else { "" },
            if self.alt { "Alt + " } else { "" },
            if self.shift { "Shift + " } else { "" }
        )
    }
}

impl Prefs {
    pub fn binding(&self, cmd: &Command) -> Option<Chord> {
        if let Some(custom) = self.keys.get(cmd.id) {
            return custom.filter(|k| k.valid());
        }
        // A newly introduced default must not steal a shortcut saved in
        // an older version. Explicit user bindings take precedence.
        cmd.default.filter(|key| {
            key.valid()
                && !self.keys.iter().any(|(id, assigned)| {
                    *assigned == Some(*key) && COMMANDS.iter().any(|other| other.id == id)
                })
        })
    }
    pub fn key_action(&self, chord: Chord) -> Option<A> {
        if !chord.valid() {
            return None;
        }
        COMMANDS
            .iter()
            .find(|cmd| self.binding(cmd) == Some(chord))
            .map(|cmd| cmd.action.clone())
    }
    pub fn bind(&mut self, index: usize, new: Option<Chord>) -> Result<(), String> {
        let cmd = COMMANDS.get(index).ok_or("Unknown command")?;
        if let Some(k) = new {
            if !k.valid() {
                return Err("Use a function key, or Ctrl / Alt with a letter or number.".into());
            }
            if let Some(other) = COMMANDS
                .iter()
                .find(|c| c.id != cmd.id && self.binding(c) == Some(k))
            {
                return Err(format!(
                    "{} already runs {}. Choose another shortcut.",
                    k.label(),
                    other.title
                ));
            }
        }
        if cmd.default == new {
            self.keys.remove(cmd.id);
        } else {
            self.keys.insert(cmd.id.into(), new);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_defaults_yield_to_a_preexisting_custom_binding() {
        let mut p = Prefs::default();
        let undo = with_shift(0x54);
        assert_eq!(p.key_action(undo), Some(A::Reopen));
        p.keys.insert("toolbar".into(), Some(undo));
        assert_eq!(p.key_action(undo), Some(A::Show(crate::Panel::Tools)));
        p.keys.remove("toolbar");
        assert_eq!(p.key_action(undo), Some(A::Reopen));
    }
    #[test]
    fn numbered_and_split_defaults_respect_existing_assignments_and_cleared_keys() {
        let mut p = Prefs::default();
        for (k, id) in [
            (ctrl(0x31), "tab-1"),
            (ctrl(0x39), "tab-last"),
            (key(0x75), "pane-next"),
        ] {
            p.keys.insert("toolbar".into(), Some(k));
            assert_eq!(p.key_action(k), Some(A::Show(crate::Panel::Tools)));
            p.keys.remove("toolbar");
            let i = COMMANDS.iter().position(|c| c.id == id).unwrap();
            p.bind(i, None).unwrap();
            assert_eq!(p.key_action(k), None);
            p.bind(i, Some(k)).unwrap();
            assert_eq!(p.key_action(k), Some(COMMANDS[i].action.clone()));
        }
    }
    #[test]
    fn shortcuts_allow_rebinding_without_intercepting_text() {
        let mut p = Prefs::default();
        let target = COMMANDS.iter().position(|c| c.id == "bitwarden").unwrap();
        for cmd in COMMANDS {
            if let Some(c) = cmd.default {
                assert_eq!(p.key_action(c), Some(cmd.action.clone()), "{}", cmd.id);
            }
        }
        assert!(p.bind(target, Some(key(0x41))).is_err());
        assert!(p.bind(target, Some(ctrl(0x56))).is_err());
        assert!(p.bind(target, Some(key(0x79))).is_err());
        assert!(p.bind(target, Some(alt(0x73))).is_err());
        p.bind(target, Some(key(0x77))).unwrap();
        assert_eq!(p.key_action(with_shift(0x58)), None);
        assert_eq!(p.key_action(key(0x77)), Some(A::Bitwarden));
        let mut restored: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(restored.key_action(key(0x77)), Some(A::Bitwarden));
        restored.bind(target, None).unwrap();
        assert_eq!(restored.key_action(key(0x77)), None);
        assert_eq!(restored.key_action(key(0x79)), Some(A::Borderless));
    }
}
