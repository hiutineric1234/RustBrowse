//! The canvas is a viewport into a tab order, not another persisted split tree.
//! The browser clips each preview at the host edge. Moving the divider changes
//! the share of the two central slots without reordering or cloning a page.
use serde::{Deserialize, Serialize};

const WHOLE: i32 = 10_000;
const MIN_PANE: i32 = 156;

/// A zero value uses the adaptive default. Single and paired views can have
/// different preview widths. These are proportions, never device pixels.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sizes {
    split: u16,
    single: u16,
    paired: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Left,
    Middle,
    Right,
}

fn portion(value: u16, total: i32, fallback: i32) -> i32 {
    if !(1..WHOLE as u16).contains(&value) {
        fallback
    } else {
        ((value as i64 * total as i64 + (WHOLE / 2) as i64) / WHOLE as i64) as i32
    }
}
fn share(value: i32, total: i32) -> u16 {
    ((value as i64 * WHOLE as i64 + (total / 2) as i64) / total.max(1) as i64)
        .clamp(1, WHOLE as i64 - 1) as u16
}

impl Sizes {
    pub fn automatic(&self) -> bool {
        *self == Self::default()
    }
    pub fn reset(mut self, grip: Grip, pair: bool) -> Self {
        match grip {
            Grip::Middle => self.split = 0,
            _ if pair => self.paired = 0,
            _ => self.single = 0,
        }
        self
    }
    /// Derive the new sizes from the press origin, never the previous
    /// rounded width. Reversing a drag therefore restores the exact start.
    pub fn dragged(mut self, start: Strip, grip: Grip, dx: i32) -> Self {
        if dx == 0 {
            return self;
        }
        match grip {
            Grip::Middle if start.slots == 2 => {
                let total = start.card * 2;
                let new = start
                    .left()
                    .saturating_add(dx)
                    .clamp(MIN_PANE, total - MIN_PANE);
                self.split = if new == start.card {
                    0
                } else {
                    share(new, total)
                };
            }
            Grip::Left | Grip::Right if start.count > start.slots => {
                let value = if grip == Grip::Left {
                    start.reveal.saturating_add(dx)
                } else {
                    start.reveal.saturating_sub(dx)
                };
                let n = share(start.clamp_preview(value), start.width);
                if start.slots == 2 {
                    self.paired = n;
                } else {
                    self.single = n;
                }
            }
            _ => {}
        }
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Strip {
    pub width: i32,
    pub count: usize,
    pub slots: usize,
    pub card: i32,
    pub gap: i32,
    pub first: i32,
    reveal: i32,
    shift: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub index: usize,
    pub x: i32,
    pub width: i32,
}

impl Strip {
    pub fn new(width: i32, count: usize, pair: bool) -> Self {
        Self::sized(width, count, pair, Sizes::default())
    }
    pub fn sized(width: i32, count: usize, pair: bool, sizes: Sizes) -> Self {
        let width = width.max(1);
        let slots = if count > 1 && pair && width >= 740 {
            2
        } else {
            1
        };
        let gap = if width >= 500 { 12 } else { 6 };
        let mut s = Self {
            width,
            count,
            slots,
            gap,
            ..Default::default()
        };
        let reveal = if count <= slots {
            0
        } else if slots == 2 {
            s.clamp_preview(portion(
                sizes.paired,
                width,
                (width * 8 / 100).clamp(54, 148),
            ))
        } else {
            s.clamp_preview(portion(
                sizes.single,
                width,
                (width * 16 / 100).clamp(38, 320).min(width / 6),
            ))
        };
        // With only one spare page there must never be two copies of it.
        // Keep that page on the trailing edge instead of duplicating a renderer.
        let first = if count <= slots + 1 { 0 } else { reveal + gap };
        let end = if reveal > 0 { reveal + gap } else { 0 };
        let card = ((width - first - end - (slots as i32 - 1) * gap) / slots as i32).max(1);
        s.first = first;
        s.card = card;
        s.reveal = reveal;
        if slots == 2 {
            s.shift =
                portion(sizes.split, card * 2, card).clamp(MIN_PANE, card * 2 - MIN_PANE) - card;
        }
        s
    }
    fn clamp_preview(self, value: i32) -> i32 {
        // Even at the widest reveal the two edges of a cyclic ribbon must
        // never need the same controller twice. A short strip only has one edge.
        let slots = self.slots as i32;
        let upper = if self.count == self.slots + 1 {
            // A short ribbon still needs room to pan. Keep the last card
            // visibly cropped even after odd-pixel rounding at maximum reveal.
            (self.width - slots * self.gap) / (2 * slots + 1)
        } else {
            // The host may span at most slots+1 pitches. Reserve the pixel
            // lost when dividing an odd pair into two equal base slots.
            (self.width - (slots + 1) * (self.gap + 1)) / (2 * (slots + 1))
        }
        .max(1);
        value.clamp(24.min(upper), upper)
    }
    pub fn left(self) -> i32 {
        self.card + self.shift
    }
    pub fn preview_percent(self) -> i32 {
        (self.reveal * 100 + self.width / 2) / self.width.max(1)
    }
    pub fn divider(self, anchor: usize, x: i32) -> Option<Grip> {
        self.grip_at(anchor, x).map(|(grip, _)| grip)
    }
    /// Return the same logical left edge for painting, hints and hit tests.
    pub fn grip_at(self, anchor: usize, x: i32) -> Option<(Grip, i32)> {
        if self.count <= 1 || x < 0 || x >= self.width {
            return None;
        }
        let left = if self.count == self.slots + 1 && anchor != 0 {
            self.pitch() - self.short_travel()
        } else {
            self.first
        };
        if x >= left - self.gap && x < left {
            return Some((Grip::Left, left - self.gap));
        }
        if self.slots == 2 && (left + self.left()..left + self.left() + self.gap).contains(&x) {
            return Some((Grip::Middle, left + self.left()));
        }
        let right = left + self.slots as i32 * self.pitch() - self.gap;
        (self.count > self.slots
            && x >= right
            && x < right + self.gap
            && (self.count != self.slots + 1 || anchor == 0))
            .then_some((Grip::Right, right))
    }
    pub fn pitch(self) -> i32 {
        self.card + self.gap
    }
    pub fn short_travel(self) -> i32 {
        (self.pitch() * (self.slots as i32 + 1) - self.width - self.gap).max(0)
    }
    pub fn at(self, index: usize, by: i32) -> usize {
        if self.count == 0 {
            return 0;
        }
        (index as i64 + by as i64).rem_euclid(self.count as i64) as usize
    }
    pub fn distance(self, old: usize, new: usize) -> i32 {
        if self.count < 2 {
            return 0;
        }
        let forward = (new as i64 - old as i64).rem_euclid(self.count as i64);
        if forward * 2 > self.count as i64 {
            (forward - self.count as i64) as i32
        } else {
            forward as i32
        }
    }
    /// In a spread, moving focus between fully visible pages should not pan.
    pub fn follow(self, anchor: usize, selected: usize) -> usize {
        if self.count <= self.slots {
            return 0;
        }
        if self.count == self.slots + 1 {
            return if selected < anchor {
                0
            } else if selected >= anchor + self.slots {
                1
            } else {
                anchor
            };
        }
        let distance = self.distance(anchor, selected);
        if (0..self.slots as i32).contains(&distance) {
            anchor
        } else if distance == self.slots as i32 {
            self.at(anchor, 1)
        } else {
            selected
        }
    }
    /// Move just the inner seam. Blend its displacement between the departing
    /// and arriving pairs as a function of position, not controller identity.
    /// Re-anchoring mid-swipe then yields exactly the same rectangles, even
    /// at an odd-length wrap, and equal splits remain translation-only.
    fn seam(self, x: i32) -> i32 {
        if self.shift == 0 {
            return x;
        }
        let pitch = self.pitch();
        let distance = (x - self.first - pitch).abs();
        x + (self.shift as i64 * (pitch - distance).max(0) as i64 / pitch as i64) as i32
    }
    /// The projected list stays small even for a workspace with many tabs.
    pub fn cards(self, anchor: usize, offset: i32) -> Vec<Card> {
        let mut visible = Vec::with_capacity(self.slots + 2);
        self.visit_cards(anchor, offset, |c| visible.push(c));
        visible
    }
    /// Pointer moves are frequent. Hit-test the identical geometry without
    /// building a temporary list or walking all tabs on every mouse event.
    pub fn card_at(self, anchor: usize, offset: i32, x: i32) -> Option<Card> {
        if !(0..self.width).contains(&x) {
            return None;
        }
        let mut hit = None;
        self.visit_cards(anchor, offset, |c| {
            if (c.x..c.x + c.width).contains(&x) {
                hit = Some(c);
            }
        });
        hit
    }
    fn visit_cards(self, anchor: usize, offset: i32, mut visit: impl FnMut(Card)) {
        if self.count == 0 {
            return;
        }
        if self.count <= self.slots + 1 {
            let short = self.count > self.slots;
            let travel = if short { self.short_travel() } else { 0 };
            let scroll = if short {
                (if anchor == 0 { 0 } else { travel }) - offset
            } else {
                0
            };
            let shift =
                (self.shift as i64 * scroll.clamp(0, travel) as i64 / travel.max(1) as i64) as i32;
            let boundary = |i: usize| {
                if i == self.count && !short {
                    return self.width + self.gap;
                }
                i as i32 * self.pitch() - scroll
                    + match i {
                        1 => self.shift - shift,
                        2 => shift,
                        _ => 0,
                    }
            };
            (0..self.count)
                .map(|index| Card {
                    index,
                    x: boundary(index),
                    width: boundary(index + 1) - boundary(index) - self.gap,
                })
                .filter(|c| c.x < self.width && c.x + c.width > 0)
                .for_each(visit);
            return;
        }
        let origin = self.first + offset;
        let mut step = (-origin).div_euclid(self.pitch());
        loop {
            let base = origin + step * self.pitch();
            let x = self.seam(base);
            if x >= self.width {
                break;
            }
            let width = self.seam(base + self.pitch()) - x - self.gap;
            if x + width > 0 {
                let index = self.at(anchor, step);
                visit(Card { index, x, width });
            }
            step += 1;
        }
    }
}

pub fn decay(from: i32, elapsed_ms: u32) -> i32 {
    let t = (elapsed_ms as f64 / 240.).clamp(0., 1.);
    (from as f64 * (1. - t).powi(3)).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pan_keeps_unique_views_ordered_and_inside_a_bounded_window() {
        for width in [96, 320, 418, 739, 740, 991, 1000, 1440, 1920, 3840] {
            for count in [0, 1, 2, 3, 4, 5, 6, 9, 20, 10_000] {
                for pair in [true, false] {
                    let s = Strip::new(width, count, pair);
                    for anchor in [0, count.saturating_sub(1)] {
                        for n in -32..=32 {
                            let offset = n * s.pitch() / 32;
                            let v = s.cards(anchor, offset);
                            assert!(v.len() <= s.slots + 2, "{s:?} {offset} {v:?}");
                            for (i, c) in v.iter().enumerate() {
                                assert!(c.x < s.width && c.x + c.width > 0 && c.index < count);
                                assert_eq!(s.card_at(anchor, offset, c.x.max(0)), Some(*c));
                                assert_eq!(
                                    s.card_at(anchor, offset, (c.x + c.width).min(width) - 1),
                                    Some(*c)
                                );
                                if s.gap > 0 {
                                    assert_eq!(s.card_at(anchor, offset, c.x + c.width), None);
                                }
                                assert!(!v[..i].iter().any(|a| a.index == c.index));
                                if i > 0 {
                                    assert_eq!(v[i - 1].x + v[i - 1].width + s.gap, c.x)
                                }
                            }
                            if count > 0 && offset == 0 {
                                assert_eq!(
                                    v.iter()
                                        .filter(|c| c.x >= 0 && c.x + c.width <= width)
                                        .count(),
                                    s.slots
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn six_is_not_a_limit_and_no_pan_is_required_inside_a_pair() {
        let s = Strip::new(1024, 53, true);
        assert_eq!(s.follow(52, 0), 52);
        assert_eq!(s.follow(52, 1), 0);
        assert_eq!(s.follow(0, 52), 52);
        assert_eq!(s.distance(52, 0), 1);
        assert_eq!(s.distance(0, 52), -1);
        assert_eq!(s.at(4, -6), 51);
        assert_eq!(s.follow(1, 13), 13);
        assert_eq!(Strip::new(500, 17, true).slots, 1);
    }
    #[test]
    fn moving_forward_or_backward_conserves_every_visible_page() {
        for pair in [true, false] {
            let s = Strip::new(1360, 8, pair);
            for a in 0..8 {
                for direction in [-1, 1] {
                    let b = s.at(a, direction);
                    assert_eq!(s.cards(a, 0), s.cards(b, direction * s.pitch()));
                }
            }
        }
    }
    #[test]
    fn a_short_strip_never_loses_the_only_adjacent_page() {
        for (n, paired) in [(2, false), (3, true)] {
            let strip = Strip::new(1160, n, paired);
            assert_eq!(strip.follow(0, n - 1), 1);
            assert_eq!(strip.follow(1, 0), 0);
            let start = strip.cards(0, 0);
            let end = strip.cards(1, 0);
            assert_eq!(strip.cards(1, strip.short_travel()), start);
            assert_eq!(strip.cards(0, -strip.short_travel()), end);
            for delta in 0..=strip.short_travel() {
                let view = strip.cards(0, -delta);
                assert_eq!(view.len(), n);
                assert!(view[0].x <= 0 && view[n - 1].x + view[n - 1].width >= strip.width);
            }
        }
    }
    #[test]
    fn any_jump_or_wrap_brings_the_selected_tab_fully_inside() {
        for count in 1..=50 {
            for width in [320, 739, 740, 1199] {
                let s = Strip::new(width, count, true);
                for anchor in 0..count {
                    if count == s.slots + 1 && anchor > 1 {
                        continue;
                    }
                    for next in 0..count {
                        let left = s.follow(anchor, next);
                        assert!(s
                            .cards(left, 0)
                            .iter()
                            .any(|c| c.index == next && c.x >= 0 && c.x + c.width <= width));
                    }
                }
            }
        }
    }
    #[test]
    fn resizing_is_continuous_reversible_and_keeps_slot_preferences_separate() {
        let default = Sizes::default();
        let two = Strip::new(1182, 2, true);
        let wide = default.dragged(two, Grip::Middle, 166);
        let next = Strip::sized(1182, 2, true, wide);
        assert_eq!(next.left(), two.card + 166);
        assert_eq!(next.divider(0, next.left() + 3), Some(Grip::Middle));
        assert_eq!(next.divider(0, next.left() - 1), None);
        assert_eq!(next.divider(0, next.left() + next.gap), None);
        assert_eq!(wide.dragged(next, Grip::Middle, 0), wide);
        assert_eq!(wide.reset(Grip::Middle, true), default);
        let one = Strip::sized(1190, 9, false, wide);
        let margins = wide.dragged(one, Grip::Right, 52);
        assert_eq!(wide.dragged(one, Grip::Left, -52), margins);
        assert_eq!(
            Strip::sized(one.width, 9, false, margins).card,
            one.card + 104
        );
        assert_eq!(Strip::sized(1182, 2, true, margins), next);
        let both = Strip::sized(1190, 9, true, margins);
        let wider = margins.dragged(both, Grip::Right, -37);
        assert_eq!(Strip::sized(1190, 9, true, wider).first, both.first + 37);
        assert_eq!(wider.reset(Grip::Right, true), margins);
        assert_eq!(
            Strip::sized(670, 9, true, wider),
            Strip::sized(670, 9, false, margins)
        );
        assert_eq!(Strip::sized(1182, 2, true, wider), next);
        let untrusted: Sizes =
            serde_json::from_str(r#"{"split":65535,"single":65535,"paired":65535}"#).unwrap();
        assert_eq!(
            Strip::sized(1300, 15, true, untrusted),
            Strip::new(1300, 15, true)
        );
    }
    #[test]
    fn every_resized_divider_tracks_the_rendered_gap() {
        for count in 2..=9 {
            for width in [481, 731, 740, 841, 1225, 2000] {
                for pair in [true, false] {
                    let s = Strip::sized(
                        width,
                        count,
                        pair,
                        Sizes {
                            split: 7150,
                            single: 1230,
                            paired: 790,
                        },
                    );
                    for anchor in 0..count {
                        if count <= s.slots + 1 && anchor > count - s.slots {
                            continue;
                        }
                        let cards = s.cards(anchor, 0);
                        for pair in cards.windows(2) {
                            let x = pair[0].x + pair[0].width;
                            let want = if pair[0].x < 0 {
                                Grip::Left
                            } else if pair[1].x + pair[1].width > width {
                                Grip::Right
                            } else {
                                Grip::Middle
                            };
                            assert_eq!(s.divider(anchor, x - 1), None);
                            assert_eq!(s.divider(anchor, x), Some(want));
                            assert_eq!(s.divider(anchor, x + s.gap - 1), Some(want));
                            assert_eq!(s.divider(anchor, x + s.gap), None);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn unequal_panes_conserve_controllers_and_never_collapse_at_wrap() {
        for width in [320, 739, 740, 741, 806, 1001, 1190, 1440, 2560, 3840] {
            for count in [2, 3, 4, 5, 6, 7, 9, 10000] {
                for pair in [false, true] {
                    for ratio in [1, 2370, 5000, 6400, 9999] {
                        for edge in [1, 1130, 9999] {
                            let s = Strip::sized(
                                width,
                                count,
                                pair,
                                Sizes {
                                    split: ratio,
                                    single: edge,
                                    paired: edge,
                                },
                            );
                            let travel = if count == s.slots + 1 {
                                s.short_travel()
                            } else {
                                s.pitch()
                            };
                            let start = if count > s.slots + 1 { count - 1 } else { 0 };
                            let end = s.follow(start, s.at(start, s.slots as i32));
                            for k in 0..=32 {
                                let dx = k * travel / 32;
                                let a = s.cards(start, -dx);
                                let b = s.cards(end, travel - dx);
                                assert_eq!(a, b, "translation mismatch {s:?} dx={dx}");
                                assert!(a.len() <= s.slots + 2);
                                for (i, c) in a.iter().enumerate() {
                                    assert!(
                                        c.width >= MIN_PANE && c.x < width && c.x + c.width > 0,
                                        "{s:?} {c:?}"
                                    );
                                    assert!(
                                        !a[..i].iter().any(|other| other.index == c.index),
                                        "{s:?} {a:?}"
                                    );
                                    if i > 0 {
                                        assert_eq!(a[i - 1].x + a[i - 1].width + s.gap, c.x);
                                    }
                                }
                                if k == 0 || k == 32 {
                                    assert_eq!(
                                        a.iter()
                                            .filter(|c| c.x >= 0 && c.x + c.width <= width)
                                            .count(),
                                        s.slots,
                                        "{s:?} {a:?}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn finite_animation_settles_without_overshoot() {
        for start in [-1320, -50, 0, 11, 2450] {
            assert_eq!(decay(start, 0), start);
            for ms in 1..260 {
                assert!(decay(start, ms).abs() <= decay(start, ms - 1).abs());
            }
            assert_eq!(decay(start, 240), 0);
        }
    }
}
