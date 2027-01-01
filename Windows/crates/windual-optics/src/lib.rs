//! Glass compositor. The application owns the backdrop and draws text last.
//! All dimensions/coordinates are physical pixels unless marked as logical.
//! Input pixels are opaque BGRA. Output is a premultiplied BGRA tile.
#![forbid(unsafe_code)]

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Geometry,
    Buffer,
    OutsideBackdrop,
    Allocation,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Geometry => "invalid glass geometry, dimensions or scale",
            Self::Buffer => "invalid pixel buffer or stride",
            Self::OutsideBackdrop => "glass rectangle is outside the supplied image",
            Self::Allocation => "insufficient memory",
        })
    }
}
impl std::error::Error for Error {}

fn area(w: usize, h: usize, limit: usize) -> Result<usize, Error> {
    w.checked_mul(h)
        .filter(|&n| n != 0 && n <= limit && w <= 32768 && h <= 32768)
        .ok_or(Error::Geometry)
}
fn alloc<T: Default + Clone>(n: usize) -> Result<Vec<T>, Error> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
    v.resize(n, T::default());
    Ok(v)
}
fn valid_scale(s: f32) -> bool {
    (0.25..=8.0).contains(&s)
}
fn unit(x: f32) -> f32 {
    x.clamp(0., 1.)
}
fn sq(x: f32) -> f32 {
    x * x
}
fn byte(x: f32) -> u8 {
    (x + 0.5) as u8
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Each channel in these public color fields is in RGB order.
#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub light_tint: bool,
    pub refraction: bool,
    pub radius: f32,       // logical px
    pub header: f32,       // logical px, set to zero for controls without a title
    pub bevel: f32,        // logical px
    pub displacement: f32, // logical px
    pub accent: [u8; 3],
    pub secondary: [u8; 3],
}
impl Default for Material {
    fn default() -> Self {
        Self {
            light_tint: true,
            refraction: true,
            radius: 18.,
            header: 36.,
            bevel: 15.5,
            displacement: 20.,
            accent: [125, 204, 255],
            secondary: [105, 229, 209],
        }
    }
}

fn resample(
    pixels: &[u8],
    w: usize,
    h: usize,
    sw: usize,
    sh: usize,
    [x0, y0, width, height]: [usize; 4],
) -> Result<Vec<u8>, Error> {
    // Cubic reconstruction with clamped edges. Equal horizontal and vertical center alignment.
    let axis = |i: usize, from: usize, to: usize| {
        let u = (i as f32 + 0.5) * from as f32 / to as f32 - 0.5;
        let base = u.floor() as i32;
        let mut taps = [(0usize, 0.0f32); 4];
        let b = 1.0 / 3.0;
        let c = (1. - b) * 0.5;
        for (j, tap) in taps.iter_mut().enumerate() {
            let pos = base + j as i32 - 1;
            let x = (u - pos as f32).abs();
            let weight = if x < 1. {
                ((12. - 9. * b - 6. * c) * x * x * x
                    + (-18. + 12. * b + 6. * c) * x * x
                    + (6. - 2. * b))
                    / 6.
            } else {
                ((-b - 6. * c) * x * x * x
                    + (6. * b + 30. * c) * x * x
                    + (-12. * b - 48. * c) * x
                    + (8. * b + 24. * c))
                    / 6.
            };
            *tap = (pos.clamp(0, from as i32 - 1) as usize, weight);
        }
        taps
    };
    let mut xs = alloc(width)?;
    for (i, taps) in xs.iter_mut().enumerate() {
        *taps = axis(i + x0, w, sw);
    }
    let mut rv = alloc::<u8>(width * height * 4)?;
    // When reconstructing the full layer, adjacent pixels reuse the same
    // four vertical samples. Filter one narrow row before widening it. Use
    // float intermediates, with only one rounding step at the destination.
    if sw > w {
        let left = xs[0][0].0;
        let right = xs[width - 1][3].0 + 1;
        let mut row = alloc::<[f32; 3]>(right - left)?;
        for (y, line) in rv.chunks_exact_mut(4 * width).enumerate() {
            let ys = axis(y + y0, h, sh);
            row.fill([0.; 3]);
            for (j, dy) in ys {
                let src = &pixels[(j * w + left) * 4..(j * w + right) * 4];
                for (out, pixel) in row.iter_mut().zip(src.as_chunks::<4>().0) {
                    for c in 0..3 {
                        out[c] += pixel[c] as f32 * dy;
                    }
                }
            }
            for (dst, xt) in line.as_chunks_mut::<4>().0.iter_mut().zip(&xs) {
                let mut a = [0.; 3];
                for &(i, dx) in xt {
                    for c in 0..3 {
                        a[c] += row[i - left][c] * dx;
                    }
                }
                dst.copy_from_slice(&[byte(a[0]), byte(a[1]), byte(a[2]), 255]);
            }
        }
        return Ok(rv);
    }
    for y in 0..height {
        let ys = axis(y + y0, h, sh);
        for (x, xt) in xs.iter().enumerate() {
            let mut a = [0.; 3];
            for (j, dy) in ys {
                for &(i, dx) in xt {
                    let offset = 4 * (j * w + i);
                    let weight = dx * dy;
                    for c in 0..3 {
                        a[c] += pixels[offset + c] as f32 * weight;
                    }
                }
            }
            rv[4 * (y * width + x) + 3] = 255;
            for c in 0..3 {
                rv[4 * (y * width + x) + c] = (a[c] + 0.5) as u8;
            }
        }
    }
    Ok(rv)
}

/// Storage for a shared scene with sparse controls. Keep only the original
/// pixels and the small Mitchell layer. Reconstruct exactly the requested
/// rectangle with global filter coordinates so adjacent tiles have no seams.
pub struct Artwork {
    w: usize,
    h: usize,
    sw: usize,
    sh: usize,
    raw: Vec<u8>,
    small: Vec<u8>,
}
impl Artwork {
    fn reduced(w: usize, h: usize, scale: f32) -> Result<(usize, usize), Error> {
        area(w, h, 40_000_000)?;
        if !valid_scale(scale) {
            return Err(Error::Geometry);
        }
        let dim = |n: usize| ((n as f32 / (5.6 * scale)).round() as usize).max(1);
        Ok((dim(w), dim(h)))
    }
    pub fn storage(w: usize, h: usize, scale: f32) -> Result<usize, Error> {
        let (sw, sh) = Self::reduced(w, h, scale)?;
        Ok((w * h + sw * sh) * 4)
    }
    pub fn from_bgra(w: usize, h: usize, raw: Vec<u8>, scale: f32) -> Result<Self, Error> {
        let (sw, sh) = Self::reduced(w, h, scale)?;
        if raw.len() != w * h * 4 {
            return Err(Error::Buffer);
        }
        let small = resample(&raw, w, h, sw, sh, [0, 0, sw, sh])?;
        Ok(Self {
            w,
            h,
            sw,
            sh,
            raw,
            small,
        })
    }
    pub fn original(&self) -> &[u8] {
        &self.raw
    }
    pub fn byte_len(&self) -> usize {
        self.raw.len() + self.small.len()
    }
    pub fn region(&self, x: usize, y: usize, w: usize, h: usize) -> Result<Backdrop, Error> {
        if x > self.w || y > self.h || w > self.w - x || h > self.h - y {
            return Err(Error::OutsideBackdrop);
        }
        let mut raw = alloc(area(w, h, 40_000_000)? * 4)?;
        for (j, row) in raw.chunks_exact_mut(w * 4).enumerate() {
            let start = ((y + j) * self.w + x) * 4;
            row.copy_from_slice(&self.raw[start..start + w * 4]);
        }
        let soft = resample(&self.small, self.sw, self.sh, self.w, self.h, [x, y, w, h])?;
        Ok(Backdrop { w, h, raw, soft })
    }
}

/// Two immutable layers. Make once per wallpaper/layout/scale change, not per paint.
pub struct Backdrop {
    w: usize,
    h: usize,
    raw: Vec<u8>,
    soft: Vec<u8>,
}
impl Backdrop {
    /// A stride is measured in BYTES. Row padding is accepted. Alpha is ignored.
    pub fn new(
        w: usize,
        h: usize,
        stride: usize,
        pixels: &[u8],
        scale: f32,
    ) -> Result<Self, Error> {
        let n = area(w, h, 40_000_000)?;
        if !valid_scale(scale) {
            return Err(Error::Geometry);
        }
        if stride < w * 4
            || stride
                .checked_mul(h - 1)
                .and_then(|s| s.checked_add(w * 4))
                .filter(|&v| v <= pixels.len())
                .is_none()
        {
            return Err(Error::Buffer);
        }
        let mut raw = alloc(n * 4)?;
        for (i, dst) in raw.chunks_exact_mut(w * 4).enumerate() {
            dst.copy_from_slice(&pixels[i * stride..i * stride + w * 4]);
        }
        Self::from_bgra(w, h, raw, scale)
    }
    /// Transfer a tightly packed host image without duplicating it.
    pub fn from_bgra(w: usize, h: usize, raw: Vec<u8>, scale: f32) -> Result<Self, Error> {
        let Artwork {
            raw, small, sw, sh, ..
        } = Artwork::from_bgra(w, h, raw, scale)?;
        let soft = resample(&small, sw, sh, w, h, [0, 0, w, h])?;
        Ok(Self { w, h, raw, soft })
    }
    /// Supply prefiltered BGRA layers from a host, or reuse a custom blur pass.
    pub fn from_layers(w: usize, h: usize, raw: Vec<u8>, soft: Vec<u8>) -> Result<Self, Error> {
        let n = area(w, h, 40_000_000)?;
        if raw.len() != n * 4 || soft.len() != n * 4 {
            return Err(Error::Buffer);
        }
        Ok(Self { w, h, raw, soft })
    }
    pub fn original(&self) -> &[u8] {
        &self.raw
    }
}

#[derive(Default, Clone, Copy)]
struct Tap {
    x: u16,
    y: u16,
    fx: f32,
    fy: f32,
    soft: f32,
    gain: f32,
    bias: [f32; 3],
    alpha: u8,
}

/// Local geometry and lighting. Reuse while moving the same shape over the image.
pub struct Lens {
    w: usize,
    h: usize,
    rim: usize,
    taps: Vec<Tap>,
}
impl Lens {
    pub fn new(w: usize, h: usize, scale: f32, m: Material) -> Result<Self, Error> {
        Self::with_tint(w, h, scale, m, [34, 58, 91], [13, 30, 58])
    }

    /// Use a host palette for the body of the lens. Geometry, light transport
    /// and the default viewer colours stay identical to the reference.
    pub fn with_tint(
        w: usize,
        h: usize,
        scale: f32,
        m: Material,
        top: [u8; 3],
        bottom: [u8; 3],
    ) -> Result<Self, Error> {
        let n = area(w, h, 4 * 1024 * 1024)?;
        if !valid_scale(scale)
            || ![m.radius, m.header, m.displacement]
                .iter()
                .all(|v| (0.0..=32768.).contains(v))
            || !(0.001..=32768.).contains(&m.bevel)
        {
            return Err(Error::Geometry);
        }
        let (hx, hy) = (0.5 * w as f32, 0.5 * h as f32);
        let r = (m.radius * scale).min(hx.min(hy));
        // Beyond the rounded corners and bevel all offsets are zero. By
        // 26 logical pixels even the longest Gaussian highlight has decayed
        // below f32 precision. A single tap describes the entire flat span
        // of a scan line, including its header, tint and vertical lighting.
        let rim = r.max(m.bevel.max(26.) * scale).ceil() as usize;
        let rim = if 2 * rim + 1 < w.min(h) { rim } else { 0 };
        let saved = if rim > 0 { w - 2 * rim - 1 } else { 0 };
        let mut taps = alloc::<Tap>(n - saved * (h - 2 * rim))?;
        let mut next = 0;
        for j in 0..h {
            let y = j as f32 + 0.5 - hy;
            let by = y.abs() - hy + r;
            let v = j as f32 / h as f32;
            let opacity = if m.light_tint {
                0.19 + 0.09 * v
            } else {
                (166. - 7. * v) / 255.
            };
            let head = if (j as f32) < m.header * scale {
                if m.light_tint {
                    0.18
                } else {
                    113. / 255.
                }
            } else {
                0.
            };
            let sky = if m.refraction { 0.054 * sq(1. - v) } else { 0. };
            let skip = if j >= rim && j < h - rim { saved } else { 0 };
            for slot in 0..w - skip {
                let i = if slot > rim { slot + skip } else { slot };
                let index = next;
                next += 1;
                let x = i as f32 + 0.5 - hx;
                let bx = x.abs() - hx + r;
                let (ox, oy) = (bx.max(0.), by.max(0.));
                let mag = (ox * ox + oy * oy).sqrt();
                let d = r - mag - bx.max(by).min(0.);
                if d < -0.5 {
                    continue;
                }
                let sign = |f: f32| if f == 0. { 0. } else { f.signum() };
                let (nx, ny) = if mag > 0. {
                    (ox / mag * sign(x), oy / mag * sign(y))
                } else if bx > by {
                    (sign(x), 0.)
                } else {
                    (0., sign(y))
                };
                let z = d / scale;
                let t = unit(1. - z / m.bevel);
                let u = 0.5 + 0.25 * (x / hx + y / hy);
                let force = if m.refraction {
                    scale * m.displacement * sq(t) * (0.9 + 0.1 * t)
                } else {
                    0.
                };
                let sx = (i as f32 - force * nx).clamp(0., (w - 1) as f32);
                let sy = (j as f32 - force * ny).clamp(0., (h - 1) as f32);
                let light = -0.61 * nx - 0.79 * ny;
                let shine = sq(light.max(0.) * (1. - u) + (-light).max(0.) * u * 0.74);
                let edge = unit(1.05 * scale - d + 0.5);
                let lit = 1.19 * edge * (36. + 164. * shine) / 255.;
                let inner = (1. - (z - 1.65).abs() / 1.2).max(0.) * 36. / 255.;
                let glow =
                    sq(unit(1. - (z - 2.4).abs() / 5.6)) * unit(d) * 1.19 * (8. + shine * 26.)
                        / 255.;
                let (extra, dark) = if m.refraction {
                    (
                        (0.23 + 0.64 * shine) * (-0.5 * sq(z / 0.8)).exp()
                            + 0.135 * sq(t) * (0.64 + 0.36 * (z * 0.54).cos())
                            + 0.22 * light.powi(8) * (-sq((z - 3.8) / 2.1)).exp(),
                        0.26 * (-sq((z - 2.1) / 1.4)).exp(),
                    )
                } else {
                    (0., 0.)
                };
                let mul = 1. - unit(lit + inner + glow + dark + extra);
                let mut bias = [0.; 3];
                for c in 0..3 {
                    let blue = mix(m.accent[c] as f32, m.secondary[c] as f32, u);
                    let color = mix(top[c] as f32, bottom[c] as f32, v);
                    bias[2 - c] = mul
                        * ((opacity * color * (1. - head) + [8., 23., 44.][c] * head) * (1. - sky)
                            + sky * 255.)
                        + lit * (176. + 0.31 * blue)
                        + glow * blue
                        + extra * [224., 243., 255.][c];
                }
                taps[index] = Tap {
                    x: sx as u16,
                    y: sy as u16,
                    fx: sx.fract(),
                    fy: sy.fract(),
                    soft: if m.refraction { 0.76 - 0.62 * t } else { 0. },
                    gain: (1. - opacity) * (1. - head) * mul * (1. - sky),
                    bias,
                    alpha: byte(255. * unit(0.5 + d)),
                };
            }
        }
        Ok(Self { w, h, rim, taps })
    }
    pub fn byte_len(&self) -> usize {
        self.w * self.h * 4
    }

    /// Origin is relative to the supplied image, in physical pixels. Writes no
    /// data if the rectangle does not fit. No memory allocation during drawing.
    pub fn draw(&self, bg: &Backdrop, x: usize, y: usize, dst: &mut [u8]) -> Result<(), Error> {
        if dst.len() < self.byte_len() {
            return Err(Error::Buffer);
        }
        if x > bg.w || y > bg.h || self.w > bg.w - x || self.h > bg.h - y {
            return Err(Error::OutsideBackdrop);
        }
        let start = (x + y * bg.w) * 4;
        let r = self.rim;
        let mut taps = &self.taps[..];
        for (j, line) in dst[..self.byte_len()]
            .chunks_exact_mut(self.w * 4)
            .enumerate()
        {
            if r == 0 || j < r || j >= self.h - r {
                self.draw_span(bg, start, &taps[..self.w], line);
                taps = &taps[self.w..];
                continue;
            }
            let (left, rest) = line.split_at_mut(r * 4);
            let (center, right) = rest.split_at_mut(4 * (self.w - 2 * r));
            self.draw_span(bg, start, &taps[..r], left);
            self.draw_span(bg, start, &taps[r + 1..2 * r + 1], right);
            let t = taps[r];
            let offset = start + (j * bg.w + r) * 4;
            let raw = &bg.raw[offset..offset + center.len()];
            let soft = &bg.soft[offset..offset + center.len()];
            for ((px, a), b) in center
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(raw.as_chunks::<4>().0)
                .zip(soft.as_chunks::<4>().0)
            {
                for c in 0..3 {
                    px[c] = byte(t.bias[c] + t.gain * mix(a[c] as f32, b[c] as f32, t.soft));
                }
                px[3] = 255;
            }
            taps = &taps[2 * r + 1..];
        }
        debug_assert!(taps.is_empty());
        Ok(())
    }
    fn draw_span(&self, bg: &Backdrop, start: usize, taps: &[Tap], dst: &mut [u8]) {
        for (t, px) in taps.iter().zip(dst.as_chunks_mut::<4>().0) {
            if t.alpha == 0 {
                px.fill(0);
                continue;
            }
            let ix = t.x as usize;
            let iy = t.y as usize;
            let a = start + 4 * (ix + iy * bg.w);
            let b = a + if ix + 1 < self.w { 4 } else { 0 };
            let row = if iy + 1 < self.h { bg.w * 4 } else { 0 };
            for c in 0..3 {
                let mut raw = bg.raw[a + c] as f32;
                if t.fx != 0. || t.fy != 0. {
                    raw = mix(
                        mix(raw, bg.raw[b + c] as f32, t.fx),
                        mix(bg.raw[a + row + c] as f32, bg.raw[b + row + c] as f32, t.fx),
                        t.fy,
                    );
                }
                let channel = byte(t.bias[c] + t.gain * mix(raw, bg.soft[a + c] as f32, t.soft));
                px[c] = ((channel as u32 * t.alpha as u32 + 127) / 255) as u8;
            }
            px[3] = t.alpha;
        }
    }
}
