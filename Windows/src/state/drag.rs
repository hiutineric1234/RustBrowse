//! One gesture recogniser for the fixed rail and its compact hover window.
//! Geometry is in client DIPs. Only a completed drop mutates tab order.
use super::{
    rail::{Destination, Rail, Reorder, Source, SplitRow},
    *,
};
use session::DEFAULT;

pub const FIRST: i32 = 86;
pub const ROW_HEIGHT: i32 = 38;
pub const STEP: i32 = ROW_HEIGHT + 3;
pub const FOOTER: i32 = 126;
const EDGE: i32 = 14;
const SCROLL_MS: u32 = 140;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub destination: Destination,
    /// Visible insertion gap or a highlighted group header.
    pub gap: Option<usize>,
    pub color: Option<u8>,
    pub label: String,
}
pub struct RailDrag {
    owner: HWND,
    area: Area,
    space: u32,
    source: Source,
    start: (i32, i32),
    point: (i32, i32),
    threshold: (i32, i32),
    active: bool,
    edge: isize,
    next_scroll: Instant,
    pub preview: Option<Preview>,
}
impl RailDrag {
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn whole(&self) -> bool {
        matches!(self.source, Source::Group(_))
    }
    fn update(&mut self, app: &App) {
        let (x, y) = self.point;
        self.edge = 0;
        self.preview = None;
        if !self.area.has(x, y) {
            return;
        }
        let offset = y - self.area.y;
        let slots = app.rail_slots();
        let rail = app.rail();
        let end = FIRST + STEP * slots as i32;
        if (FIRST..FIRST + EDGE).contains(&offset) && app.first > 0 {
            self.edge = -1;
        } else if (end - EDGE..end + EDGE).contains(&offset) && app.first + slots < rail.rows.len()
        {
            self.edge = 1;
        }
        if offset >= 54 && offset < self.area.h - FOOTER + 4 {
            self.preview = preview(&rail, &app.tabs, &self.source, app.first, slots, offset);
        }
    }
}
fn source(action: Option<&Action>) -> Option<Source> {
    match action? {
        Action::Select(id) => Some(Source::Tab(*id)),
        Action::Organize(Organize::ToggleGroup(g)) => Some(Source::Group(g.clone())),
        _ => None,
    }
}

fn preview(
    rail: &Rail,
    tabs: &[Tab],
    source: &Source,
    first: usize,
    slots: usize,
    y: i32,
) -> Option<Preview> {
    let whole = matches!(source, Source::Group(_));
    let at = (y >= FIRST - 2).then(|| (y - FIRST + 2) as usize / STEP as usize);
    let Some((row, entry)) = at
        .filter(|&i| i < slots)
        .and_then(|i| Some((i, rail.rows.get(first + i)?)))
    else {
        if (whole && at.is_none()) || (at.is_some() && first + slots < rail.rows.len()) {
            // Below a scrolled viewport there are still undisplayed rows.
            // Wait for edge scrolling instead of jumping to the end.
            return None;
        }
        return Some(Preview {
            destination: Destination::Append(DEFAULT.into()),
            gap: at.map(|_| rail.rows.len().saturating_sub(first).min(slots)),
            color: None,
            label: if whole {
                "Move group to end"
            } else {
                "Move out of group"
            }
            .into(),
        });
    };
    let t = &tabs[entry.index];
    let name = &t.group;
    let dy = y - FIRST - row as i32 * STEP;
    if let Some(part) = entry.split {
        let Source::Tab(source_id) = source else {
            return None;
        };
        let from = tabs.iter().find(|t| t.id == *source_id)?;
        if from.parked.is_some() || from.held_for_game {
            return None;
        }
        let start = rail.rows[..=first + row]
            .iter()
            .rposition(|r| matches!(r.split, Some(SplitRow::Heading { .. })))?;
        let SplitRow::Heading { count, .. } = rail.rows[start].split? else {
            return None;
        };
        let same = rail.rows[start + 1..]
            .iter()
            .take_while(|r| {
                matches!(
                    r.split,
                    Some(SplitRow::Member { .. } | SplitRow::Play { .. })
                )
            })
            .any(|r| {
                matches!(r.split, Some(SplitRow::Member { .. })) && tabs[r.index].id == *source_id
            });
        let after = match part {
            SplitRow::Member { .. } if t.id != *source_id => Some(dy >= ROW_HEIGHT / 2),
            SplitRow::Heading { .. } => None,
            _ => return None,
        };
        if !same && count >= split::MAX {
            return None;
        }
        return Some(Preview {
            destination: Destination::Split { id: t.id, after },
            gap: after.map(|behind| row + usize::from(behind)),
            color: None,
            label: if same {
                "Reorder split".into()
            } else {
                "Add to split".into()
            },
        });
    }
    if !whole && entry.header.is_some() {
        if dy < 6 {
            return Some(Preview {
                destination: Destination::BeforeGroup(name.clone()),
                gap: Some(row),
                color: None,
                label: "Move out of group".into(),
            });
        }
        return Some(Preview {
            destination: Destination::Append(name.clone()),
            gap: None,
            color: entry.color,
            label: format!("Add to {name}"),
        });
    }
    if matches!(source,Source::Tab(id) if *id == t.id)
        || matches!(source,Source::Group(g) if g == name)
    {
        return None;
    }
    let mut after = dy >= ROW_HEIGHT / 2;
    let mut gap = row + usize::from(after);
    if whole && name != DEFAULT {
        let start = rail
            .rows
            .iter()
            .position(|r| r.split.is_none() && tabs[r.index].group == *name)?;
        let end = rail
            .rows
            .iter()
            .rposition(|r| r.split.is_none() && tabs[r.index].group == *name)?
            + 1;
        after = (first + row) * 2 + usize::from(after) >= start + end;
        gap = (if after { end } else { start })
            .saturating_sub(first)
            .min(slots);
    }
    // Pinning wins over arbitrary placement. Match the insertion marker
    // to the pin boundary so it describes the order after the next paint.
    let pinned = match source {
        Source::Group(_) => false,
        Source::Tab(id) => tabs.iter().find(|t| t.id == *id)?.pinned,
    };
    let pin_boundary = (!whole || name == DEFAULT) && t.pinned != pinned;
    if pin_boundary {
        let boundary = if t.pinned {
            rail.rows.iter().rposition(|r| {
                r.split.is_none()
                    && r.header.is_none()
                    && tabs[r.index].group == *name
                    && tabs[r.index].pinned
            })? + 1
        } else {
            rail.rows.iter().position(|r| {
                r.split.is_none()
                    && r.header.is_none()
                    && tabs[r.index].group == *name
                    && !tabs[r.index].pinned
            })?
        };
        gap = boundary.saturating_sub(first).min(slots);
    }
    Some(Preview {
        destination: Destination::Near { id: t.id, after },
        gap: Some(gap),
        color: if whole { None } else { entry.color },
        label: if pin_boundary {
            "Pinned tabs stay first".into()
        } else if whole {
            "Move group".into()
        } else if name == DEFAULT {
            "Ungrouped tabs".into()
        } else {
            format!("Move to {name}")
        },
    })
}

impl App {
    pub fn cancel_rail_drag(&mut self) {
        if let Some(drag) = self.tab_drag.take() {
            unsafe {
                if GetCapture() == drag.owner {
                    let _ = ReleaseCapture();
                }
            }
            self.hover = None;
            self.pressed = None;
            self.refresh();
            self.schedule();
        }
    }
    pub(super) fn scroll_delay(&self, now: Instant) -> Option<u32> {
        self.tab_drag.as_ref().filter(|d| d.edge != 0).map(|d| {
            d.next_scroll
                .saturating_duration_since(now)
                .as_millis()
                .max(1) as u32
        })
    }
    pub(super) fn update_rail_drag(&mut self, now: Instant) {
        if let Some(mut d) = self.tab_drag.take() {
            if d.edge != 0 && now >= d.next_scroll {
                self.manual_scroll = true;
                self.first = self
                    .first
                    .saturating_add_signed(d.edge)
                    .min(self.rail().rows.len().saturating_sub(self.rail_slots()));
                d.next_scroll = now + Duration::from_millis(SCROLL_MS as u64);
                d.update(self);
                self.refresh();
            }
            self.tab_drag = Some(d);
        }
    }
    pub fn rail_input(
        &mut self,
        owner: HWND,
        msg: u32,
        point: (i32, i32),
        area: Area,
        hit: Option<&Action>,
    ) -> bool {
        let (x, y) = point;
        if let Some(mut d) = self.tab_drag.take() {
            if d.owner != owner {
                self.tab_drag = Some(d);
                return false;
            }
            if matches!(msg, WM_CANCELMODE | WM_CAPTURECHANGED)
                || d.space != self.current().space
                || area != d.area
                || self.panel != Panel::Page
            {
                self.tab_drag = Some(d);
                self.cancel_rail_drag();
                return true;
            }
            let previous_edge = d.edge;
            if matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP) {
                let was_active = d.active;
                d.point = point;
                if (x - d.start.0).abs() >= d.threshold.0 || (y - d.start.1).abs() >= d.threshold.1
                {
                    d.active = true;
                }
                if d.active {
                    let old = d.preview.take();
                    let edge = d.edge;
                    d.update(self);
                    if edge != d.edge {
                        d.next_scroll = Instant::now() + Duration::from_millis(SCROLL_MS as u64);
                    }
                    if !was_active || old != d.preview {
                        self.refresh();
                    }
                    unsafe {
                        SetCursor(
                            LoadCursorW(
                                None,
                                if d.preview.is_some() {
                                    IDC_SIZEALL
                                } else {
                                    IDC_NO
                                },
                            )
                            .ok(),
                        );
                    }
                }
            }
            if msg == WM_LBUTTONUP {
                let action = if d.active {
                    d.preview.take().map(|p| {
                        Action::Organize(Organize::Reorder(Reorder {
                            space: d.space,
                            source: d.source.clone(),
                            destination: p.destination,
                        }))
                    })
                } else if source(hit).as_ref() == Some(&d.source) {
                    hit.cloned()
                } else {
                    None
                };
                self.tab_drag = Some(d);
                self.cancel_rail_drag();
                if let Some(action) = action {
                    post(self.hwnd, Event::Action(action));
                }
                if owner != self.hwnd && !area.has(x, y) {
                    post(self.hwnd, Event::RailPeek(false));
                }
            } else {
                let edge_changed = previous_edge != d.edge;
                self.tab_drag = Some(d);
                if edge_changed {
                    self.schedule();
                }
            }
            return true;
        }
        if self.player.is_some() || self.drag.is_some() || !area.has(x, y) {
            return false;
        }
        if matches!(msg, WM_RBUTTONUP | WM_MBUTTONUP) {
            let action = match hit {
                Some(
                    Action::Select(id) | Action::Close(id) | Action::Organize(Organize::Tab(id)),
                ) if msg == WM_MBUTTONUP => Action::Close(*id),
                _ if self.private || msg != WM_RBUTTONUP => return false,
                Some(
                    Action::Select(id) | Action::Close(id) | Action::Organize(Organize::Tab(id)),
                ) => Action::Organize(Organize::Tab(*id)),
                Some(Action::Organize(Organize::ToggleGroup(g))) => {
                    Action::Organize(Organize::EditGroup(g.clone()))
                }
                _ => return false,
            };
            post(self.hwnd, Event::Action(action));
            return true;
        }
        if self.panel != Panel::Page || self.private || msg != WM_LBUTTONDOWN {
            return false;
        }
        let Some(source) = source(hit) else {
            return false;
        };
        unsafe {
            let _ = SetCapture(owner);
            if GetCapture() != owner {
                return false;
            }
            let threshold = (
                GetSystemMetricsForDpi(SM_CXDRAG, 96).max(1),
                GetSystemMetricsForDpi(SM_CYDRAG, 96).max(1),
            );
            self.tab_drag = Some(RailDrag {
                owner,
                area,
                space: self.current().space,
                source,
                start: point,
                point,
                threshold,
                active: false,
                edge: 0,
                next_scroll: Instant::now(),
                preview: None,
            });
        }
        self.pressed = None;
        true
    }
}
