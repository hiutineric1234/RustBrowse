//! A click belongs to the card under the pointer. Controller focus events
//! are asynchronous and may arrive after a newer click or a tab change.
use super::*;

// Invert Area::pixels, which rounds both edges independently. Truncation
// would give the first physical pixel of some grips to the previous pane.
fn logical(pixel: i32, scale: f32) -> i32 {
    let base = (pixel as f32 / scale).floor() as i32;
    base + i32::from(((base + 1) as f32 * scale).round() as i32 <= pixel)
}

impl App {
    pub(crate) fn canvas_pointer(&self, lp: LPARAM) -> (i32, i32) {
        (
            logical(lp.0 as i16 as i32, self.scale),
            logical((lp.0 >> 16) as i16 as i32, self.scale),
        )
    }
    pub(crate) fn canvas_body_pixel(&self, point: POINT) -> Option<u64> {
        self.canvas_body_at(logical(point.x, self.scale), logical(point.y, self.scale))
    }

    pub(super) fn canvas_body_at(&self, x: i32, y: i32) -> Option<u64> {
        if self.minimized
            || !self.on_canvas()
            || self.canvas.drag.is_some()
            || self.canvas.pressing_tab()
            || self.canvas.resizing()
            || !(0..self.w).contains(&x)
            || !(self.header() + split::CAPTION..self.h - DOCK).contains(&y)
        {
            return None;
        }
        let r = &self.canvas;
        let c = r.strip.card_at(r.anchor, r.offset, x)?;
        let id = *r.ids.get(c.index)?;
        // A moving or fractionally clipped active card still owns its
        // content. Never eat a player control click on the focused page.
        (id != self.current().id).then_some(id)
    }

    pub(in crate::state) fn activate_canvas_body(&mut self, id: u64) {
        if !self.on_canvas()
            || self.minimized
            || self.current().id == id
            || self.canvas.drag.is_some()
            || self.canvas.pressing_tab()
            || self.canvas.resizing()
            || self.split_plan().and_then(|p| p.content(id)).is_none()
        {
            return;
        }
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        // The host consumes the first click, including on full neighbours.
        // Move keyboard focus explicitly once the selected page is in place.
        self.select(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_clicks_and_resizers_agree_at_every_fractional_dpi_edge() {
        for dpi in [96, 108, 120, 128, 144, 168, 192, 216, 240, 288, 384] {
            let scale = dpi as f32 / 96.0;
            for left in -1400..=3840 {
                let rect = bx(left, 0, 12, 100).pixels(scale);
                assert_eq!(logical(rect.left, scale), left);
                assert_eq!(logical(rect.left - 1, scale), left - 1);
                assert_eq!(logical(rect.right - 1, scale), left + 11);
                assert_eq!(logical(rect.right, scale), left + 12);
            }
        }
    }
}
