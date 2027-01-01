//! Commands for the title strip of one Canvas pane. Every operation
//! revalidates pane, space and tab IDs at dispatch, after the pointer event.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropTarget {
    Pane { face: u64, before: Option<u64> },
    New,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StackCommand {
    Tab(u64, u64),
    Add(u64),
    Step(u64, bool),
    Detach(u64),
    Move(u64, u64, DropTarget),
    Reorder(u64, Option<u64>),
}

impl App {
    pub(crate) fn canvas_tab_index(&self, id: u64) -> Option<usize> {
        let space = self.current().space;
        self.tabs
            .iter()
            .position(|t| t.id == id && t.space == space && !t.held_for_game && t.parked.is_none())
    }
    pub(crate) fn pane_tabs(&self, face: u64) -> Vec<u64> {
        let Some(group) = self.stacks.group(face) else {
            return vec![face];
        };
        let available: std::collections::HashSet<_> = self
            .tabs
            .iter()
            .filter(|t| t.space == group.space && !t.held_for_game && t.parked.is_none())
            .map(|t| t.id)
            .collect();
        group
            .tabs
            .iter()
            .copied()
            .filter(|id| available.contains(id))
            .collect()
    }

    pub(in crate::state) fn insert_stack_tab(
        &mut self,
        parent: u64,
        tab: Tab,
        child: bool,
    ) -> usize {
        let at = self.stacks.after(&self.tabs, parent);
        self.stacks.attach(tab.space, parent, tab.id, child);
        self.tabs.insert(at, tab);
        if self.sel >= at {
            self.sel += 1;
        }
        at
    }

    /// Native Chromium session history always wins. Only the boundary of a
    /// child window can cross to its opener. This is a selection, not a
    /// navigation, so the other WebView and its scroll position stay alive.
    pub(in crate::state) fn stack_history(&mut self, forward: bool) -> bool {
        if !self.on_canvas() || self.panel != Panel::Page {
            return false;
        }
        let tab = self.current();
        let from = tab.id;
        let target = if forward {
            self.stacks.continuation(from)
        } else {
            self.stacks.parent(from)
        };
        let Some(id) = target else {
            return false;
        };
        if tab.page.as_ref().is_some_and(|p| {
            if forward {
                p.can_go_forward()
            } else {
                p.can_go_back()
            }
        }) {
            return false;
        }
        let Some(i) = self.canvas_tab_index(id) else {
            return false;
        };
        if forward {
            self.stacks.clear_forward(from);
        } else {
            self.stacks.remember_forward(id, from);
        }
        self.select(i);
        self.store_tabs();
        true
    }

    pub(in crate::state) fn stack_command(&mut self, cmd: StackCommand) {
        if !self.on_canvas() || self.panel != Panel::Page || self.minimized {
            return;
        }
        let face = match cmd {
            StackCommand::Tab(f, _)
            | StackCommand::Step(f, _)
            | StackCommand::Add(f)
            | StackCommand::Detach(f)
            | StackCommand::Move(f, ..) => f,
            StackCommand::Reorder(id, before) => return self.reorder_pane(id, before),
        };
        if !self.canvas.ids.contains(&face) || self.canvas_tab_index(face).is_none() {
            return;
        }
        let current = self.current().id;
        // The first click on an inactive pane only gives that pane focus.
        if current != face {
            return;
        }
        match cmd {
            StackCommand::Reorder(..) => {}
            StackCommand::Tab(_, id) => {
                if self.stacks.same(face, id) {
                    if let Some(i) = self.canvas_tab_index(id) {
                        self.select(i);
                    }
                }
            }
            StackCommand::Add(_) => {
                let tab = Tab {
                    space: self.current().space,
                    group: self.current().group.clone(),
                    return_to: Some(face),
                    ..Tab::home()
                };
                let i = self.insert_stack_tab(face, tab, false);
                self.select(i);
            }
            StackCommand::Step(_, forward) => {
                let ids = self.pane_tabs(face);
                if let Some(at) = ids.iter().position(|&id| id == face) {
                    let next = (if forward { at + 1 } else { at + ids.len() - 1 }) % ids.len();
                    if let Some(i) = self.canvas_tab_index(ids[next]) {
                        self.select(i);
                    }
                }
            }
            StackCommand::Detach(id) => self.move_canvas_tab(face, id, DropTarget::New),
            StackCommand::Move(_, id, target) => self.move_canvas_tab(face, id, target),
        }
    }
    fn move_canvas_tab(&mut self, face: u64, id: u64, target: DropTarget) {
        if !self.stacks.same(face, id) {
            return;
        }
        let Some(old) = self.canvas_tab_index(id) else {
            return;
        };
        let space = self.current().space;
        let (dest, before) = match target {
            DropTarget::New => {
                if self.pane_tabs(face).len() < 2 {
                    return;
                }
                (None, None)
            }
            DropTarget::Pane { face: to, before } => {
                if !self.canvas.ids.contains(&to)
                    || self.canvas_tab_index(to).is_none()
                    || before.is_some_and(|b| {
                        !self.stacks.same(b, to) || self.canvas_tab_index(b).is_none()
                    })
                {
                    return;
                }
                if face == to {
                    self.stacks.place_before(id, before);
                    self.select(old);
                    return;
                }
                (Some(to), before)
            }
        };

        // Keep the old pane in place and insert a detached pane beside it.
        // Moving a tab moves the Rust owner, never destroys its controller.
        let insert = self.stacks.after(&self.tabs, dest.unwrap_or(face));
        let old_selection = self.current().id;
        let tab = self.tabs.remove(old);
        let new = insert - usize::from(old < insert);
        self.tabs.insert(new, tab);
        self.sel = self
            .tabs
            .iter()
            .position(|t| t.id == old_selection)
            .unwrap_or(new);
        let neighbour = self.stacks.unlink(id);
        if let Some(to) = dest {
            self.stacks.attach(space, to, id, false);
            self.stacks.place_before(id, before);
        } else if self.w >= 740 {
            self.canvas.pair = true;
            if let Some(v) = self.canvas_views.get_mut(&space) {
                v.pair = true;
                v.left = neighbour;
            }
        }
        self.select(new);
    }
}

#[derive(Clone, Copy)]
pub(super) struct TabPress {
    face: u64,
    id: u64,
    x: i32,
    y: i32,
    moved: bool,
    target: Option<DropTarget>,
}

// Dropping onto the middle of a name should occupy its slot from either
// direction. The outer quarters still allow precise insertion in a gap.
pub(super) fn drop_after(offset: i32, width: i32, moving_right: bool) -> bool {
    if moving_right {
        offset * 4 > width
    } else {
        offset * 4 > width * 3
    }
}

impl Ribbon {
    pub(crate) fn pressing_tab(&self) -> bool {
        self.tab_press.is_some() || self.dock.is_some()
    }
    pub(crate) fn tab_drop(&self) -> Option<(u64, Option<DropTarget>)> {
        self.tab_press.filter(|p| p.moved).map(|p| (p.id, p.target))
    }
}

impl App {
    pub(super) fn canvas_pane_at(&self, x: i32) -> Option<u64> {
        let r = &self.canvas;
        r.strip
            .card_at(r.anchor, r.offset, x)
            .and_then(|c| r.ids.get(c.index).copied())
    }
    fn stack_drop_at(
        &self,
        p: TabPress,
        x: i32,
        y: i32,
        hit: Option<&Action>,
    ) -> Option<DropTarget> {
        if !(0..self.w).contains(&x) || !(self.header()..self.h).contains(&y) {
            return None;
        }
        let can_detach = self.stacks.count(p.face) > 1;
        if y >= self.h - DOCK {
            return match hit {
                Some(Action::Split(C::Focus(face))) if *face != p.face => Some(DropTarget::Pane {
                    face: *face,
                    before: None,
                }),
                Some(Action::New) if can_detach => Some(DropTarget::New),
                _ => None,
            };
        }
        let face = self.canvas_pane_at(x)?;
        if face != p.face {
            return Some(DropTarget::Pane { face, before: None });
        }
        if !can_detach {
            return None;
        }
        if y >= self.header() + split::CAPTION {
            return (y >= self.header() + split::CAPTION + 16).then_some(DropTarget::New);
        }
        // Find the insertion edge independently of the close button hit box.
        let mut last = None;
        for (r, action) in &self.hits {
            if let Action::Stack(StackCommand::Tab(f, id)) = action {
                if *f != face || *id == p.id {
                    continue;
                }
                if !drop_after(x - r.x, r.w, r.x > p.x) {
                    return Some(DropTarget::Pane {
                        face,
                        before: Some(*id),
                    });
                }
                last = Some(*id);
            }
        }
        let id = last?;
        let before = {
            let members = self.pane_tabs(face);
            let mut rest = members
                .into_iter()
                .filter(|&i| i != p.id)
                .skip_while(|&i| i != id);
            rest.nth(1)
        };
        Some(DropTarget::Pane { face, before })
    }

    pub(super) fn stack_input(&mut self, msg: u32, x: i32, y: i32, hit: Option<&Action>) -> bool {
        if let Some(mut p) = self.canvas.tab_press {
            if !matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP) {
                return true;
            }
            let moved = p.moved || (x - p.x).abs().max((y - p.y).abs()) >= 7;
            let target = if moved {
                self.stack_drop_at(p, x, y, hit)
            } else {
                None
            };
            if msg == WM_MOUSEMOVE {
                let change = p.target != target || moved != p.moved;
                p.target = target;
                p.moved = moved;
                self.canvas.tab_press = Some(p);
                let cursor = if !moved {
                    IDC_HAND
                } else if target.is_some() {
                    IDC_SIZEALL
                } else {
                    IDC_NO
                };
                unsafe {
                    let _ = SetCursor(LoadCursorW(None, cursor).ok());
                }
                if change {
                    self.refresh_chrome();
                }
            } else {
                self.canvas.release(self.hwnd);
                self.hover = None;
                self.pressed = None;
                self.refresh_chrome();
                let cmd = StackCommand::Tab(p.face, p.id);
                if let Some(to) = target {
                    post(
                        self.hwnd,
                        Event::Action(Action::Stack(StackCommand::Move(p.face, p.id, to))),
                    );
                } else if !moved && hit == Some(&Action::Stack(cmd)) {
                    post(self.hwnd, Event::Action(Action::Stack(cmd)));
                }
            }
            return true;
        }
        let Some(Action::Stack(StackCommand::Tab(face, id))) = hit else {
            return false;
        };
        if msg == WM_MBUTTONUP && *face == self.current().id && self.stacks.same(*face, *id) {
            post(self.hwnd, Event::Action(Action::Close(*id)));
            return true;
        }
        if msg != WM_LBUTTONDOWN || self.canvas.moving() || *face != self.current().id {
            return false;
        }
        self.hints.hide();
        self.pressed = None;
        self.canvas.tab_press = Some(TabPress {
            face: *face,
            id: *id,
            x,
            y,
            moved: false,
            target: None,
        });
        unsafe {
            let _ = SetCapture(self.hwnd);
        }
        true
    }
}
