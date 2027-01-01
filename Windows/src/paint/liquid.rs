//! Glass only samples our own anonymous artwork. No window capture, web
//! pixels, titles, typed text or icons are ever placed in this cache.
mod artwork;
#[cfg(test)]
mod tests;
mod tile;
use super::{mix, Area, Canvas};
use crate::appearance::Palette;
use crate::paint::ToPixels;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
use windows::Win32::Graphics::Gdi::{
    SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windual_optics::Artwork;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Header,
    Home,
    Rail,
    Settings,
    Popup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    art: Art,
    w: usize,
    h: usize,
    scale: u32,
    base: u32,
    palette: Palette,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Highlight {
    pub x: i32,
    pub y: i32,
    pub intensity: f32,
    pub pressed: bool,
}
impl Highlight {
    pub(crate) const REACH: i32 = 100;
}

struct Scene {
    key: Key,
    image: Artwork,
    tiles: RefCell<tile::Tiles>,
}

pub(super) struct Layer {
    scene: Rc<Scene>,
    left: i32,
    top: i32,
}

// Only one revision per kind. A home scene cannot evict an in-flight
// header draw, and old sizes cannot accumulate while dragging a window.
#[derive(Default)]
pub(crate) struct GlassCache {
    scenes: RefCell<VecDeque<Rc<Scene>>>,
}
impl GlassCache {
    const BUDGET: usize = 16 * 1024 * 1024;

    pub(crate) fn clear(&self) {
        self.scenes.borrow_mut().clear();
    }
    pub(crate) fn forget(&self, art: Art) {
        self.scenes.borrow_mut().retain(|s| s.key.art != art);
    }
    fn get(&self, key: Key) -> Option<Rc<Scene>> {
        let mut scenes = self.scenes.try_borrow_mut().ok()?;
        if let Some(index) = scenes.iter().position(|v| v.key == key) {
            let scene = scenes.remove(index)?;
            scenes.push_front(scene.clone());
            return Some(scene);
        }
        let scale = f32::from_bits(key.scale);
        let bytes = Artwork::storage(key.w, key.h, scale).ok()?;
        if bytes > Self::BUDGET || !key.palette.glass() {
            return None;
        }
        scenes.retain(|v| v.key.art != key.art);
        let mut used = bytes;
        scenes.retain(|v| {
            let cost = v.image.byte_len();
            if cost > Self::BUDGET - used {
                return false;
            }
            used += cost;
            true
        });
        let raw = artwork::pixels(key)?;
        let image = Artwork::from_bgra(key.w, key.h, raw, scale).ok()?;
        let scene = Rc::new(Scene {
            key,
            image,
            tiles: RefCell::default(),
        });
        scenes.push_front(scene.clone());
        Some(scene)
    }
}

impl Canvas {
    /// Upload a top-down, opaque and tightly packed BGRA rectangle. GDI+
    /// and the RichEdit child stay on their existing device contexts.
    fn blit(&self, x: i32, y: i32, w: usize, h: usize, bytes: &[u8]) -> bool {
        if w == 0 || h == 0 || w > 32768 || h > 32768 || bytes.len() != w * h * 4 {
            return false;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: each scan line is DWORD aligned, the size check above
        // covers all rows and SetDIBitsToDevice copies them synchronously.
        unsafe {
            SetDIBitsToDevice(
                self.dc,
                x,
                y,
                w as u32,
                h as u32,
                0,
                0,
                0,
                h as u32,
                bytes.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            ) > 0
        }
    }
    pub(crate) fn artwork(&mut self, cache: &GlassCache, art: Art, area: Area, base: u32) -> bool {
        self.art = None;
        if !self.colors.glass() || area.w < 1 || area.h < 1 {
            return false;
        }
        let r = area.pixels(self.scale);
        let key = Key {
            art,
            w: (r.right - r.left) as usize,
            h: (r.bottom - r.top) as usize,
            scale: self.scale.to_bits(),
            base,
            palette: self.colors,
        };
        let Some(scene) = cache.get(key) else {
            return false;
        };
        if !self.blit(r.left, r.top, key.w, key.h, scene.image.original()) {
            return false;
        }
        self.art = Some(Layer {
            scene,
            left: r.left,
            top: r.top,
        });
        true
    }
    pub(super) fn on_layer(&self, art: Art) -> bool {
        self.art.as_ref().is_some_and(|v| v.scene.key.art == art)
    }
    pub(crate) fn lens(&self, a: Area, radius: i32, tint: u32) {
        if !self.refract(a, radius, tint) {
            self.surface(a, radius, tint, false, false);
        }
    }
    pub(super) fn refract(&self, a: Area, radius: i32, tint: u32) -> bool {
        let Some(layer) = self.art.as_ref() else {
            return false;
        };
        let k = layer.scene.key;
        let r = a.pixels(self.scale);
        let x = r.left - layer.left;
        let y = r.top - layer.top;
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if x < 0 || y < 0 || w < 2 || h < 2 || x + w > k.w as i32 || y + h > k.h as i32 {
            return false;
        }
        let request = tile::Request {
            x: x as usize,
            y: y as usize,
            w: w as usize,
            h: h as usize,
            radius,
            tint,
        };
        let Ok(mut tiles) = layer.scene.tiles.try_borrow_mut() else {
            return false;
        };
        let Some(tile) = tiles.get(&layer.scene.image, k, request) else {
            return false;
        };
        self.blit(r.left, r.top, request.w, request.h, tile)
    }
}
