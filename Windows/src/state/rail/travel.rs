//! Keyboard order is the sidebar order, including the members of folded
//! groups. A main-pane swap changes geometry only, never that order.
use super::*;
use crate::state::{canvas, Panel};
use sable_core::split::Command;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TabSlot {
    Number(u8),
    Last,
}

fn adjacent<T: Copy + Eq>(order: &[T], current: T, forward: bool) -> Option<T> {
    let pos = order.iter().position(|&value| value == current)?;
    let offset = if forward { 1 } else { order.len() - 1 };
    order.get((pos + offset) % order.len()).copied()
}

impl Rail {
    pub(super) fn at_slot(&self, slot: TabSlot) -> Option<usize> {
        match slot {
            TabSlot::Number(n) => self.order.get(usize::from(n.checked_sub(1)?)),
            TabSlot::Last => self.order.last(),
        }
        .copied()
    }

    pub(crate) fn slot_for(&self, index: usize) -> Option<TabSlot> {
        let pos = self.order.iter().position(|&i| i == index)?;
        if pos < 8 {
            Some(TabSlot::Number((pos + 1) as u8))
        } else if pos + 1 == self.order.len() {
            Some(TabSlot::Last)
        } else {
            None
        }
    }

    pub(super) fn next_pane(&self, tabs: &[Tab], current: Pane, forward: bool) -> Option<Pane> {
        let mut rows = self.rows.iter();
        rows.find(|r| matches!(r.split, Some(SplitRow::Heading { active: true, .. })))?;
        let panes: Vec<_> = rows
            .map_while(|r| match r.split {
                Some(SplitRow::Member { .. }) => Some(Pane::Tab(tabs.get(r.index)?.id)),
                Some(SplitRow::Play { .. }) => Some(Pane::Play),
                _ => None,
            })
            .collect();
        adjacent(&panes, current, forward)
    }
}

impl App {
    fn reveal_and_select(&mut self, index: usize) {
        self.expand_group(&self.tabs[index].group.clone());
        self.select(index);
    }
    pub(in crate::state) fn cycle_tab(&mut self, forward: bool) {
        if self.on_canvas() && self.panel == Panel::Page && self.stacks.count(self.current().id) > 1
        {
            self.stack_command(canvas::StackCommand::Step(self.current().id, forward));
            return;
        }
        if let Some(index) = adjacent(&self.rail().order, self.sel, forward) {
            self.reveal_and_select(index);
        }
    }
    pub(in crate::state) fn jump_to_tab(&mut self, slot: TabSlot) {
        if let Some(index) = self.rail().at_slot(slot) {
            self.reveal_and_select(index);
        }
    }

    pub(crate) fn can_cycle_panes(&self) -> bool {
        self.panel == Panel::Page
            && !self.minimized
            && self.drag.is_none()
            && self.tab_drag.is_none()
            && (self.splitting() || self.game.docked() && !self.game.hidden())
    }
    pub(in crate::state) fn cycle_pane(&mut self, from: Pane, forward: bool) {
        if !self.can_cycle_panes() || !self.splitting() {
            return;
        }
        if self.on_canvas() {
            self.travel_canvas(forward, false);
            return;
        }
        let Some(next) = self.rail().next_pane(&self.tabs, from, forward) else {
            return;
        };
        let command = match next {
            Pane::Tab(id) => Command::Focus(id),
            Pane::Play => Command::FocusPlay(self.current().id),
        };
        self.split_command(command);
        if from == Pane::Play {
            // The initiating key was delivered to the child, not this window's Action queue.
            self.store_tabs();
        }
    }
}
