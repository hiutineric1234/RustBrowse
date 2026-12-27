//! Accept only a small PNG stream supplied by the current WebView. GDI+
//! requires the stream to stay alive for the entire lifetime of the image.
use super::*;
use windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG};

pub(crate) struct SiteIcon {
    image: *mut GpImage,
    _stream: IStream,
}

impl SiteIcon {
    pub(crate) fn from_stream(stream: IStream) -> Option<Self> {
        unsafe {
            let mut info = STATSTG::default();
            stream.Stat(&mut info, STATFLAG_NONAME).ok()?;
            if !(1..=256 * 1024).contains(&info.cbSize) {
                return None;
            }
            let mut bitmap = null_mut();
            if GdipCreateBitmapFromStream(&stream, &mut bitmap) != Ok || bitmap.is_null() {
                return None;
            }
            let icon = Self {
                image: bitmap.cast(),
                _stream: stream,
            };
            let (mut w, mut h) = (0, 0);
            (GdipGetImageWidth(icon.image, &mut w) == Ok
                && GdipGetImageHeight(icon.image, &mut h) == Ok
                && (1..=256).contains(&w)
                && (1..=256).contains(&h))
            .then_some(icon)
        }
    }
    pub(crate) fn draw(&self, canvas: &Canvas, area: Area) {
        unsafe {
            GdipDrawImageRectI(canvas.g, self.image, area.x, area.y, area.w, area.h);
        }
    }
}
impl Drop for SiteIcon {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.image);
        }
    }
}
