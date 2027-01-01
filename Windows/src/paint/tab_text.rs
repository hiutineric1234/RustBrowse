//! Browser tab typography. DirectWrite shapes whole runs (including fallback
//! glyphs) in the existing off-screen DC. Keep only fonts and drawing resources
//! between paints. No page text, URLs, layouts or site bitmaps in this cache.
use super::{Area, Canvas};
use crate::model::TabFont;
use crate::paint::ToPixels;
use std::cell::RefCell;
use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC,
        },
    },
};

#[derive(Clone, Copy)]
struct Face {
    latin: PCWSTR,
    han: PCWSTR,
}
struct Writer {
    write: IDWriteFactory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    faces: [Face; 3],
    formats: Vec<(Format, IDWriteTextFormat)>,
}
#[derive(Clone, Copy, PartialEq)]
struct Format {
    style: TabFont,
    size: f32,
    strong: bool,
}

thread_local! {
    static WRITER: RefCell<Option<Writer>> = const { RefCell::new(None) };
}

// The UI thread must release the drawing target and font faces while COM
// and DirectWrite are still available, before Windows tears down thread TLS.
pub(crate) fn release_tab_fonts() {
    drop(WRITER.with(RefCell::take));
}

fn ink(c: u32) -> D2D1_COLOR_F {
    let part = |bits: u32| ((c >> bits) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: part(16),
        g: part(8),
        b: part(0),
        a: 1.,
    }
}

impl Writer {
    unsafe fn new() -> Result<Self> {
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.,
            dpiY: 96.,
            ..Default::default()
        })?;
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = target.CreateSolidColorBrush(&ink(0), None)?;
        let mut collection = None;
        write.GetSystemFontCollection(&mut collection, false)?;
        let choose = |names: &[PCWSTR]| {
            names
                .iter()
                .copied()
                .find(|&name| {
                    let mut found = Default::default();
                    collection.as_ref().is_some_and(|fonts| {
                        fonts.FindFamilyName(name, &mut 0, &mut found).is_ok() && found.as_bool()
                    })
                })
                .unwrap_or(w!("Segoe UI"))
        };
        let modern = choose(&[w!("Segoe UI Variable Text"), w!("Segoe UI Variable")]);
        let rounded = choose(&[w!("Nunito"), w!("Calibri")]);
        let han = choose(&[
            w!("Noto Sans HK"),
            w!("Noto Sans TC"),
            w!("Microsoft JhengHei UI"),
        ]);
        let classic = choose(&[w!("Microsoft JhengHei UI")]);
        Ok(Self {
            write,
            brush,
            target,
            faces: [
                Face { latin: modern, han },
                Face {
                    latin: rounded,
                    han: classic,
                },
                Face {
                    latin: w!("Segoe UI"),
                    han: classic,
                },
            ],
            formats: Vec::new(),
        })
    }

    unsafe fn layout(
        &mut self,
        fmt: Format,
        text: &[u16],
        width: f32,
        height: f32,
    ) -> Result<IDWriteTextLayout> {
        let face = self.faces[match fmt.style {
            TabFont::Modern => 0,
            TabFont::Rounded => 1,
            TabFont::Classic => 2,
        }];
        let format = if let Some((_, f)) = self.formats.iter().find(|(k, _)| *k == fmt) {
            f
        } else {
            let f = self.write.CreateTextFormat(
                face.latin,
                None,
                if fmt.strong {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                fmt.size,
                w!("zh-HK"),
            )?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let ellipsis = self.write.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &ellipsis,
            )?;
            if self.formats.len() >= 32 {
                self.formats.clear();
            }
            self.formats.push((fmt, f));
            &self.formats.last().unwrap().1
        };
        let layout = self.write.CreateTextLayout(text, format, width, height)?;
        // Keep punctuation with the Han characters. DirectWrite handles
        // fallback for other scripts, emoji, surrogate pairs and clusters.
        let mut start = 0;
        while start < text.len() {
            if !is_han(text[start]) {
                start += 1;
                continue;
            }
            let mut end = start + 1;
            while end < text.len() && is_han(text[end]) {
                end += 1;
            }
            layout.SetFontFamilyName(
                face.han,
                DWRITE_TEXT_RANGE {
                    startPosition: start as u32,
                    length: (end - start) as u32,
                },
            )?;
            start = end;
        }
        Ok(layout)
    }

    unsafe fn draw(
        &mut self,
        dc: HDC,
        mut r: RECT,
        text: &[u16],
        fmt: Format,
        color: u32,
        short: Option<RECT>,
    ) -> Result<bool> {
        let w = (r.right - r.left) as f32;
        let h = (r.bottom - r.top) as f32;
        let layout = self.layout(fmt, text, w, h)?;
        let mut wrapped = false;
        if let Some(single) = short {
            let mut line = [DWRITE_LINE_METRICS::default()];
            layout.GetLineMetrics(Some(&mut line), &mut 0)?;
            wrapped = line[0].isTrimmed.as_bool();
            if wrapped {
                // A fixed two-line area keeps hover, drag and wheel targets still.
                layout.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
                layout.SetLineSpacing(
                    DWRITE_LINE_SPACING_METHOD_UNIFORM,
                    h / 2.,
                    h / 4. + fmt.size * 0.36,
                )?;
            } else {
                // Keep the shaped run. A short title leaves the lower line for the host.
                r = single;
                layout.SetMaxHeight((r.bottom - r.top) as f32)?;
            }
        }
        self.target.BindDC(dc, &r)?;
        self.brush.SetColor(&ink(color));
        self.target.BeginDraw();
        self.target.DrawTextLayout(
            Default::default(),
            &layout,
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
        self.target.EndDraw(None, None)?;
        Ok(wrapped)
    }
}

fn is_han(ch: u16) -> bool {
    matches!(ch, 0x2e80..=0x303f | 0x3100..=0x312f | 0x31a0..=0x31bf |
        0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0xff01..=0xff60)
}

// Untrusted page titles cannot request more than two lines, flood the
// shaper or leave an unmatched surrogate at the ellipsis.
fn label_units<'a>(text: &str, buf: &'a mut [u16; 512]) -> &'a [u16] {
    let mut len = 0;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let ch = if ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}') {
            ' '
        } else {
            ch
        };
        let end = len + ch.len_utf16();
        if end > buf.len() || (end == buf.len() && chars.peek().is_some()) {
            buf[len] = 0x2026;
            len += 1;
            break;
        }
        ch.encode_utf16(&mut buf[len..end]);
        len = end;
    }
    &buf[..len]
}

impl Canvas {
    fn tab_run(
        &mut self,
        r: Area,
        text: &str,
        fmt: Format,
        color: u32,
        short: Option<Area>,
    ) -> bool {
        if r.w < 2 || r.h < 2 || text.is_empty() {
            return false;
        }
        let mut buf = [0; 512];
        let units = label_units(text, &mut buf);
        let ok = WRITER
            .try_with(|slot| {
                let mut value = slot.try_borrow_mut().ok()?;
                if value.is_none() {
                    *value = unsafe { Writer::new() }.ok();
                }
                let writer = value.as_mut()?;
                let result = unsafe {
                    writer.draw(
                        self.dc,
                        r.pixels(self.scale),
                        units,
                        fmt,
                        color,
                        short.map(|a| a.pixels(self.scale)),
                    )
                };
                if result.is_err() {
                    *value = None;
                }
                result.ok()
            })
            .ok()
            .flatten();
        if let Some(wrapped) = ok {
            return wrapped;
        }
        let size = (fmt.size / self.scale).round() as i32;
        let large = std::mem::take(&mut self.large_text);
        self.text(
            short.unwrap_or(r),
            &String::from_utf16_lossy(units),
            size,
            fmt.strong,
            color,
            false,
        );
        self.large_text = large;
        false
    }

    fn tab_format(&self, style: TabFont, size: i32, strong: bool) -> Format {
        Format {
            style,
            size: self.label_size(size) as f32 * self.scale,
            strong,
        }
    }

    /// Short, left-aligned browser controls share the same font shaping and
    /// fallback as the tab list, independently of a custom document font.
    pub(crate) fn control_label(
        &mut self,
        r: Area,
        text: &str,
        size: i32,
        strong: bool,
        color: u32,
    ) {
        self.tab_label(r, text, TabFont::Modern, size, strong, color);
    }

    pub(crate) fn tab_label(
        &mut self,
        r: Area,
        text: &str,
        style: TabFont,
        size: i32,
        strong: bool,
        color: u32,
    ) {
        self.tab_run(r, text, self.tab_format(style, size, strong), color, None);
    }

    /// Draw once at a stable size. True means the title occupied both lines.
    pub(crate) fn tab_title(
        &mut self,
        full: Area,
        single: Area,
        title: &str,
        style: TabFont,
        strong: bool,
        color: u32,
    ) -> bool {
        debug_assert_eq!(full.w, single.w);
        self.tab_run(
            full,
            title,
            self.tab_format(style, 14, strong),
            color,
            Some(single),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::bx;
    use windows::Win32::{
        Graphics::Gdi::*,
        System::Ole::{OleInitialize, OleUninitialize},
    };

    #[test]
    fn one_untrusted_title_cannot_change_the_next_row() {
        let clean = |s: &str| String::from_utf16(label_units(s, &mut [0; 512])).unwrap();
        assert_eq!(clean("a\nb\u{2028}c\0d\u{2029}e"), "a b c d e");
        let fits = "🦀".repeat(256);
        assert_eq!(clean(&fits), fits);
        for n in 509..=513 {
            let s = format!("{}🦀🦀end", "閱".repeat(n));
            let short = clean(&s);
            assert!(short.ends_with('…'));
            assert!(short.encode_utf16().count() <= 512);
        }
    }

    const W: usize = 336;
    const H: usize = 108;
    // No windows, global DPI changes or screen capture. Paint the same
    // DirectWrite label into our own top-down bitmap at each pixel scale.
    struct Bitmap {
        dc: HDC,
        image: HBITMAP,
        old: HGDIOBJ,
        bits: *mut u32,
    }
    impl Bitmap {
        unsafe fn new() -> Self {
            OleInitialize(None).unwrap();
            let dc = CreateCompatibleDC(None);
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = W as i32;
            info.bmiHeader.biHeight = -(H as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = std::ptr::null_mut();
            let image =
                CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let old = SelectObject(dc, image.into());
            Self {
                dc,
                image,
                old,
                bits: bits.cast(),
            }
        }
    }
    impl Drop for Bitmap {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.image.into());
                let _ = DeleteDC(self.dc);
                OleUninitialize();
            }
        }
    }

    #[test]
    fn localized_titles_wrap_inside_their_own_area_at_four_scales() {
        unsafe {
            let bitmap = Bitmap::new();
            let mut writer = Writer::new().unwrap();
            for scale in [1., 1.25, 1.5, 2.] {
                let full = bx(6, 5, 150, 44).pixels(scale);
                let first = bx(6, 5, 150, 22).pixels(scale);
                for style in [TabFont::Modern, TabFont::Rounded, TabFont::Classic] {
                    for (size, strong) in [(14., false), (16., true)] {
                        let fmt = Format {
                            style,
                            strong,
                            size: size * scale,
                        };
                        for (text, long) in [
                            ("香港 HK", false),
                            ("香港週末出遊計劃 · Design and reading list", true),
                            ("averylongunbrokenwordwithoutspaces", true),
                        ] {
                            let _ = GdiFlush();
                            bitmap.bits.write_bytes(0, W * H);
                            let wrapped = writer
                                .draw(
                                    bitmap.dc,
                                    full,
                                    label_units(text, &mut [0; 512]),
                                    fmt,
                                    0xffffff,
                                    Some(first),
                                )
                                .unwrap();
                            assert_eq!(wrapped, long, "{style:?} {scale} {text}");
                            let _ = GdiFlush();
                            let mut ink = [0; 2];
                            let pixels = std::slice::from_raw_parts(bitmap.bits, W * H);
                            for (i, pixel) in pixels.iter().copied().enumerate() {
                                if pixel & 0xffffff == 0 {
                                    continue;
                                }
                                let (x, y) = ((i % W) as i32, (i / W) as i32);
                                assert!(
                                    (full.left..full.right).contains(&x)
                                        && (full.top..full.bottom).contains(&y)
                                );
                                assert_eq!(
                                    pixel & 0xffffff,
                                    (pixel & 255) * 0x010101,
                                    "color fringe"
                                );
                                ink[usize::from(y >= first.bottom)] += 1;
                            }
                            assert!(ink[0] > 0);
                            assert_eq!(ink[1] > 0, long, "{style:?} {scale} {text}");
                        }
                    }
                }
            }
            assert!(writer.formats.len() <= 32);
        }
    }
}
