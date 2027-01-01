use super::*;
use serde_json::{json, Value};
use std::fs;

const OCEAN: &[u8] = include_bytes!("../../tests/appearance-ocean.json");
fn sample(changes: Value) -> Option<Published> {
    let mut value: Value = serde_json::from_slice(OCEAN).unwrap();
    for (key, val) in changes.as_object().unwrap() {
        value[key] = val.clone();
    }
    Published::parse(&serde_json::to_vec(&value).unwrap())
}

#[test]
fn legacy_palette_and_future_ids_are_data_not_presets() {
    let legacy = Published::parse(OCEAN).unwrap();
    assert!(legacy.sync_browser && legacy.transparency);
    assert_eq!(legacy.material, Material::Regular);
    let p = Palette::windual(&legacy, false, true);
    assert_eq!(
        (p.background, p.surface, p.primary, p.secondary),
        (0x08172c, 0x142d48, 0x7dccff, 0x69e5d1)
    );
    assert_eq!(
        (p.text, p.muted, p.border, p.glow, p.shade),
        (0xf1f8ff, 0xb2c5d9, 0x385a77, 0x266cc3, 0x354f96)
    );
    let next = sample(
        json!({"style":"new-style_2","background":"#ABCdef","syncIme":false,"extra":{"data":1}}),
    )
    .unwrap();
    assert!(next.sync_browser);
    assert_eq!(Palette::windual(&next, false, true).background, 0xabcdef);
    let mut short: Value = serde_json::from_slice(OCEAN).unwrap();
    short.as_object_mut().unwrap().remove("glow");
    short.as_object_mut().unwrap().remove("shade");
    let data = serde_json::to_vec(&short).unwrap();
    let theme = Published::parse(&data).unwrap();
    let p = Palette::windual(&theme, false, true);
    assert_eq!(p.glow, p.primary);
    assert_eq!(p.shade, p.secondary);
}

#[test]
fn reject_malformed_input_and_untrusted_color_text() {
    for bad in [
        json!({"version":2}),
        json!({"version":1.1}),
        json!({"glass":1}),
        json!({"style":"../ocean"}),
        json!({"style":""}),
        json!({"style":"Ocean"}),
        json!({"style":"x".repeat(65)}),
        json!({"glow":null}),
        json!({"shade":false}),
        json!({"syncBrowser":"false"}),
        json!({"syncBrowser":null}),
        json!({"transparency":1}),
        json!({"material":"mirror"}),
        json!({"material":null}),
        json!({"accent":112233}),
    ] {
        assert!(sample(bad.clone()).is_none(), "{bad}");
    }
    for field in [
        "accent",
        "surface",
        "text",
        "muted",
        "secondary",
        "background",
        "border",
        "glow",
        "shade",
    ] {
        for color in [
            "#fff",
            "112233",
            " #000000",
            "#FFFFFG",
            "#001122FF",
            "#+12345",
            "#-01234",
            "#12é34",
        ] {
            assert!(sample(json!({(field):color})).is_none());
        }
    }
    assert!(Published::parse(b"{}").is_none());
    assert!(Published::parse(&[0x80, 0xff]).is_none());
}

#[test]
fn strict_byte_limit_and_utf8_bom() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.json");
    let mut data = [b"\xef\xbb\xbf".as_slice(), OCEAN].concat();
    data.resize(LIMIT as usize, b' ');
    fs::write(&path, &data).unwrap();
    assert!(Published::parse(&read_small(&path).unwrap()).is_some());
    data.push(b' ');
    fs::write(&path, &data).unwrap();
    assert!(read_small(&path).is_err());
    assert!(Published::parse(&data).is_none());
}

#[test]
fn oled_reduced_effects_and_glass_false_always_win() {
    for (id, expected) in [
        ("clear", Material::Clear),
        ("regular", Material::Regular),
        ("frosted", Material::Frosted),
        ("solid", Material::Solid),
    ] {
        let published = sample(json!({"material":id})).unwrap();
        let usable = Palette::windual(&published, false, true);
        assert_eq!(usable.material, expected);
        let oled = Palette::windual(&published, true, true);
        assert!(!oled.glass());
        assert_eq!(oled.background, 0);
        assert_eq!(oled.primary, usable.primary);
        assert!(!Palette::windual(&published, false, false).glass());
        let solid = sample(json!({"transparency":false,"material":id})).unwrap();
        assert!(!Palette::windual(&solid, false, true).glass());
        let disabled = sample(json!({"glass":false,"material":id})).unwrap();
        assert!(!Palette::windual(&disabled, false, true).glass());
    }
    assert!(!Palette::windual(&sample(json!({"glass":false})).unwrap(), false, true).glass());
}

#[test]
fn local_choice_and_high_contrast_never_write_the_shared_palette() {
    let dir = tempfile::tempdir().unwrap();
    let mut source = Source::new(dir.path(), true);
    let hwnd = HWND::default();
    assert!(source.local_choice().unwrap());
    assert!(!source.local.exists() && !source.path.exists());
    source.toggle().unwrap();
    fs::create_dir_all(source.path.parent().unwrap()).unwrap();
    fs::write(&source.path, OCEAN).unwrap();
    let (local, _) = source.resolve(hwnd, false);
    assert!(!source.follow && !local.native() && local.glass() && source.watch.is_none());
    let (oled, _) = source.resolve(hwnd, true);
    assert!(!oled.glass());
    source.desktop.effects = false;
    assert!(!source.resolve(hwnd, false).0.glass());
    source.toggle().unwrap();
    source.desktop.contrast = Some(Palette::high_contrast(0, 0xffffff, 0xff0000, 0x00ffff));
    let (hc, _) = source.resolve(hwnd, false);
    assert!(source.follow && hc.high() && source.watch.is_none() && !hc.glass());
    assert_eq!(fs::read(&source.path).unwrap(), OCEAN);
    fs::write(&source.local, b"broken").unwrap();
    assert!(source.toggle().is_err());
    assert_eq!(fs::read(&source.local).unwrap(), b"broken");
}
