//! Optical controls share a single native background. Controls without a
//! matching layer keep the gradient fallback, including small nested badges.
use super::*;
use crate::appearance::Material;

fn alpha(color: u32, amount: u32) -> u32 {
    (amount.min(255) << 24) | color
}

impl Canvas {
    /// One quiet surface ties a set of panes together. Its siblings need
    /// no per-row glass tiles, and the shared artwork remains visible.
    pub(crate) fn split_backing(&self, area: Area, base: u32) {
        let tone = self.colors.card;
        if self.colors.high() {
            self.rounded(area, 12, self.colors.border);
            self.rounded(area.inner(1), 11, self.colors.rail);
        } else if self.colors.glass() {
            self.gradient(area, 12, &[alpha(tone, 122), alpha(tone, 86)], &[0., 1.]);
        } else {
            self.rounded(area, 12, mix(base, tone, 154));
        }
    }

    pub(crate) fn selected_tab(&self, area: Area, bg: u32, accent: u32) {
        let (track, ink) = self.selection_surface(area, bg, accent);
        self.rounded(track, 1, ink);
    }

    pub(crate) fn selection_surface(&self, area: Area, bg: u32, accent: u32) -> (Area, u32) {
        // The accent identifies selection at a glance. Keep specular light
        // on the common surface so the active row doesn't gain a second border.
        self.rounded(area, 8, bg);
        let mark = if self.colors.high() && bg == self.colors.selected {
            self.colors.on_selection
        } else {
            accent
        };
        (bx(area.x + 1, area.y + 6, 3, area.h - 12), mark)
    }
    // The sheen is composited before text or icons. Keep the direct light
    // near the curved edge so a bright glint cannot erase a label.
    pub(crate) fn toolbar_light(&self, height: i32) {
        let Some(light) = self.highlight else { return };
        if !self.colors.glass() {
            return;
        }
        let width = if light.pressed { 116 } else { 192 };
        let color = mix(self.colors.accent, self.colors.secondary, 68);
        self.glow(
            bx(light.x - width / 2, 0, width, height),
            alpha(color, (51. * light.intensity) as u32),
        );
    }
    fn button_glint(&self, a: Area, r: i32) {
        let Some(l) = self.highlight else { return };
        if a.x > l.x + 84 || a.x + a.w < l.x - 84 || a.y >= crate::state::HEADER {
            return;
        }
        let d = 2. * r.min(a.h / 2).min(a.w / 2) as f32;
        let (x, y, w, h) = (a.x as f32, a.y as f32, a.w as f32, a.h as f32);
        let t = ((l.y - a.y) as f32 / h).clamp(0., 1.);
        let width = if l.pressed { 56 } else { 108 };
        let shine = mix(0xffffff, self.colors.accent, 58);
        unsafe {
            let mut path = null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            if path.is_null() {
                return;
            }
            for (px, py, angle) in [
                (x, y, 180.),
                (x + w - d, y, 270.),
                (x + w - d, y + h - d, 0.),
                (x, y + h - d, 90.),
            ] {
                GdipAddPathArc(path, px, py, d, d, angle, 90.);
            }
            GdipClosePathFigure(path);
            let mut state = 0;
            if GdipSaveGraphics(self.g, &mut state) == Ok {
                if GdipSetClipPath(self.g, path, CombineModeIntersect) == Ok {
                    let top = if l.pressed { t } else { 1. - t };
                    let strength = |v: f32| ((42. + 171. * v) * l.intensity) as u32;
                    self.glow(
                        bx(l.x - width / 2, a.y - 9, width, 18),
                        alpha(shine, strength(top)),
                    );
                    self.glow(
                        bx(l.x - width / 2, a.y + a.h - 8, width, 16),
                        alpha(shine, strength(1. - top)),
                    );
                    self.glow(
                        bx(l.x - width / 2, l.y - 31, width, 62),
                        alpha(
                            self.colors.accent,
                            ((if l.pressed { 60. } else { 28. }) * l.intensity) as u32,
                        ),
                    );
                }
                GdipRestoreGraphics(self.g, state);
            }
            GdipDeletePath(path);
        }
    }
    pub fn backdrop(&self, bounds: Area, x: i32, y: i32) {
        let p = self.colors;
        if !p.glass() || bounds.w <= 0 || bounds.h <= 0 {
            return;
        }
        let w = (bounds.w + 186).clamp(430, 1230);
        let h = (bounds.h + 116).clamp(365, 850);
        let left = p.or(0x217a87, p.glow);
        let right = p.or(0x684f9f, p.shade);
        self.glow(bx(x - w * 3 / 4, y - h * 3 / 5, w, h), alpha(left, 136));
        self.glow(bx(x - w / 7, y - h / 3, w * 4 / 5, h), alpha(right, 127));
        self.glow(
            bx(x - w / 3, y - h / 3, w / 2, h / 2),
            alpha(p.or(0x34c2a1, p.secondary), 46),
        );
    }
    pub fn band(&self, a: Area, top: u32, bottom: u32) {
        let p = self.colors;
        if !p.glass() {
            self.fill(a, p.surface_or(bottom));
            return;
        }
        let top = p.surface_or(top);
        let bottom = p.or(bottom, p.background);
        self.gradient(
            a,
            0,
            &[
                rgb(mix(top, p.glow, 42)),
                rgb(top),
                rgb(mix(bottom, p.shade, 21)),
            ],
            &[0., 0.36, 1.],
        );
    }
    pub fn glass(&self, a: Area, r: i32, c: u32) {
        if self.on_layer(Art::Header)
            && a.h >= 30
            && c != self.colors.primary
            && self.refract(a, (r + 3).min(a.h / 2), c)
        {
            self.button_glint(a, (r + 3).min(a.h / 2));
            return;
        }
        self.surface(a, r, c, false, false);
    }
    pub fn field(&self, a: Area, r: i32, c: u32, focus: bool) {
        if (self.on_layer(Art::Header) || self.on_layer(Art::Home))
            && a.h >= 35
            && self.refract(a, r, c)
        {
            // Leave the native text, caret, IME and selection in an opaque
            // well. Its interior is the exact RichEdit background colour.
            let pad = ((a.h - 27) / 2).clamp(2, 6);
            self.rounded(a.inner(pad), r - pad, c);
            if focus {
                self.edge_light(a, r, self.colors.accent, self.colors.accent, 244, true);
            }
            return;
        }
        self.surface(a, r, c, true, focus);
    }
    pub(super) fn surface(&self, a: Area, r: i32, c: u32, field: bool, focus: bool) {
        if a.w <= 2 || a.h <= 2 {
            return;
        }
        let p = self.colors;
        let edge = if focus { p.accent } else { p.border };
        let (density, sheen, reflection) = match p.material {
            Material::Solid => {
                let pad = if focus { 2 } else { 1 };
                self.rounded(a, r, edge);
                self.rounded(a.inner(pad), (r - pad).max(1), c);
                return;
            }
            Material::Clear => (82, 41, 211),
            Material::Regular => (155, 45, 189),
            Material::Frosted => (227, 47, 158),
        };
        let r = if !field && a.h >= 30 && a.h <= 90 {
            (r + 3).min(a.h / 2)
        } else {
            r
        };
        let depth = if c == p.primary {
            246
        } else if c == p.selected || c == p.hover {
            density.max(196)
        } else {
            density
        };
        let light = mix(0xffffff, p.secondary, 49);
        if field {
            // The RichEdit child has an opaque interior. Keep the central
            // 25 logical pixels an exact match at any DPI and text size.
            let pad = ((a.h - 25) as f32 / (2. * a.h as f32)).clamp(0.01, 0.4);
            self.gradient(
                a,
                r,
                &[
                    rgb(mix(c, light, 16)),
                    rgb(c),
                    rgb(c),
                    rgb(mix(c, p.glow, 38)),
                ],
                &[0., pad, 1. - pad, 1.],
            );
        } else {
            self.gradient(
                a,
                r,
                &[
                    alpha(mix(c, light, sheen), depth + 18),
                    alpha(mix(c, light, sheen / 4), depth + 6),
                    alpha(c, depth),
                    alpha(mix(c, p.shade, 22), depth),
                    alpha(mix(c, p.secondary, 28), depth + 22),
                ],
                &[0., 0.19, 0.57, 0.86, 1.],
            );
        }
        // Stroke the perimeter only. An opaque outer fill would conceal the
        // background beneath the translucent interior.
        self.edge_light(
            a,
            r,
            if focus { p.accent } else { light },
            edge,
            if focus { 240 } else { reflection },
            focus,
        );
    }
    fn edge_light(&self, a: Area, r: i32, light: u32, edge: u32, strength: u32, focus: bool) {
        let width = if focus { 1.65 } else { 1.0 };
        let x = a.x as f32 + width / 2.;
        let y = a.y as f32 + width / 2.;
        let w = a.w as f32 - width;
        let h = a.h as f32 - width;
        let d = (r as f32 * 2. - width).max(1.).min(w).min(h);
        let ink = if focus { rgb(edge) } else { alpha(edge, 175) };
        let colors = [
            alpha(light, strength / 3),
            alpha(light, strength),
            alpha(light, strength / 2),
            alpha(light, strength / 5),
            ink,
            alpha(self.colors.glow, strength / 3),
            alpha(self.colors.secondary, strength / 2),
            alpha(light, strength * 4 / 5),
            alpha(light, strength / 4),
        ];
        let stops = [0., 0.041, 0.121, 0.32, 0.50, 0.67, 0.88, 0.96, 1.];
        // Project each corner to the same stop regardless of aspect ratio.
        // The upper-left and lower-right glints stay on the curved portions
        // instead of repeating at intervals along a long address field.
        let scale = 2. * w * h / (w * w + h * h);
        unsafe {
            let mut brush = null_mut();
            GdipCreateLineBrush(
                &PointF { X: x, Y: y },
                &PointF {
                    X: x + scale * h,
                    Y: y + scale * w,
                },
                colors[0],
                colors[8],
                WrapModeTileFlipXY,
                &mut brush,
            );
            if brush.is_null() {
                return;
            }
            GdipSetLinePresetBlend(brush, colors.as_ptr(), stops.as_ptr(), colors.len() as i32);
            let mut pen = null_mut();
            GdipCreatePen2(brush.cast(), width, UnitWorld, &mut pen);
            if !pen.is_null() {
                let mut path = null_mut();
                GdipCreatePath(FillModeAlternate, &mut path);
                if !path.is_null() {
                    for (px, py, start) in [
                        (x, y, 180.),
                        (x + w - d, y, 270.),
                        (x + w - d, y + h - d, 0.),
                        (x, y + h - d, 90.),
                    ] {
                        GdipAddPathArc(path, px, py, d, d, start, 90.);
                    }
                    GdipClosePathFigure(path);
                    GdipDrawPath(self.g, pen, path);
                    GdipDeletePath(path);
                }
                GdipDeletePen(pen);
            }
            GdipDeleteBrush(brush.cast());
        }
    }
}
