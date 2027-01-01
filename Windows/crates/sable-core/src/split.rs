//! Resizable split trees. Leaf IDs are stable tab IDs at runtime, and
//! positions in the saved session on disk. No renderer is cloned or moved
//! to a different profile by a split or a divider drag.
use crate::geometry::{bx, Area};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod arrange;

pub const MAX: usize = 6;
pub const CAPTION: i32 = 31;
const GUTTER: i32 = 8;
const WHOLE: i32 = 10000;
// Leave a handle and one content pixel at the smallest normal divider stop.
// Smaller containers can still fit all six panes without overlapping.
const HANDLE: i32 = CAPTION + 1;

fn disabled(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pane {
    Tab(u64),
    Play,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Axis {
    #[default]
    Across,
    Down,
}
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Node {
    Leaf(Pane),
    Branch {
        axis: Axis,
        share: u16,
        /// Only the root may follow focus. Older session files omit this flag.
        #[serde(default, skip_serializing_if = "disabled")]
        follow: bool,
        /// Optional display name belongs to the set, not to any named tab group.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        first: Box<Node>,
        second: Box<Node>,
    },
}
pub type Layouts = BTreeMap<u32, Node>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Canvas(bool),
    Spread(bool),
    Pan(bool),
    Direction(Axis),
    Main(bool),
    Fill,
    Add(Option<u64>),
    Focus(u64),
    OpenSet(u64),
    FocusPlay(u64),
    Remove(Pane),
    Balance,
    Rotate,
    Swap,
    Grid,
    Exit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Divider {
    pub key: u8,
    pub axis: Axis,
    pub area: Area,
    bounds: Area,
    minimum: i32,
    maximum: i32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Drag {
    pub bar: Divider,
    pub offset: i32,
}
#[derive(Default, Clone, Debug)]
pub struct Plan {
    pub panes: Vec<(Pane, Area)>,
    pub dividers: Vec<Divider>,
    /// The largest physical slot, only when focus follows the selected pane.
    pub main: Option<Pane>,
}
impl Plan {
    pub fn cell(&self, pane: Pane) -> Option<Area> {
        self.panes
            .iter()
            .find_map(|(p, r)| (*p == pane).then_some(*r))
    }
    pub fn content(&self, id: u64) -> Option<Area> {
        self.cell(Pane::Tab(id)).and_then(content_area)
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<Divider> {
        self.dividers.iter().find(|d| d.area.has(x, y)).copied()
    }
}
pub fn content_area(r: Area) -> Option<Area> {
    if r.w <= 0 || r.h <= 0 {
        return None;
    }
    let caption = CAPTION.min(r.h - 1);
    Some(bx(r.x, r.y + caption, r.w, r.h - caption))
}

impl Axis {
    fn along(self, x: i32, y: i32) -> i32 {
        match self {
            Self::Across => x,
            Self::Down => y,
        }
    }
    fn length(self, r: Area) -> i32 {
        self.along(r.w, r.h)
    }
    fn start(self, r: Area) -> i32 {
        self.along(r.x, r.y)
    }
    fn slice(self, r: Area, offset: i32, len: i32) -> Area {
        match self {
            Self::Across => bx(r.x + offset, r.y, len, r.h),
            Self::Down => bx(r.x, r.y + offset, r.w, len),
        }
    }
    fn other(self) -> Self {
        match self {
            Self::Across => Self::Down,
            Self::Down => Self::Across,
        }
    }
}
impl Divider {
    pub fn grab(self, x: i32, y: i32) -> Drag {
        Drag {
            bar: self,
            offset: self.axis.along(x, y) - self.axis.start(self.area),
        }
    }
}
impl Drag {
    pub fn ratio(&self, x: i32, y: i32) -> u16 {
        let d = self.bar;
        let len = (d.axis.length(d.bounds) - d.axis.length(d.area)).max(1);
        let value =
            (d.axis.along(x, y) - d.axis.start(d.bounds) - self.offset).clamp(d.minimum, d.maximum);
        ((i64::from(value) * i64::from(WHOLE) + i64::from(len / 2)) / i64::from(len))
            .clamp(1, i64::from(WHOLE - 1)) as u16
    }
}
impl Node {
    pub fn pair(axis: Axis, a: Self, b: Self) -> Self {
        Self::Branch {
            axis,
            share: (WHOLE / 2) as u16,
            follow: false,
            title: None,
            first: Box::new(a),
            second: Box::new(b),
        }
    }
    pub fn title(&self) -> Option<&str> {
        if let Self::Branch { title, .. } = self {
            title.as_deref()
        } else {
            None
        }
    }
    pub fn set_title(&mut self, value: Option<String>) {
        if let Self::Branch { title, .. } = self {
            *title = value;
        }
    }
    pub fn count(&self) -> usize {
        match self {
            Self::Leaf(_) => 1,
            Self::Branch { first, second, .. } => first.count() + second.count(),
        }
    }
    pub fn contains(&self, p: Pane) -> bool {
        match self {
            Self::Leaf(id) => *id == p,
            Self::Branch { first, second, .. } => first.contains(p) || second.contains(p),
        }
    }
    pub fn panes(&self) -> Vec<Pane> {
        let mut v = Vec::with_capacity(MAX);
        self.visit(&mut v);
        v
    }
    fn visit(&self, out: &mut Vec<Pane>) {
        match self {
            Self::Leaf(id) => out.push(*id),
            Self::Branch { first, second, .. } => {
                first.visit(out);
                second.visit(out);
            }
        }
    }
    pub fn first_tab(&self) -> Option<u64> {
        match self {
            Self::Leaf(Pane::Tab(id)) => Some(*id),
            Self::Leaf(Pane::Play) => None,
            Self::Branch { first, second, .. } => first.first_tab().or_else(|| second.first_tab()),
        }
    }
    pub fn remap(&self, f: &dyn Fn(Pane) -> Option<Pane>) -> Option<Self> {
        match self {
            Self::Leaf(id) => f(*id).map(Self::Leaf),
            Self::Branch {
                axis,
                share,
                follow,
                title,
                first,
                second,
            } => match (first.remap(f), second.remap(f)) {
                (Some(a), Some(b)) => Some(Self::Branch {
                    axis: *axis,
                    share: (*share).clamp(1, WHOLE as u16 - 1),
                    follow: *follow,
                    title: title.clone(),
                    first: Box::new(a),
                    second: Box::new(b),
                }),
                (a, b) => {
                    let lost_first = a.is_none();
                    let mut survivor = a.or(b)?;
                    if !*follow || survivor.count() == 1 {
                        survivor.set_title(title.clone());
                        return Some(survivor);
                    }
                    // Keep the user-sized main slot when its page goes away.
                    // Fill that slot from the remaining side without moving
                    // unrelated dividers or undoing an explicit rotation.
                    let primary = Pane::Tab(survivor.first_tab()?);
                    let others = survivor.remap(&|p| (p != primary).then_some(p))?;
                    let mut first = Self::Leaf(primary);
                    let mut second = others;
                    if !lost_first {
                        std::mem::swap(&mut first, &mut second);
                    }
                    Some(Self::Branch {
                        axis: *axis,
                        share: (*share).clamp(1, WHOLE as u16 - 1),
                        follow: true,
                        title: title.clone(),
                        first: Box::new(first),
                        second: Box::new(second),
                    })
                }
            },
        }
    }
    pub fn split(&mut self, at: Pane, next: Pane, axis: Axis) -> bool {
        if self.count() >= MAX || self.contains(next) || !self.contains(at) {
            return false;
        }
        if self.follows_focus() {
            self.add_side(next);
            return true;
        }
        let Some(leaf) = self.leaf(at) else {
            return false;
        };
        *leaf = Self::pair(axis, Self::Leaf(at), Self::Leaf(next));
        true
    }
    fn leaf(&mut self, id: Pane) -> Option<&mut Self> {
        match self {
            Self::Leaf(p) if *p == id => Some(self),
            Self::Leaf(_) => None,
            Self::Branch { first, second, .. } => first.leaf(id).or_else(|| second.leaf(id)),
        }
    }
    pub fn replace(&mut self, old: u64, new: u64) {
        if self.contains(Pane::Tab(new)) {
            return;
        }
        if let Some(leaf) = self.leaf(Pane::Tab(old)) {
            *leaf = Self::Leaf(Pane::Tab(new));
        }
    }
    pub fn set_ratio(&mut self, key: u8, ratio: u16) {
        self.update(1, key, ratio);
    }
    fn update(&mut self, here: u8, key: u8, ratio: u16) {
        if let Self::Branch {
            first,
            second,
            share,
            ..
        } = self
        {
            if here == key {
                *share = ratio.clamp(1, WHOLE as u16 - 1);
            } else {
                first.update(here * 2, key, ratio);
                second.update(here * 2 + 1, key, ratio);
            }
        }
    }
    // Number of leaves that can lie in series along this axis. Each series
    // needs one fewer divider than it has leaves.
    fn tracks(&self, direction: Axis) -> i32 {
        match self {
            Self::Leaf(_) => 1,
            Self::Branch {
                axis,
                first,
                second,
                ..
            } => {
                let a = first.tracks(direction);
                let b = second.tracks(direction);
                if *axis == direction {
                    a + b
                } else {
                    a.max(b)
                }
            }
        }
    }

    pub fn plan(&self, bounds: Area) -> Plan {
        let mut out = Plan::default();
        let follow = self.follows_focus();
        self.place(bounds, 1, follow && bounds.h > bounds.w, &mut out);
        if follow {
            // Manual dragging can change which slot is largest. Respect the
            // measured areas, including after rotation and in tall windows.
            out.main = out
                .panes
                .iter()
                .rev()
                .max_by_key(|(_, r)| i64::from(r.w) * i64::from(r.h))
                .map(|(pane, _)| *pane);
        }
        out
    }

    fn place(&self, r: Area, key: u8, transpose: bool, out: &mut Plan) {
        match self {
            Self::Leaf(id) => out.panes.push((*id, r)),
            Self::Branch {
                axis,
                share,
                first,
                second,
                ..
            } => {
                let a = first.tracks(*axis);
                let b = second.tracks(*axis);
                let tracks = a + b;
                let axis = if transpose { axis.other() } else { *axis };
                let total = axis.length(r).max(0);
                let gap = GUTTER.min(((total - tracks) / (tracks - 1)).max(0));
                let len = total - gap;
                let available = total - (tracks - 1) * gap;
                let floor = (available / tracks).min(HANDLE);
                let minimum = floor * a + (a - 1) * gap;
                let maximum = len - floor * b - (b - 1) * gap;
                let requested =
                    (i64::from(len) * i64::from(*share) + i64::from(WHOLE / 2)) / i64::from(WHOLE);
                let extent = (requested as i32).clamp(minimum, maximum);
                out.dividers.push(Divider {
                    key,
                    axis,
                    area: axis.slice(r, extent, gap),
                    bounds: r,
                    minimum,
                    maximum,
                });
                first.place(axis.slice(r, 0, extent), key * 2, transpose, out);
                second.place(
                    axis.slice(r, extent + gap, len - extent),
                    key * 2 + 1,
                    transpose,
                    out,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pane::Tab;
    fn four() -> Node {
        let mut tree = Node::Leaf(Tab(1));
        assert!(tree.split(Tab(1), Tab(2), Axis::Across));
        assert!(tree.split(Tab(1), Tab(3), Axis::Down));
        assert!(tree.split(Tab(2), Tab(4), Axis::Down));
        tree
    }
    fn check(tree: &Node, r: Area) {
        let plan = tree.plan(r);
        let mut total = 0;
        for (i, (_, pane)) in plan.panes.iter().enumerate() {
            assert!(
                pane.x >= r.x
                    && pane.y >= r.y
                    && pane.w > 0
                    && pane.h > CAPTION
                    && pane.x + pane.w <= r.x + r.w
                    && pane.y + pane.h <= r.y + r.h
            );
            for (_, other) in &plan.panes[..i] {
                assert!(
                    pane.x + pane.w <= other.x
                        || other.x + other.w <= pane.x
                        || pane.y + pane.h <= other.y
                        || other.y + other.h <= pane.y
                );
            }
            total += pane.w * pane.h;
        }
        assert_eq!(
            total
                + plan
                    .dividers
                    .iter()
                    .map(|d| d.area.w * d.area.h)
                    .sum::<i32>(),
            r.w * r.h
        );
    }
    #[test]
    fn nested_drag_keeps_other_panes_fixed_and_fills_every_pixel() {
        let mut tree = four();
        let bounds = bx(56, 99, 1217, 692);
        assert!(!tree.split(Tab(4), Tab(1), Axis::Across));
        let before = tree.plan(bounds);
        let d = before.dividers[1];
        let drag = d.grab(d.area.mid(), d.area.cy());
        tree.set_ratio(d.key, drag.ratio(100, 260));
        let after = tree.plan(bounds);
        assert_ne!(before.cell(Tab(1)), after.cell(Tab(1)));
        assert_eq!(before.cell(Tab(2)), after.cell(Tab(2)));
        for _ in 0..2 {
            for n in [1, 5000, 9999] {
                for key in 1..=7 {
                    tree.set_ratio(key, n);
                }
                for (w, h) in [(652, 418), (881, 552), (1893, 883), (3440, 1440)] {
                    check(&tree, bx(0, 0, w, h));
                }
            }
            tree.rotate();
        }
        tree.grid();
        tree.swap();
        tree.balance();
        check(&tree, bounds);
    }
    #[test]
    fn split_remapping_collapses_missing_leaves_and_rejects_duplicates() {
        let mut tree = four().remap(&|p| (p != Tab(3)).then_some(p)).unwrap();
        assert_eq!(tree.count(), 3);
        assert!(!tree.split(Tab(1), Tab(2), Axis::Down));
        assert!(tree.split(Tab(1), Pane::Play, Axis::Down));
        let copy = tree
            .remap(&|p| match p {
                Pane::Play => None,
                Tab(i) => Some(Tab(i + 10)),
            })
            .unwrap();
        assert_eq!(copy.panes(), [Tab(11), Tab(12), Tab(14)]);
        assert_eq!(
            serde_json::from_slice::<Node>(&serde_json::to_vec(&copy).unwrap()).unwrap(),
            copy
        );
    }
}
