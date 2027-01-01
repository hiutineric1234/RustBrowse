use super::*;
use crate::appearance::Material;
use crate::state::{HEADER, MAX_RAIL_WIDTH};

fn key(art: Art, w: usize, h: usize) -> Key {
    Key {
        art,
        w,
        h,
        scale: 1f32.to_bits(),
        base: 0x0b1421,
        palette: Palette::default(),
    }
}
fn button(x: usize, y: usize, w: usize, h: usize) -> tile::Request {
    tile::Request {
        x,
        y,
        w,
        h,
        radius: 12,
        tint: 0x1c2833,
    }
}

#[test]
fn rejects_unusable_surfaces_and_evicts_outdated_sizes() {
    let cache = GlassCache::default();
    for (w, h) in [(0, 1), (usize::MAX, 1), (100000, 1), (4096, 4096)] {
        assert!(cache.get(key(Art::Header, w, h)).is_none());
    }
    let k = key(Art::Header, 180, 48);
    let first = cache.get(k).unwrap();
    assert!(Rc::ptr_eq(&first, &cache.get(k).unwrap()));
    let rail = cache.get(key(Art::Rail, 80, 120)).unwrap();
    let scaled = cache
        .get(Key {
            scale: 1.25f32.to_bits(),
            ..k
        })
        .unwrap();
    assert!(!Rc::ptr_eq(&scaled, &first));
    assert_eq!(cache.scenes.borrow().len(), 2);
    cache.forget(Art::Header);
    assert!(Rc::ptr_eq(&cache.scenes.borrow()[0], &rail));
    cache.clear();
    assert!(cache.scenes.borrow().is_empty());
}

#[test]
fn high_dpi_home_and_chrome_fit_the_scene_budget_together() {
    for (physical_width, height, dpi) in [
        (1920, 1080, 1.0f32),
        (2560, 1440, 1.25),
        (3840, 2160, 1.5),
        (3840, 2160, 2.0),
    ] {
        let scaled = |n: usize| (n as f32 * dpi).ceil() as usize;
        let header = scaled(HEADER as usize);
        let total = [
            (physical_width, header),
            (scaled(MAX_RAIL_WIDTH as usize), height - header),
            (scaled(1080), scaled(515)),
        ]
        .into_iter()
        .map(|(w, h)| Artwork::storage(w, h, dpi).unwrap())
        .sum::<usize>();
        assert!(
            total <= GlassCache::BUDGET,
            "{physical_width} at {dpi}x needs {total}"
        );
    }
}

#[test]
fn rounded_tiles_sample_only_the_supplied_art_and_reuse_their_buffer() {
    let cache = GlassCache::default();
    let mut k = key(Art::Header, 288, 78);
    for dpi in [1.0f32, 1.25, 1.5, 2.0] {
        k.scale = dpi.to_bits();
        let scene = cache.get(k).unwrap();
        let original = scene.image.original().to_vec();
        let mut tiles = scene.tiles.borrow_mut();
        let a = button(6, 6, 102, 50);
        let b = button(142, 6, 102, 50);
        let draw = |tiles: &mut tile::Tiles, request| {
            let data = tiles.get(&scene.image, k, request).unwrap();
            (data.as_ptr(), data.to_vec())
        };
        let first = draw(&mut tiles, a);
        let other = draw(&mut tiles, b);
        assert_ne!(first.1, other.1);
        assert_eq!(first, draw(&mut tiles, a));
        assert!(first.1.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        let corner = (a.y * k.w + a.x) * 4;
        assert_eq!(first.1[..4], original[corner..corner + 4]);
        assert_eq!(scene.image.original(), original);
    }
}

#[test]
fn materials_change_the_same_geometry_and_solid_skips_optics() {
    let cache = GlassCache::default();
    let mut k = key(Art::Popup, 120, 92);
    let mut finishes = Vec::new();
    for m in [Material::Clear, Material::Regular, Material::Frosted] {
        k.palette.material = m;
        let s = cache.get(k).unwrap();
        let mut tiles = s.tiles.borrow_mut();
        let data = tiles.get(&s.image, k, button(1, 1, 118, 90)).unwrap();
        assert!(!finishes.contains(&data.to_vec()));
        finishes.push(data.to_vec());
    }
    k.palette.material = Material::Solid;
    assert!(cache.get(k).is_none());
}

// Repeat with cargo test --release time_glass -- --ignored --nocapture.
// Times include generating the background, rendering the lenses and cache
// lookup. They exclude Win32 drawing, web rendering and desktop composition.
#[test]
#[ignore = "local timing report"]
fn time_glass() {
    use std::{hint::black_box, time::Instant};
    for (art, w, h, tile) in [
        // Compare the previous pair of rows with the current strip on the
        // same machine. Keep the optical request identical for both.
        (Art::Header, 1440, 99, button(12, 6, 142, 36)),
        (Art::Header, 1440, HEADER as usize, button(12, 6, 142, 36)),
        (Art::Home, 1080, 515, button(215, 242, 646, 56)),
        (Art::Popup, 456, 292, button(1, 1, 454, 290)),
        (Art::Settings, 630, 565, button(15, 61, 600, 113)),
    ] {
        let k = key(art, w, h);
        let mut timings = [0; 7];
        let mut lookups = [0; 7];
        for i in 0..7 {
            let cache = GlassCache::default();
            let paint = || {
                let s = cache.get(k).unwrap();
                let mut tiles = s.tiles.borrow_mut();
                black_box(tiles.get(&s.image, k, tile).unwrap());
            };
            let start = Instant::now();
            paint();
            timings[i] = start.elapsed().as_micros();
            let start = Instant::now();
            for _ in 0..10_000 {
                paint();
            }
            lookups[i] = start.elapsed().as_nanos() / 10_000;
        }
        timings.sort_unstable();
        lookups.sort_unstable();
        eprintln!(
            "{art:?} {w}x{h} cold {} μs, cached {} ns (medians)",
            timings[3], lookups[3]
        );
    }
}
