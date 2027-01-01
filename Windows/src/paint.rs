//! Small event-driven Win32 drawing layer. Coordinates are logical pixels.
//! The buffer is temporary, sized to just the toolbar while a page is live.
mod icons;
mod liquid;
mod material;
pub(crate) use liquid::{Art, GlassCache, Highlight};
mod site_icon;
mod tab_text;
pub(crate) use site_icon::SiteIcon;
use std::{collections::BTreeMap, ptr::null_mut};
pub(crate) use tab_text::release_tab_fonts;
use windows::{
    core::w,
    Win32::{
        Foundation::{COLORREF, RECT},
        Graphics::{Gdi::*, GdiPlus::*},
    },
};

pub(crate) use sable_core::geometry::{bx, Area};

/// Convert the shared logical layout by rounding both edges independently.
/// Adjacent panes then share an edge even at fractional Windows DPI.
pub(crate) trait ToPixels {
    fn pixels(self, scale: f32) -> RECT;
}
impl ToPixels for Area {
    fn pixels(self, d: f32) -> RECT {
        let s = |p: i32| (p as f32 * d).round() as i32;
        RECT {
            left: s(self.x),
            top: s(self.y),
            right: s(self.x + self.w),
            bottom: s(self.y + self.h),
        }
    }
}
pub fn color(c: u32) -> COLORREF {
    COLORREF(((c >> 16) & 255) | (c & 0xff00) | ((c & 255) << 16))
}
fn rgb(c: u32) -> u32 {
    0xff000000 | c
}
#[inline(always)]
pub(crate) fn mix(a: u32, b: u32, weight: u32) -> u32 {
    let blend = |shift: u32| {
        ((((a >> shift) & 255) * (255 - weight) + ((b >> shift) & 255) * weight) / 255) << shift
    };
    blend(16) | blend(8) | blend(0)
}
pub fn font(size: i32, bold: bool) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        )
    }
}
pub struct Canvas {
    art: Option<liquid::Layer>,
    pub(crate) highlight: Option<Highlight>,
    pub dc: HDC,
    g: *mut GpGraphics,
    target: HDC,
    old: HGDIOBJ,
    img: HBITMAP,
    pub scale: f32,
    wd: i32,
    ht: i32,
    clip_top: i32,
    origin: (i32, i32),
    fonts: BTreeMap<(i32, bool), HFONT>,
    large_text: bool,
    pub(crate) colors: crate::appearance::Palette,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            let _ = BitBlt(
                self.target,
                self.origin.0,
                self.origin.1 + self.clip_top,
                self.wd,
                self.ht - self.clip_top,
                Some(self.dc),
                0,
                self.clip_top,
                SRCCOPY,
            );
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.img.into());
            let _ = DeleteDC(self.dc);
            for f in self.fonts.values() {
                let _ = DeleteObject((*f).into());
            }
        }
    }
}
impl Canvas {
    pub fn new(target: HDC, wd: i32, ht: i32, scale: f32) -> Self {
        unsafe {
            let dc = CreateCompatibleDC(Some(target));
            let img = CreateCompatibleBitmap(target, wd, ht);
            let old = SelectObject(dc, img.into());
            let mut g = null_mut();
            GdipCreateFromHDC(dc, &mut g);
            GdipSetPageUnit(g, UnitPixel);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipScaleWorldTransform(g, scale, scale, MatrixOrderPrepend);
            SetBkMode(dc, TRANSPARENT);
            Self {
                art: None,
                highlight: None,
                dc,
                target,
                old,
                img,
                scale,
                g,
                wd,
                ht,
                clip_top: 0,
                origin: (0, 0),
                fonts: BTreeMap::new(),
                large_text: false,
                colors: crate::appearance::Palette::default(),
            }
        }
    }
    /// A small back buffer at a logical offset, e.g. one split caption.
    pub fn region(dc: HDC, r: Area, scale: f32) -> Self {
        let rect = r.pixels(scale);
        let mut p = Self::new(
            dc,
            (rect.right - rect.left).max(1),
            (rect.bottom - rect.top).max(1),
            scale,
        );
        p.origin = (rect.left, rect.top);
        p
    }
    pub fn below(&mut self, y: i32) {
        self.clip_top = ((y as f32 * self.scale).round() as i32).clamp(0, self.ht);
    }
    fn brush(&self, c: u32, draw: impl FnOnce(*mut GpBrush)) {
        unsafe {
            let mut b = null_mut();
            GdipCreateSolidFill(rgb(c), &mut b);
            draw(b.cast());
            GdipDeleteBrush(b.cast());
        }
    }
    fn pen(&self, c: u32, width: f32, draw: impl FnOnce(*mut GpPen)) {
        unsafe {
            let mut p = null_mut();
            GdipCreatePen1(rgb(c), width, UnitPixel, &mut p);
            GdipSetPenStartCap(p, LineCapRound);
            GdipSetPenEndCap(p, LineCapRound);
            draw(p);
            GdipDeletePen(p);
        }
    }
    pub fn fill(&self, a: Area, c: u32) {
        unsafe {
            let b = GetStockObject(DC_BRUSH);
            SetDCBrushColor(self.dc, color(c));
            FillRect(self.dc, &a.pixels(self.scale), HBRUSH(b.0));
        }
    }
    pub fn rounded(&self, a: Area, r: i32, c: u32) {
        if r <= 0 {
            self.fill(a, c);
            return;
        }
        unsafe {
            let mut path = null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            let d = (2 * r).min(a.h).min(a.w);
            for (x, y, s) in [
                (a.x, a.y, 180),
                (a.x + a.w - d, a.y, 270),
                (a.x + a.w - d, a.y + a.h - d, 0),
                (a.x, a.y + a.h - d, 90),
            ] {
                GdipAddPathArcI(path, x, y, d, d, s as f32, 90.);
            }
            GdipClosePathFigure(path);
            self.brush(c, |b| {
                GdipFillPath(self.g, b, path);
            });
            GdipDeletePath(path);
        }
    }
    // Static, translucent GDI+ gradients. No desktop capture, backdrop filter
    // or recurring animation timer, even on a full-size OLED start page.
    fn gradient(&self, a: Area, r: i32, colors: &[u32], stops: &[f32]) {
        if a.w <= 0 || a.h <= 0 || colors.len() != stops.len() {
            return;
        }
        unsafe {
            let mut brush = null_mut();
            GdipCreateLineBrush(
                &PointF {
                    X: a.x as f32,
                    Y: a.y as f32,
                },
                &PointF {
                    X: a.x as f32,
                    Y: (a.y + a.h) as f32,
                },
                colors[0],
                *colors.last().unwrap(),
                WrapModeTileFlipXY,
                &mut brush,
            );
            if brush.is_null() {
                return;
            }
            GdipSetLinePresetBlend(brush, colors.as_ptr(), stops.as_ptr(), colors.len() as i32);
            if r == 0 {
                GdipFillRectangleI(self.g, brush.cast(), a.x, a.y, a.w, a.h);
            } else {
                let mut path = null_mut();
                GdipCreatePath(FillModeAlternate, &mut path);
                let d = (2 * r).min(a.h).min(a.w);
                for (x, y, start) in [
                    (a.x, a.y, 180),
                    (a.x + a.w - d, a.y, 270),
                    (a.x + a.w - d, a.y + a.h - d, 0),
                    (a.x, a.y + a.h - d, 90),
                ] {
                    GdipAddPathArcI(path, x, y, d, d, start as f32, 90.);
                }
                GdipClosePathFigure(path);
                GdipFillPath(self.g, brush.cast(), path);
                GdipDeletePath(path);
            }
            GdipDeleteBrush(brush.cast());
        }
    }
    pub fn glow(&self, a: Area, argb: u32) {
        unsafe {
            let mut path = null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            GdipAddPathEllipse(path, a.x as f32, a.y as f32, a.w as f32, a.h as f32);
            let mut brush = null_mut();
            GdipCreatePathGradientFromPath(path, &mut brush);
            if !brush.is_null() {
                GdipSetPathGradientCenterColor(brush, argb);
                let clear = argb & 0x00ffffff;
                GdipSetPathGradientSurroundColorsWithCount(brush, &clear, &mut 1);
                GdipSetPathGradientSigmaBlend(brush, 1., 1.);
                GdipFillPath(self.g, brush.cast(), path);
                GdipDeleteBrush(brush.cast());
            }
            GdipDeletePath(path);
        }
    }
    pub fn circle(&self, x: f32, y: f32, r: f32, c: u32) {
        self.brush(c, |b| unsafe {
            GdipFillEllipse(self.g, b, x - r, y - r, r * 2., r * 2.);
        });
    }
    pub fn arc(&self, (x, y): (i32, i32), r: i32, start: f32, sweep: f32, c: u32, t: f32) {
        self.pen(c, t, |p| unsafe {
            GdipDrawArcI(self.g, p, x - r, y - r, r * 2, r * 2, start, sweep);
        });
    }
    pub fn poly(&self, pts: &[(f32, f32)], c: u32, t: f32) {
        let points = pts
            .iter()
            .map(|&(x, y)| PointF { X: x, Y: y })
            .collect::<Vec<_>>();
        self.pen(c, t, |p| unsafe {
            GdipDrawLines(self.g, p, points.as_ptr(), points.len() as i32);
        });
    }
    pub fn line(&self, pts: &[(i32, i32)], c: u32, t: f32) {
        let points = pts
            .iter()
            .map(|&(x, y)| PointF {
                X: x as f32,
                Y: y as f32,
            })
            .collect::<Vec<_>>();
        self.pen(c, t, |p| unsafe {
            GdipDrawLines(self.g, p, points.as_ptr(), points.len() as i32);
        });
    }
    pub fn with_appearance(mut self, large: bool, colors: crate::appearance::Palette) -> Self {
        self.colors = colors;
        self.large_text = large;
        self
    }
    fn label_size(&self, size: i32) -> i32 {
        if self.large_text && (11..=16).contains(&size) {
            size + 2
        } else {
            size
        }
    }
    fn typeface(&mut self, size: i32, bold: bool) -> HFONT {
        let px = (size as f32 * self.scale).round() as i32;
        *self
            .fonts
            .entry((px, bold))
            .or_insert_with(|| font(px, bold))
    }
    fn extent(&mut self, text: &[u16], size: i32, bold: bool) -> i32 {
        let face = self.typeface(size, bold);
        let mut bounds = windows::Win32::Foundation::SIZE::default();
        unsafe {
            let prev = SelectObject(self.dc, face.into());
            let _ = GetTextExtentPoint32W(self.dc, text, &mut bounds);
            SelectObject(self.dc, prev);
        }
        bounds.cx
    }
    pub fn measure(&mut self, label: &str, size: i32, bold: bool) -> i32 {
        let v: Vec<_> = label.encode_utf16().take(128).collect();
        (self.extent(&v, self.label_size(size), bold) as f32 / self.scale).ceil() as i32
    }
    pub fn text(&mut self, a: Area, s: &str, size: i32, bold: bool, c: u32, center: bool) {
        if a.w <= 0 || s.is_empty() {
            return;
        }
        unsafe {
            let mut r = a.pixels(self.scale);
            let mut text: Vec<u16> = s.encode_utf16().collect();
            let wanted = self.label_size(size).min((a.h - 3).max(size));
            // Keep a short control name whole at narrow widths. Long document
            // titles still use the requested size and normal end ellipsis.
            let fits = |this: &mut Self, px| this.extent(&text, px, bold) <= r.right - r.left;
            let actual = if wanted > size && text.len() <= 92 && !fits(self, wanted) {
                (size..wanted)
                    .rev()
                    .find(|&n| fits(self, n))
                    .unwrap_or(wanted)
            } else {
                wanted
            };
            let face = self.typeface(actual, bold);
            let prev = SelectObject(self.dc, face.into());
            SetTextColor(self.dc, color(c));
            let flags = DT_SINGLELINE
                | DT_VCENTER
                | DT_END_ELLIPSIS
                | DT_NOPREFIX
                | if center { DT_CENTER } else { DT_LEFT };
            DrawTextW(self.dc, &mut text, &mut r, flags);
            SelectObject(self.dc, prev);
        }
    }

    pub fn qr(&self, code: &qrcode::QrCode, a: Area) {
        let r = a.pixels(self.scale);
        let modules = code.width() as i32;
        let px = ((r.right - r.left) / (modules + 8)).max(1);
        let side = (modules + 8) * px;
        let x = (r.left + r.right - side) / 2;
        let y = (r.top + r.bottom - side) / 2;
        unsafe {
            let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
            SetDCBrushColor(self.dc, color(0xd3e0d9));
            FillRect(
                self.dc,
                &RECT {
                    left: x,
                    top: y,
                    right: x + side,
                    bottom: y + side,
                },
                brush,
            );
            SetDCBrushColor(self.dc, color(0));
            for j in 0..modules {
                for i in 0..modules {
                    if code[(i as usize, j as usize)] == qrcode::Color::Dark {
                        let (xx, yy) = (x + (4 + i) * px, y + (4 + j) * px);
                        FillRect(
                            self.dc,
                            &RECT {
                                left: xx,
                                top: yy,
                                right: xx + px,
                                bottom: yy + px,
                            },
                            brush,
                        );
                    }
                }
            }
        }
    }
}
