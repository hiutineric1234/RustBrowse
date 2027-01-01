//! Native artwork, authored in normalized coordinates. Colour and geometry are
//! independent of the page and cursor. Draw this exact image under the lenses.
use super::{Art, Key};
use crate::{appearance::Material, paint::mix};

#[inline]
fn smooth(v: f32) -> f32 {
    let u = v.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

#[inline(always)]
fn hill(v: f32) -> f32 {
    let q = (1. - v * v).max(0.);
    q * q * q
}

#[inline(always)]
fn tint(base: u32, source: u32, amount: f32) -> u32 {
    mix(base, source, (255. * amount.clamp(0., 1.)) as u32)
}

// A sheet of light has a bright, narrow fold and a much longer falloff
// on one side. Compute the curved paths once per column.
struct Sheet {
    center: f32,
    width: f32,
    intensity: f32,
}
impl Sheet {
    #[inline]
    fn at(&self, y: f32, edge: f32) -> f32 {
        let d = (y - self.center) * self.width;
        self.intensity
            * (0.95 * hill(d * edge)
                + 0.24 * hill(d * 2.7)
                + 0.86 * hill(d - 0.92)
                + 0.16 * hill((d - 0.75) * 0.55)
                + 0.34 * hill((d - 1.35) * edge * 0.48))
    }
}

pub(super) fn pixels(key: Key) -> Option<Vec<u8>> {
    let Key {
        art,
        w,
        h,
        base,
        palette: p,
        ..
    } = key;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(w.checked_mul(h)?.checked_mul(4)?)
        .ok()?;
    pixels.resize(w * h * 4, 255u8);
    let home = art == Art::Home;
    let top = art == Art::Header;
    let rail = art == Art::Rail;
    let dark = p.dark();
    let amplitude = match p.material {
        Material::Frosted => 0.52,
        Material::Regular => 0.86,
        Material::Clear => 1.,
        Material::Solid => return None,
    } * if dark { 1. } else { 0.53 };
    let sea = tint(p.glow, p.accent, 0.58);
    let first = if p.native() {
        tint(sea, p.secondary, 0.38)
    } else {
        0x48ceeb
    };
    let second = if p.native() {
        tint(p.shade, p.accent, 0.49)
    } else {
        0xa284ff
    };
    let body = if home {
        base
    } else {
        tint(base, p.surface, 0.25)
    };
    let mut columns = Vec::new();
    columns.try_reserve_exact(w).ok()?;
    for x in 0..w {
        let u = (x as f32 + 0.5) / w as f32;
        let wrap = if home {
            smooth(u * 8.) * smooth((1. - u) * 8.)
        } else {
            1.
        };
        let (a, b, width, power) = match art {
            Art::Home => (
                0.86 - 0.63 * u + 0.116 * (u * 8.5 - 1.7).sin(),
                0.98 - 0.62 * u + 0.182 * (u * 7.3 - 3.1).sin(),
                9.5,
                0.80,
            ),
            Art::Header => (
                0.3 + 0.46 * (u * 10.7 - 1.4).sin(),
                0.73 + 0.55 * (u * 8.1 + 1.9).sin(),
                3.3,
                0.115,
            ),
            Art::Rail => (0.35 - u * 0.33, 0.86 - 0.36 * u, 9., 0.057),
            Art::Settings | Art::Popup => (
                0.68 - 0.47 * u + 0.1 * (u * 6.1).sin(),
                1.07 - 0.57 * u + 0.115 * (u * 8.8).sin(),
                9.,
                if art == Art::Settings { 0.46 } else { 0.36 },
            ),
        };
        let twist = if home {
            0.7 * hill((u - 0.59) * 4.)
        } else {
            0.
        };
        let green = Sheet {
            center: a,
            width: width * (1. + twist),
            intensity: power * (0.34 + 0.66 * hill((u - 0.4) * 1.8)),
        };
        let purple = Sheet {
            center: b,
            width: -width * (0.72 + twist),
            intensity: power * (0.33 + 0.67 * hill((u - 0.72) * 1.86)),
        };
        columns.push((
            wrap * amplitude,
            green,
            purple,
            hill((u - 0.35) * 1.58),
            hill((u - 0.72) * 1.86),
        ));
    }
    let edge = if top { 6.5 } else { 16. };
    for (row, line) in pixels.chunks_exact_mut(4 * w).enumerate() {
        let v = (row as f32 + 0.5) / h as f32;
        let fade = if home {
            smooth(v * 7.) * smooth((1. - v) * 8.)
        } else {
            1.
        };
        // Keep the footer links out of the brightest part of the arc.
        let ribbon = if home {
            1. - 0.67 * smooth((v - 0.69) * 11.)
        } else {
            1.
        };
        let glow = hill((v - 0.43) * 1.41)
            * if home {
                0.49
            } else if rail {
                0.12
            } else {
                0.29
            };
        let shade = hill((v - 0.58) * 1.6)
            * if home {
                0.55
            } else if rail {
                0.15
            } else {
                0.28
            };
        for (px, (wrap, green, purple, left, right)) in
            line.as_chunks_mut::<4>().0.iter_mut().zip(&columns)
        {
            let weight = wrap * fade;
            let mut c = tint(body, p.glow, glow * left * weight);
            c = tint(c, p.shade, shade * right * weight);
            c = tint(c, first, green.at(v, edge) * weight * ribbon);
            c = tint(c, second, purple.at(v, edge) * weight * ribbon);
            px[..3].copy_from_slice(&c.to_le_bytes()[..3]);
        }
    }
    Some(pixels)
}
