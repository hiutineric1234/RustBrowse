//! Capture only the synthetic window and its explicitly provided fixture surfaces.
use super::*;
use std::io::{Seek, SeekFrom};

// DirectComposition draws outside the host's GDI surface. Only request the
// local fixture from WebView2, and wait for the asynchronous PNG writer to
// finish before comparing pixel sizes or combining it with the native frame.
pub(super) fn preview_size(path: &Path) -> Option<(i32, i32)> {
    read_dimensions(File::open(path).ok()?)
}

fn read_dimensions(mut png: impl Read + Seek) -> Option<(i32, i32)> {
    let mut head = [0; 24];
    let mut tail = [0; 12];
    png.read_exact(&mut head).ok()?;
    if &head[..16] != b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR" {
        return None;
    }
    png.seek(SeekFrom::End(-12)).ok()?;
    png.read_exact(&mut tail).ok()?;
    if &tail != b"\0\0\0\0IEND\xaeB\x60\x82" {
        return None;
    }
    let width = i32::from_be_bytes(head[16..20].try_into().ok()?);
    let height = i32::from_be_bytes(head[20..24].try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

impl Probe {
    // Allow one device pixel of rounding at fractional Windows scaling.
    pub(super) fn ready_preview(
        &mut self,
        app: &App,
        path: &Path,
        bounds: RECT,
    ) -> Option<(i32, i32)> {
        let (w, h) = preview_size(path)?;
        if (w - (bounds.right - bounds.left)).abs() > 1
            || (h - (bounds.bottom - bounds.top)).abs() > 1
        {
            self.end(
                app,
                &format!("FAIL WebView2 image {w}x{h}, expected {bounds:?}"),
            );
            return None;
        }
        Some((w, h))
    }
}

pub(super) unsafe fn capture(hwnd: HWND, path: &Path) {
    capture_surfaces(hwnd, path, &[]);
}
pub(super) unsafe fn capture_surfaces(hwnd: HWND, path: &Path, surfaces: &[(RECT, PathBuf)]) {
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    let w = r.right;
    let h = r.bottom;
    if w < 1 || h < 1 {
        return;
    }
    let src = GetDC(Some(hwnd));
    let dst = CreateCompatibleDC(Some(src));
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut ptr = std::ptr::null_mut();
    if let Ok(img) = CreateDIBSection(Some(src), &info, DIB_RGB_COLORS, &mut ptr, None, 0) {
        let prev = SelectObject(dst, img.into());
        let _ = BitBlt(dst, 0, 0, w, h, Some(src), 0, 0, SRCCOPY);
        if !surfaces.is_empty() {
            use windows::Win32::Graphics::GdiPlus::*;
            let mut graphics = std::ptr::null_mut();
            if GdipCreateFromHDC(dst, &mut graphics) == Ok {
                for (rect, file) in surfaces {
                    let mut preview = std::ptr::null_mut();
                    if GdipLoadImageFromFile(&HSTRING::from(file.as_os_str()), &mut preview) == Ok {
                        GdipDrawImageRectI(
                            graphics,
                            preview,
                            rect.left,
                            rect.top,
                            rect.right - rect.left,
                            rect.bottom - rect.top,
                        );
                        GdipDisposeImage(preview);
                    }
                }
                GdipDeleteGraphics(graphics);
            }
        }
        let _ = GdiFlush();
        if let Ok(mut out) = File::create(path) {
            let _ = out.write_all(b"BM");
            for v in [
                54 + w * h * 4,
                0,
                54,
                40,
                w,
                h,
                0x00200001,
                0,
                w * h * 4,
                0,
                0,
                0,
                0,
            ] {
                let _ = out.write_all(&v.to_le_bytes());
            }
            let _ = out.write_all(std::slice::from_raw_parts(
                ptr.cast::<u8>(),
                (w * h * 4) as usize,
            ));
        }
        SelectObject(dst, prev);
        let _ = DeleteObject(img.into());
    }
    let _ = DeleteDC(dst);
    ReleaseDC(Some(hwnd), src);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn wait_for_png_end_chunk_and_positive_dimensions() {
        // A literal IEND in the middle of a still-open file isn't the footer.
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x04\x00\0\0\x03\x00IEND".to_vec();
        assert_eq!(read_dimensions(Cursor::new(&bytes)), None);
        bytes.extend_from_slice(b"\0\0\0\0IEND\xaeB\x60\x82");
        assert_eq!(read_dimensions(Cursor::new(&bytes)), Some((1024, 768)));
        bytes[18] = 0;
        assert_eq!(read_dimensions(Cursor::new(&bytes)), None);
        bytes[16] = 255;
        assert_eq!(read_dimensions(Cursor::new(&bytes)), None);
    }
}
