//! Layout shared by the embedded game toolbar and its native editor.
use super::{bx, App, Area};

/// Docking is the only way to embed a Play process. Preserve full-size mode
/// buttons and the native editor, allowing navigation to wrap on thin panes.
pub(crate) struct DockBar {
    pub height: i32,
    pub badge: Area,
    pub modes: [Area; 2],
    pub usage: Area,
    pub actions: [Area; 3],
    pub address: Area,
    pub back: Area,
    pub web: [Area; 3],
}
impl DockBar {
    pub(crate) fn for_app(app: &App) -> Self {
        Self::new(
            app.w,
            app.panel.shows_page() && !app.resting(),
            app.prefs.tool_names,
        )
    }
    fn new(w: i32, show_web: bool, names: bool) -> Self {
        // Keep the actual location readable. A 600px dock can hold fewer
        // controls on the same line than the full browser.
        let same_line = show_web && w >= 610;
        let height = if show_web && !same_line { 80 } else { 44 };
        let start = if names && (if same_line { w >= 660 } else { w >= 344 }) {
            78
        } else {
            34
        };
        let badge = bx(2, 5, start - 3, 33);
        let mut right = w - 3;
        let mut command = |width| {
            right -= width;
            bx(right, 5, width - 1, 33)
        };
        let actions = std::array::from_fn(|_| command(31));
        let usage = command(if names && w >= if same_line { 800 } else { 460 } {
            90
        } else {
            31
        });
        let y = if same_line { 5 } else { 42 };
        let end = if same_line { right } else { w - 3 };
        let web = std::array::from_fn(|i| bx(end - (3 - i as i32) * 31, y, 30, 33));
        let edge = if same_line { web[0].x - 2 } else { right - 1 };
        let width = if same_line {
            63
        } else {
            ((edge - start) / 2).min(75)
        };
        let mode_start = if same_line { edge - 2 * width } else { start };
        let modes = std::array::from_fn(|i| bx(mode_start + i as i32 * width, 5, width - 2, 33));
        let back = bx(if same_line { start } else { 2 }, y, 30, 33);
        let x = back.x + back.w + 3;
        let last = if same_line { mode_start } else { web[0].x };
        let address = bx(x, y, last - x - 3, 33);
        Self {
            height,
            badge,
            modes,
            usage,
            actions,
            address,
            back,
            web,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dock_controls_never_squeeze_pause_or_cover_the_native_editor() {
        for w in 280..1500 {
            for named in [true, false] {
                for show in [true, false] {
                    let b = DockBar::new(w, show, named);
                    let mut items = vec![b.badge, b.usage];
                    items.extend(b.actions);
                    items.extend(b.modes);
                    assert!(b.modes.iter().all(|r| r.w >= 56));
                    if show {
                        assert!(b.address.w >= 146, "{w} {}", b.address.w);
                        items.extend([b.address, b.back]);
                        items.extend(b.web);
                    }
                    for (i, r) in items.iter().enumerate() {
                        assert!(r.x >= 0 && r.x + r.w <= w && r.y >= 0 && r.y + r.h <= b.height);
                        for other in items.iter().skip(i + 1) {
                            assert!(
                                r.x + r.w <= other.x
                                    || other.x + other.w <= r.x
                                    || r.y + r.h <= other.y
                                    || other.y + other.h <= r.y
                            );
                        }
                    }
                }
            }
        }
    }
}
