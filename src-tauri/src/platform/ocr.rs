//! Reads the text in a picture with Windows' own recognition, on this computer.

use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};

use super::{
    com::ComGuard,
    picture::{self, Source},
};
use crate::utils::{Error, Result};

/// Small letters are easier to read when the picture is larger than this.
const LARGE_ENOUGH: u32 = 900;

/// The lines of text, in the languages the user has set up in Windows. Blocks.
pub fn read(source: Source) -> Result<Vec<String>> {
    let _com = ComGuard::multithreaded();
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| {
        Error::told("Windows cannot read text in your language yet. Add its text recognition in Windows' language settings")
    })?;
    let longest = OcrEngine::MaxImageDimension()?;
    let mut pixels = picture::read(source, longest)?;
    let side = pixels.width.max(pixels.height);
    if side < LARGE_ENOUGH {
        let size = (pixels.width * 2, pixels.height * 2);
        pixels = picture::read_cut(source, size)?;
    }
    // On white, or dark letters on nothing would be black on black.
    for pixel in pixels.bgra.chunks_exact_mut(4) {
        let missing = 255 - pixel[3];
        pixel
            .iter_mut()
            .for_each(|part| *part = part.saturating_add(missing));
    }
    let writer = DataWriter::new()?;
    writer.WriteBytes(&pixels.bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        pixels.width as i32,
        pixels.height as i32,
    )?;
    let found = engine.RecognizeAsync(&bitmap)?.join()?.Lines()?;
    let mut lines = Vec::new();
    for index in 0..found.Size()? {
        lines.push(found.GetAt(index)?.Text()?.to_string());
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use windows::{
        core::w,
        Win32::{
            Foundation::{COLORREF, RECT},
            Graphics::Gdi::{
                CreateFontW, DeleteObject, DrawTextW, SelectObject, SetBkMode, SetTextColor,
                ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_LEFT,
                OUT_DEFAULT_PRECIS, TRANSPARENT,
            },
        },
    };

    use super::*;
    use crate::platform::{
        capture::Canvas,
        picture::{Format, Pixels},
    };

    #[test]
    #[ignore = "needs a language whose text Windows can read"]
    fn reads_what_is_written() {
        let mut canvas = Canvas::new(520, 120).unwrap();
        canvas.bytes().fill(255);
        unsafe {
            let font = CreateFontW(
                -32,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let before = SelectObject(canvas.dc, font.into());
            SetBkMode(canvas.dc, TRANSPARENT);
            SetTextColor(canvas.dc, COLORREF(0));
            let mut text: Vec<u16> = "Boarding pass\nGate 12, seat 14".encode_utf16().collect();
            let mut area = RECT {
                left: 16,
                top: 10,
                right: 510,
                bottom: 118,
            };
            DrawTextW(canvas.dc, &mut text, &mut area, DT_LEFT);
            SelectObject(canvas.dc, before);
            let _ = DeleteObject(font.into());
        }
        let mut bgra = canvas.bytes().to_vec();
        bgra.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
        let pixels = Pixels {
            width: 520,
            height: 120,
            bgra,
        };
        let png = picture::encode(&pixels, Format::Png).unwrap();
        let lines = read(Source::Bytes(&png)).unwrap();
        assert_eq!(lines, ["Boarding pass", "Gate 12, seat 14"]);
    }
}
