//! Split presets and focus exchange. A preset changes the tree on explicit
//! layout edits only. Selecting a pane exchanges two leaf IDs, never their sizes.
use super::{Axis, Node, Pane, WHOLE};
use crate::geometry::Area;

const MAIN_SHARE: u16 = 6100;

impl Node {
    pub fn follows_focus(&self) -> bool {
        matches!(self, Self::Branch { follow: true, .. })
    }

    /// Canonical layout is landscape. The planner transposes it for portrait
    /// without writing back a screen-specific size to the saved session.
    pub fn arrange_main(&mut self, selected: Pane) {
        if self.count() < 2 || !self.contains(selected) || self.follows_focus() {
            return;
        }
        let mut others = self.panes();
        others.retain(|&p| p != selected);
        if others.is_empty() {
            return;
        }
        *self = Self::Branch {
            axis: Axis::Across,
            share: MAIN_SHARE,
            follow: true,
            title: self.title().map(str::to_owned),
            first: Box::new(Self::Leaf(selected)),
            second: Box::new(Self::side_group(&others)),
        };
    }

    /// Keep the current on-screen geometry when returning to manual mode.
    pub fn freeze(&mut self, bounds: Area) {
        if let Self::Branch { follow, .. } = self {
            if std::mem::take(follow) && bounds.h > bounds.w {
                self.rotate();
            }
        }
    }

    pub fn promote(&mut self, selected: Pane, bounds: Area) -> bool {
        if !self.follows_focus() || !self.contains(selected) {
            return false;
        }
        let Some(main) = self.plan(bounds).main else {
            return false;
        };
        if main == selected {
            return false;
        }
        self.exchange(main, selected);
        true
    }

    fn exchange(&mut self, a: Pane, b: Pane) {
        match self {
            Self::Leaf(pane) if *pane == a => *pane = b,
            Self::Leaf(pane) if *pane == b => *pane = a,
            Self::Leaf(_) => {}
            Self::Branch { first, second, .. } => {
                first.exchange(a, b);
                second.exchange(a, b);
            }
        }
    }

    // Keep the main divider, its orientation and the side chosen with Swap.
    pub(super) fn add_side(&mut self, pane: Pane) {
        if let Self::Branch {
            first,
            second,
            axis,
            share,
            ..
        } = self
        {
            let reversed = *axis == Axis::Down;
            let side =
                if first.count() > 1 || (second.count() == 1 && i32::from(*share) < WHOLE / 2) {
                    first
                } else {
                    second
                };
            let mut panes = side.panes();
            panes.push(pane);
            **side = Self::side_group(&panes);
            if reversed {
                side.rotate();
            }
        }
    }

    fn side_group(panes: &[Pane]) -> Self {
        // A strip works for one to three companions. Once the extra height
        // matters, split the strip into two columns of independently sized cells.
        match panes {
            [head, remaining @ ..] if remaining.len() == 4 => {
                let mut group = Self::pair(Axis::Down, Self::Leaf(*head), Self::rows(remaining));
                group.set_ratio(1, (WHOLE / 3) as u16);
                group
            }
            _ if panes.len() >= 4 => Self::rows(panes),
            _ => Self::line(Axis::Down, panes),
        }
    }

    fn line(axis: Axis, panes: &[Pane]) -> Self {
        if panes.len() == 1 {
            return Self::Leaf(panes[0]);
        }
        let mut line = Self::pair(axis, Self::Leaf(panes[0]), Self::line(axis, &panes[1..]));
        line.set_ratio(1, (WHOLE as usize / panes.len()) as u16);
        line
    }

    fn rows(panes: &[Pane]) -> Self {
        if panes.len() <= 2 {
            return Self::line(Axis::Across, panes);
        }
        let (top, bottom) = panes.split_at(panes.len().div_ceil(2));
        Self::pair(
            Axis::Down,
            Self::line(Axis::Across, top),
            Self::line(Axis::Across, bottom),
        )
    }

    pub fn grid(&mut self) {
        let title = self.title().map(str::to_owned);
        *self = Self::rows(&self.panes());
        self.set_title(title);
    }

    pub fn balance(&mut self) {
        if let Self::Branch {
            first,
            second,
            axis,
            share,
            follow,
            ..
        } = self
        {
            let a = first.tracks(*axis);
            let b = second.tracks(*axis);
            *share = if *follow {
                if first.count() > 1 || (second.count() == 1 && i32::from(*share) < WHOLE / 2) {
                    WHOLE as u16 - MAIN_SHARE
                } else {
                    MAIN_SHARE
                }
            } else {
                (WHOLE * a / (a + b)) as u16
            };
            first.balance();
            second.balance();
        }
    }

    pub fn rotate(&mut self) {
        if let Self::Branch {
            axis,
            first,
            second,
            ..
        } = self
        {
            *axis = axis.other();
            first.rotate();
            second.rotate();
        }
    }

    pub fn swap(&mut self) {
        if let Self::Branch {
            first,
            second,
            follow,
            share,
            ..
        } = self
        {
            std::mem::swap(first, second);
            if *follow {
                *share = WHOLE as u16 - *share;
            }
        }
    }
}
