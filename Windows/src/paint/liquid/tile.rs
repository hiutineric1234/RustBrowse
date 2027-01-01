//! A scene holds a bounded set of finished, text-free tiles. Equivalent
//! shortcuts share lens geometry even though each samples a different origin.
use super::{mix, Art, Key};
use crate::appearance::{contrast, luminance, Material};
use std::collections::VecDeque;
use windual_optics::{Artwork, Lens, Material as Optics};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Request {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub radius: i32,
    pub tint: u32,
}

fn rgb(c: u32) -> [u8; 3] {
    let [_, r, g, b] = c.to_be_bytes();
    [r, g, b]
}

impl Request {
    fn shape(self) -> Self {
        Self { x: 0, y: 0, ..self }
    }

    fn build(self, key: Key) -> Option<Lens> {
        let scale = f32::from_bits(key.scale);
        let p = key.palette;
        let short = self.w.min(self.h) as f32 / scale;
        let bevel = (short * 0.19).clamp(2., 15.5);
        let strength = match p.material {
            Material::Solid => return None,
            Material::Clear => 1.,
            Material::Regular => 0.90,
            Material::Frosted => 0.55,
        };
        let optics = Optics {
            header: 0.,
            radius: self.radius as f32,
            bevel,
            displacement: (short * 0.215).min(20.) * strength,
            accent: rgb(p.accent),
            secondary: rgb(p.secondary),
            ..Optics::default()
        };
        Lens::with_tint(
            self.w,
            self.h,
            scale,
            optics,
            rgb(mix(self.tint, p.glow, 54)),
            rgb(mix(self.tint, p.background, 45)),
        )
        .ok()
    }

    // A specular glint can cross a label on a bright wallpaper. Check the
    // actual composite, then adjust the ink area only. Leave the rim alone.
    fn finish(self, key: Key, bg: &Artwork, data: &mut [u8]) {
        let p = key.palette;
        let active = self.tint == p.hover || self.tint == p.selected;
        let mut wash = match p.material {
            Material::Clear => 0,
            Material::Regular => 12,
            Material::Frosted => 100,
            Material::Solid => 255,
        };
        if active || key.art == Art::Rail {
            wash = wash.max(if active { 95 } else { 47 });
        }
        let scale = f32::from_bits(key.scale);
        let inset = ((scale * 5.).round() as usize)
            .min(self.h / 3)
            .min(self.w / 3);
        let (lo, hi) = self.range(data, inset, scale);
        let paper = p.surface;
        let ink = if active { p.text } else { p.muted };
        let dark = luminance(ink) > luminance(paper);
        let worst = if dark { hi } else { lo };
        let resolve = |c, opacity| mix(mix(c, self.tint, wash), paper, opacity);
        // The existing palette supplies a contrast-corrected solid fallback.
        let safe = |opacity| {
            let c = resolve(worst, opacity);
            contrast(ink, c) >= 4.5 && contrast(p.text, c) >= 4.5
        };
        let protect = if safe(0) {
            0
        } else {
            let (mut l, mut r) = (0, 255);
            while r - l > 1 {
                let mid = (l + r) / 2;
                if safe(mid) {
                    r = mid
                } else {
                    l = mid
                }
            }
            r
        };
        for (row, line) in data.chunks_exact_mut(4 * self.w).enumerate() {
            let start = ((self.y + row) * key.w + self.x) * 4;
            let raw = &bg.original()[start..start + self.w * 4];
            let dy = row.min(self.h - 1 - row);
            for (x, (dst, source)) in line
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(raw.as_chunks::<4>().0)
                .enumerate()
            {
                // The renderer supplies premultiplied BGRA, including fractional
                // coverage at the corners. Composite exactly once onto the source.
                if dst[3] != 255 {
                    let alpha = 255 - dst[3] as u32;
                    for i in 0..3 {
                        dst[i] =
                            dst[i].saturating_add(((source[i] as u32 * alpha + 127) / 255) as u8);
                    }
                    dst[3] = 255;
                    continue;
                }
                if wash == 0 && protect == 0 {
                    continue;
                }
                let d = x.min(self.w - 1 - x).min(dy);
                let c = u32::from_le_bytes([dst[0], dst[1], dst[2], 0]);
                let weight = if d >= inset {
                    255
                } else {
                    (d * 255 / inset.max(1)) as u32
                };
                let value = mix(c, resolve(c, protect), weight);
                dst[..3].copy_from_slice(&value.to_le_bytes()[..3]);
            }
        }
    }

    fn range(self, data: &[u8], inset: usize, scale: f32) -> (u32, u32) {
        let mut lo = (2., 0xffffff);
        let mut hi = (-1., 0);
        let stride = (scale * 3.).round().max(1.) as usize;
        for y in (inset..self.h - inset).step_by(stride) {
            for x in (inset..self.w - inset).step_by(stride) {
                let i = (y * self.w + x) * 4;
                if data[i + 3] != 255 {
                    continue;
                }
                let c = u32::from_le_bytes([data[i], data[i + 1], data[i + 2], 0]);
                let l = luminance(c);
                if l < lo.0 {
                    lo = (l, c);
                }
                if l > hi.0 {
                    hi = (l, c);
                }
            }
        }
        (lo.1, hi.1)
    }
}

#[derive(Default)]
pub(super) struct Tiles {
    lens: Option<(Request, Lens)>,
    finished: VecDeque<(Request, Vec<u8>)>,
    bytes: usize,
}
impl Tiles {
    pub fn get(&mut self, bg: &Artwork, key: Key, req: Request) -> Option<&[u8]> {
        if let Some(i) = self.finished.iter().position(|(r, _)| *r == req) {
            let entry = self.finished.remove(i)?;
            self.finished.push_front(entry);
        } else {
            // Reject pathological sizes up front. The original GDI+ surface
            // is always available when an image cannot be prepared.
            let area = req.w.checked_mul(req.h)?;
            if area > 1024 * 1024 {
                return None;
            }
            let shape = req.shape();
            if self.lens.as_ref().is_none_or(|(r, _)| *r != shape) {
                self.lens = Some((shape, req.build(key)?));
            }
            let lens = &self.lens.as_ref()?.1;
            let mut bytes = Vec::new();
            bytes.try_reserve_exact(lens.byte_len()).ok()?;
            bytes.resize(lens.byte_len(), 0);
            let patch = bg.region(req.x, req.y, req.w, req.h).ok()?;
            lens.draw(&patch, 0, 0, &mut bytes).ok()?;
            if area > 24 * 1024 {
                self.lens = None;
            }
            req.finish(key, bg, &mut bytes);
            while !self.finished.is_empty()
                && (self.finished.len() >= 36 || self.bytes + bytes.len() > 4 * 1024 * 1024)
            {
                let (_, old) = self.finished.pop_back()?;
                self.bytes -= old.len();
            }
            self.bytes += bytes.len();
            self.finished.push_front((req, bytes));
        }
        Some(&self.finished.front()?.1)
    }
}
