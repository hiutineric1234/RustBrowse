//! Small event-driven Win32 drawing layer. Coordinates are logical pixels.
//! The buffer is temporary, sized to just the toolbar while a page is live.
mod site_icon;
pub(crate) use site_icon::SiteIcon;
use std::{collections::BTreeMap, ptr::null_mut};
use windows::{
    core::w,
    Win32::{
        Foundation::{COLORREF, RECT},
        Graphics::{Gdi::*, GdiPlus::*},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub fn bx(x: i32, y: i32, w: i32, h: i32) -> Area {
    Area { x, y, w, h }
}
impl Area {
    pub fn mid(self) -> i32 {
        self.x + self.w / 2
    }
    pub fn cy(self) -> i32 {
        self.y + self.h / 2
    }
    pub fn inner(self, n: i32) -> Self {
        bx(self.x + n, self.y + n, self.w - 2 * n, self.h - 2 * n)
    }
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn pixels(self, d: f32) -> RECT {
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
    pub fn band(&self, a: Area, top: u32, bottom: u32) {
        self.gradient(a, 0, &[rgb(top), rgb(bottom)], &[0., 1.]);
    }
    pub fn glass(&self, a: Area, r: i32, c: u32) {
        let accent = (c >> 8) & 255 > 140;
        let rim = if accent { 0xe8fff3 } else { 0xd1e6f7 };
        let top = mix(c, rim, if accent { 122 } else { 64 });
        let edge = mix(c, 0x7299a4, if accent { 86 } else { 36 });
        self.gradient(
            a,
            r,
            &[
                rgb(top),
                rgb(edge),
                rgb(mix(c, 0x799fa5, 22)),
                rgb(mix(c, rim, 43)),
            ],
            &[0., 0.24, 0.73, 1.],
        );
        let inner = a.inner(1);
        self.gradient(
            inner,
            (r - 1).max(1),
            &[
                rgb(mix(c, rim, if accent { 72 } else { 26 })),
                rgb(mix(c, 0xd7eeff, 10)),
                rgb(c),
                rgb(mix(c, 0x030606, 27)),
                rgb(mix(c, 0xa2e2de, 9)),
            ],
            &[0., 0.16, 0.53, 0.87, 1.],
        );
    }
    pub fn field(&self, a: Area, r: i32, c: u32, focus: bool) {
        let edge = if focus {
            [0xffa4dac8, 0xff497766, 0xff31524b, 0xff649689]
        } else {
            [0xff556e74, 0xff34444b, 0xff243137, 0xff364647]
        };
        self.gradient(a, r, &edge, &[0., 0.15, 0.78, 1.]);
        let pad = (1. - 25. / (a.h as f32 - 2.).max(25.)) / 2.;
        self.gradient(
            a.inner(1),
            r - 1,
            &[
                rgb(mix(c, 0xc2efff, 22)),
                rgb(c),
                rgb(c),
                rgb(mix(c, 0x386571, 33)),
            ],
            &[0., pad, 1. - pad, 1.],
        );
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
    pub fn with_text_size(mut self, large: bool) -> Self {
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
    pub fn logo(&self, x: i32, y: i32, r: i32, bg: u32, fg: u32) {
        let (x, y, r) = (x as f32, y as f32, r as f32);
        self.circle(x, y, r, fg);
        self.circle(x + r * 0.35, y - r * 0.28, r * 0.87, bg);
        self.glint(x + r * 0.49, y - r * 0.42, r * 0.25, 0xe9d2a3);
    }
    fn glint(&self, x: f32, y: f32, r: f32, c: u32) {
        for i in 0..8 {
            let t = i as f32 / 8.;
            let rr = r * 0.33 * (1. - t).powi(3) + 0.35;
            for (dx, dy) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
                self.circle(x + dx * r * t, y + dy * r * t, rr, c);
            }
        }
    }
    pub fn icon(&self, name: &str, x: i32, y: i32, c: u32) {
        let line = |p: &[(i32, i32)]| {
            self.line(
                &p.iter().map(|(a, b)| (x + a, y + b)).collect::<Vec<_>>(),
                c,
                1.65,
            )
        };
        match name {
            "back" => {
                line(&[(7, 0), (-7, 0), (-1, -6)]);
                line(&[(-7, 0), (-1, 6)]);
            }
            "forward" => {
                line(&[(-7, 0), (7, 0), (1, -6)]);
                line(&[(7, 0), (1, 6)]);
            }
            "reload" => {
                self.arc((x, y), 7, 16., 298., c, 1.6);
                line(&[(6, -8), (6, -4), (2, -4)]);
            }
            "house" => {
                line(&[(-8, -1), (0, -8), (8, -1)]);
                line(&[
                    (-6, -2),
                    (-6, 6),
                    (-2, 6),
                    (-2, 1),
                    (2, 1),
                    (2, 6),
                    (6, 6),
                    (6, -2),
                ]);
            }
            "music" => {
                line(&[(-5, 5), (-5, -6), (6, -8), (6, 3)]);
                self.circle((x - 8) as f32, (y + 5) as f32, 3., c);
                self.circle((x + 3) as f32, (y + 3) as f32, 3., c);
            }
            "sound" => {
                line(&[
                    (-9, -3),
                    (-5, -3),
                    (0, -7),
                    (0, 7),
                    (-5, 3),
                    (-9, 3),
                    (-9, -3),
                ]);
                self.arc((x, y), 5, -48., 96., c, 1.5);
                self.arc((x, y), 9, -48., 96., c, 1.5);
            }
            "private" => {
                line(&[(-6, -1), (-4, -7), (4, -7), (6, -1)]);
                line(&[(-9, -1), (9, -1)]);
                self.arc((x - 4, y + 5), 3, 0., 360., c, 1.5);
                self.arc((x + 4, y + 5), 3, 0., 360., c, 1.5);
                line(&[(-1, 4), (1, 4)]);
            }
            "import" => {
                line(&[(0, -8), (0, 2)]);
                line(&[(-4, -2), (0, 2), (4, -2)]);
                line(&[(-7, 2), (-7, 7), (7, 7), (7, 2)]);
            }
            "new" => {
                line(&[(-6, 0), (6, 0)]);
                line(&[(0, -6), (0, 6)]);
            }
            "close" => {
                line(&[(-4, -4), (4, 4)]);
                line(&[(-4, 4), (4, -4)]);
            }
            "search" => {
                self.arc((x - 2, y - 2), 6, 0., 360., c, 1.7);
                line(&[(3, 3), (8, 8)]);
            }
            "send" => line(&[
                (-8, -1),
                (8, -8),
                (2, 8),
                (-1, 2),
                (-8, -1),
                (-1, 2),
                (8, -8),
            ]),
            "enter" => {
                line(&[(7, -6), (7, 2), (-7, 2), (-3, -2)]);
                line(&[(-7, 2), (-3, 6)]);
            }
            "save" | "saved" => {
                line(&[(-5, -7), (5, -7), (5, 7), (0, 3), (-5, 7), (-5, -7)]);
                if name == "saved" {
                    self.fill(bx(x - 4, y - 6, 9, 10), c);
                }
            }
            "library" => {
                line(&[(-7, -7), (-7, 7)]);
                line(&[(-3, -7), (-3, 7)]);
                line(&[(1, -6), (4, -7), (8, 6), (5, 7), (1, -6)]);
            }
            "sync" => {
                self.arc((x, y), 7, 195., 128., c, 1.6);
                self.arc((x, y), 7, 15., 128., c, 1.6);
                line(&[(6, -8), (6, -4), (2, -4)]);
                line(&[(-6, 8), (-6, 4), (-2, 4)]);
            }
            "game" => {
                line(&[
                    (-8, -4),
                    (-4, -6),
                    (4, -6),
                    (8, -4),
                    (10, 4),
                    (8, 6),
                    (4, 2),
                    (-4, 2),
                    (-8, 6),
                    (-10, 4),
                    (-8, -4),
                ]);
                line(&[(-6, -2), (-2, -2)]);
                line(&[(-4, -4), (-4, 0)]);
                self.circle((x + 3) as f32, (y - 1) as f32, 1.1, c);
                self.circle((x + 6) as f32, (y - 3) as f32, 1.1, c);
            }
            "full" => {
                for (dx, dy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    line(&[(dx * 7, dy * 3), (dx * 7, dy * 7), (dx * 3, dy * 7)]);
                }
            }
            "more" => {
                for r in [-6, 0, 6] {
                    self.circle((x + r) as f32, y as f32, 1.55, c);
                }
            }
            "pin" => {
                line(&[
                    (-1, -7),
                    (7, 1),
                    (5, 2),
                    (0, 0),
                    (-3, 5),
                    (-6, 2),
                    (-1, -2),
                    (-2, -6),
                    (-1, -7),
                ]);
                line(&[(-4, 4), (-8, 8)]);
            }
            "puzzle" => {
                line(&[
                    (-7, -5),
                    (-2, -5),
                    (-2, -8),
                    (1, -9),
                    (3, -8),
                    (3, -5),
                    (7, -5),
                    (7, -1),
                    (4, -1),
                    (3, 1),
                    (4, 3),
                    (7, 3),
                    (7, 7),
                    (-7, 7),
                    (-7, 3),
                    (-9, 2),
                    (-9, 0),
                    (-7, -1),
                    (-7, -5),
                ]);
            }
            "window" => line(&[(-8, -6), (8, -6), (8, 6), (-8, 6), (-8, -6)]),
            "usage" => {
                line(&[(-8, 1), (-5, 1), (-2, -6), (2, 6), (5, -1), (8, -1)]);
            }
            "timer" => {
                self.arc((x, y + 1), 7, 0., 360., c, 1.6);
                line(&[(-2, -9), (2, -9)]);
                line(&[(0, -9), (0, -6)]);
                line(&[(5, -4), (7, -6)]);
                line(&[(0, 1), (3, -2)]);
                self.circle(x as f32, (y + 1) as f32, 1.2, c);
            }
            "history" => {
                self.arc((x, y), 7, 200., 323., c, 1.6);
                line(&[(0, -4), (0, 0), (4, 2)]);
            }
            "moon" => {
                self.arc((x, y), 7, -40., 286., c, 1.6);
                line(&[(-3, -6), (-5, -2), (-3, 3), (2, 4), (6, 2)]);
            }
            "leaf" => {
                line(&[(-6, 5), (-6, 0), (-3, -4), (7, -8), (6, 2), (2, 6), (-6, 5)]);
                line(&[(-8, 8), (2, -2)]);
            }
            "keyboard" => {
                line(&[(-9, -6), (9, -6), (9, 6), (-9, 6), (-9, -6)]);
                for dx in [-6, -2, 2, 6] {
                    line(&[(dx, -2), (dx + 1, -2)]);
                }
                line(&[(-5, 2), (5, 2)]);
            }
            "settings" => {
                for (dy, xx) in [(-6, 3), (0, -3), (6, 2)] {
                    line(&[(-8, dy), (xx - 3, dy)]);
                    line(&[(xx + 3, dy), (8, dy)]);
                    self.arc((x + xx, y + dy), 2, 0., 360., c, 1.65);
                }
            }
            "popout" => {
                line(&[(-1, -6), (-8, -6), (-8, 7), (6, 7), (6, 1)]);
                line(&[(1, -8), (8, -8), (8, -1)]);
                line(&[(8, -8), (-2, 2)]);
            }
            "split" => {
                line(&[(-8, -7), (8, -7), (8, 7), (-8, 7), (-8, -7)]);
                line(&[(0, -7), (0, 7)]);
            }
            "split-down" => {
                line(&[(-8, -7), (8, -7), (8, 7), (-8, 7), (-8, -7)]);
                line(&[(-8, 0), (8, 0)]);
            }
            "spaces" => {
                line(&[(-8, -3), (0, -8), (8, -3), (0, 2), (-8, -3)]);
                line(&[(-8, 1), (0, 6), (8, 1)]);
                line(&[(-8, 5), (0, 10), (8, 5)]);
            }
            "rail" => {
                line(&[(-8, -6), (8, -6), (8, 6), (-8, 6), (-8, -6)]);
                line(&[(-2, -6), (-2, 6)]);
                line(&[(-6, -2), (-5, -2)]);
                line(&[(-6, 1), (-5, 1)]);
            }
            "key" => {
                self.arc((x - 4, y - 3), 4, 0., 360., c, 1.7);
                line(&[(-1, 0), (6, 7), (8, 5)]);
                line(&[(3, 4), (5, 2)]);
            }
            "pencil" => {
                line(&[(-7, 7), (-6, 2), (4, -8), (8, -4), (-2, 6), (-7, 7)]);
                line(&[(2, -6), (6, -2)]);
            }
            "up" => line(&[(-4, 2), (0, -2), (4, 2)]),
            "down" => line(&[(-4, -2), (0, 2), (4, -2)]),
            "prev" => line(&[(3, -6), (-3, 0), (3, 6)]),
            "next-space" => line(&[(-3, -6), (3, 0), (-3, 6)]),
            "next" => line(&[(-2, -4), (2, 0), (-2, 4)]),
            "check" => line(&[(-6, 0), (-2, 4), (6, -5)]),
            "pause" => {
                line(&[(-3, -5), (-3, 5)]);
                line(&[(3, -5), (3, 5)]);
            }
            "globe" => {
                self.arc((x, y), 7, 0., 360., c, 1.4);
                line(&[(-7, 0), (7, 0)]);
                self.pen(c, 1.2, |p| unsafe {
                    GdipDrawEllipseI(self.g, p, x - 3, y - 7, 6, 14);
                });
            }
            _ => {}
        }
    }
    pub fn orbit(&self, x: i32, y: i32, bg: u32) {
        // Fixed illustration. No animation loop, off-screen renderer or texture cache.
        let (x, y) = (x as f32, y as f32);
        for i in 0i32..68 {
            let a = ((i * 187 + 39) % 541 - 270) as f32;
            let b = ((i * i * 89 + 201 * i + 41) % 157 - 78) as f32;
            if a.abs() > 60. || b.abs() > 50. {
                self.circle(
                    x + a,
                    y + b,
                    if i % 8 == 0 { 1.25 } else { 0.72 },
                    [0x204139, 0x394746, 0x39504a, 0x284842][(i % 4) as usize],
                );
            }
        }
        for (a, b, r) in [
            (83., -43., 4.),
            (-103., 17., 3.),
            (148., 14., 2.5),
            (-56., -43., 2.),
        ] {
            self.glint(x + a, y + b, r, 0xd2be98);
        }
        let ellipse = |start: i32, end: i32, r: f32, minor: f32, col: u32, stroke: f32| {
            let pts = (start..=end)
                .step_by(2)
                .map(|i| {
                    let t = (i as f32).to_radians();
                    let (u, v) = (r * t.cos(), minor * t.sin());
                    (x + u * 0.953 + v * 0.303, y - u * 0.303 + v * 0.953)
                })
                .collect::<Vec<_>>();
            self.poly(&pts, col, stroke);
        };
        for (r, h, c) in [
            (102., 21., 0x1e3d35),
            (90., 18., 0x36564b),
            (78., 14., 0x1c3630),
        ] {
            ellipse(180, 360, r, h, c, 1.);
        }
        unsafe {
            let mut b = null_mut();
            GdipCreateLineBrush(
                &PointF {
                    X: x - 29.,
                    Y: y - 35.,
                },
                &PointF {
                    X: x + 8.,
                    Y: y + 44.,
                },
                rgb(0xb7f1d3),
                rgb(0x214638),
                WrapModeTile,
                &mut b,
            );
            GdipFillEllipse(self.g, b.cast(), x - 45., y - 45., 90., 90.);
            GdipDeleteBrush(b.cast());
            GdipCreateLineBrush(
                &PointF {
                    X: x - 35.,
                    Y: y - 38.,
                },
                &PointF {
                    X: x + 24.,
                    Y: y + 12.,
                },
                rgb(0x1e3f34),
                rgb(bg),
                WrapModeTileFlipXY,
                &mut b,
            );
            GdipFillEllipse(self.g, b.cast(), x - 33., y - 43., 79., 79.);
            GdipDeleteBrush(b.cast());
        }
        self.glint(x + 13., y - 13., 8., 0xe6cf9f);
        ellipse(0, 180, 78., 14., 0x294b42, 0.85);
        ellipse(0, 180, 90., 18., 0x8ab7a5, 1.1);
        ellipse(0, 180, 102., 21., 0x315e4f, 0.85);
        self.circle(x - 63., y + 34., 2.5, 0xe6cf9f);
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
