//! The RichEdit child, toolbar drawings and mouse targets share this geometry.
//! Never measure a changing URL, title or network status to place the editor.
use super::{bx, App, Area, HEADER};
use crate::tools::Tool;
mod dock;
pub(crate) use dock::DockBar;

const STEP: i32 = 35;
const EDGE: i32 = 8;
const GAP: i32 = 5;
const MIN_FIELD: i32 = 160;
const PRIVATE: &[Tool] = &[Tool::Music, Tool::Volume, Tool::Incognito];

pub(crate) struct Bar {
    pub brand: Area,
    pub rail: Area,
    pub search: Area,
    pub navigation: [Area; 4],
    pub address: Area,
    pub full: Option<Area>,
    pub bookmark: Option<Area>,
    pub library: Option<Area>,
    pub pins: Vec<(Tool, Area)>,
    pub menu: Area,
}

fn button(x: i32, width: i32) -> Area {
    bx(x, (HEADER - 36) / 2, width - 1, 36)
}

fn label_width(tool: &Tool, large: bool) -> i32 {
    // Fixed slots keep controls still while Auto selects a different engine.
    // Text in an extension slot may be arbitrarily long. Its full name is
    // still available through the native tooltip and the extensions menu.
    let width = match tool {
        Tool::Play | Tool::Sync | Tool::Oled | Tool::Compact => 74,
        Tool::Engines => 119,
        Tool::Volume | Tool::Music | Tool::Reopen => 96,
        Tool::Bitwarden | Tool::Folder | Tool::Incognito => 114,
        _ => 132,
    };
    width + if large { 10 } else { 0 }
}

impl Bar {
    pub fn for_app(app: &App) -> Self {
        Self::new(
            app.w,
            app.private,
            app.prefs.tool_names,
            app.prefs.large_text,
            &app.prefs.pinned,
        )
    }
    fn new(w: i32, private: bool, names: bool, large: bool, pins: &[Tool]) -> Self {
        let pins = if private { PRIVATE } else { pins };
        let brand_width = if private {
            121
        } else if names && w >= 1030 {
            116
        } else {
            46
        };
        let brand = button(EDGE, brand_width);
        let first = EDGE + brand_width;
        let rail = button(first, STEP);
        let search = button(first + STEP, STEP);
        let navigation = std::array::from_fn(|n| button(first + (2 + n as i32) * STEP + GAP, STEP));
        let left = first + 6 * STEP + 2 * GAP;
        let menu = button(w - EDGE - STEP, STEP);
        let mut right = menu.x;
        let wide = w >= 900;
        let count = i32::from(!private) + i32::from(wide) + i32::from(wide && !private);
        let room = right - left - GAP * 2 - count * STEP;
        let capacity = ((room - MIN_FIELD) / STEP).max(0) as usize;
        // As the window narrows, labels yield first. On overflow the newest
        // pins remain visible and all commands stay in their menu categories.
        let visible = &pins[pins.len().saturating_sub(capacity)..];
        let mut widths = vec![STEP; visible.len()];
        let mut available = room - visible.len() as i32 * STEP;
        if names {
            // Prefer seeing both Play and the current tab's engine on a laptop.
            // Secondary labels only use spare space beyond the wider field.
            for (primary, percent) in [(true, 30), (false, 36)] {
                let reserve = (w * percent / 100).clamp(MIN_FIELD, 630);
                for (tool, width) in visible.iter().zip(&mut widths) {
                    if matches!(tool, Tool::Play | Tool::Engines | Tool::Incognito) != primary {
                        continue;
                    }
                    let extra = label_width(tool, large) - STEP;
                    if available - extra >= reserve {
                        available -= extra;
                        *width += extra;
                    }
                }
            }
        }
        let mut slots = Vec::with_capacity(visible.len());
        for (tool, width) in visible.iter().zip(widths).rev() {
            right -= width;
            slots.push((tool.clone(), button(right, width)));
        }
        right -= GAP;
        let mut take = |show: bool| {
            show.then(|| {
                right -= STEP;
                button(right, STEP)
            })
        };
        let library = take(wide && !private);
        let full = take(wide);
        let bookmark = take(!private);
        let address = bx(left, (HEADER - 36) / 2, right - left - GAP, 36);
        Self {
            brand,
            rail,
            search,
            navigation,
            address,
            full,
            bookmark,
            library,
            pins: slots,
            menu,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_pins_remain_named_before_secondary_controls_expand() {
        let pins = Tool::defaults();
        for large in [false, true] {
            let b = Bar::new(1174, false, true, large, &pins);
            for tool in [Tool::Play, Tool::Engines] {
                assert!(b
                    .pins
                    .iter()
                    .any(|(t, r)| t == &tool && r.w == label_width(t, large) - 1));
            }
            assert!(b.address.w >= 1174 * 30 / 100);
            let icons = Bar::new(1174, false, false, large, &pins);
            assert!(icons.pins.iter().all(|(_, r)| r.w == STEP - 1));
            assert!(icons.address.w > b.address.w);
        }
    }

    #[test]
    fn navigation_pins_and_editor_fit_one_row_at_all_window_sizes() {
        let many = crate::commands::COMMANDS
            .iter()
            .map(|c| c.tool.clone())
            .collect::<Vec<_>>();
        for pins in [Vec::new(), Tool::defaults(), many] {
            for private in [true, false] {
                for labels in [true, false] {
                    for large in [true, false] {
                        for w in (700..=2600).step_by(3) {
                            let b = Bar::new(w, private, labels, large, &pins);
                            let mut all = vec![b.brand, b.rail, b.search, b.address, b.menu];
                            all.extend(b.navigation);
                            all.extend(b.full);
                            all.extend(b.bookmark);
                            all.extend(b.library);
                            all.extend(b.pins.iter().map(|s| s.1));
                            all.sort_by_key(|r| r.x);
                            assert!(all.windows(2).all(|ab| ab[0].x + ab[0].w <= ab[1].x));
                            assert!(all.iter().all(|r| r.x >= 0
                                && r.x + r.w <= w
                                && r.w >= 32
                                && r.y >= 0
                                && r.y + r.h <= HEADER));
                            assert!(b.address.w >= MIN_FIELD, "{w} {private}");
                            if private || pins.len() <= 5 {
                                assert_eq!(
                                    b.pins.len(),
                                    if private { PRIVATE.len() } else { pins.len() }
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
