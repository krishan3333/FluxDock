//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Takes pictures of the screen.

use std::path::PathBuf;

use windows::{
    core::Error as NativeError,
    Win32::{
        Graphics::Gdi::{
            BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
            ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
            DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, SRCCOPY,
        },
        UI::{
            Shell::{FOLDERID_Screenshots, SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY},
            WindowsAndMessaging::{
                GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
                SM_YVIRTUALSCREEN,
            },
        },
    },
};

use super::{com::take_string, picture::Pixels};
use crate::utils::{Error, Result};

/// Everything the displays showed at one moment.
pub struct Screen {
    /// Where its top left corner is; displays can lie left of or above the first.
    pub left: i32,
    pub top: i32,
    pub pixels: Pixels,
}

/// A bitmap in memory that can be drawn on, both by Windows and by hand.
pub(super) struct Canvas {
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u8,
    length: usize,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> windows::core::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // Negative means top-down.
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .inspect_err(|_| {
                    let _ = DeleteDC(dc);
                })?;
            Ok(Self {
                dc,
                bitmap,
                before: SelectObject(dc, bitmap.into()),
                bits: bits.cast(),
                length: width as usize * height as usize * 4,
            })
        }
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: the section holds this many bytes for as long as it lives, and
        // Windows is done drawing after the flush.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.length)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// All displays together, as they are now.
pub fn screen() -> Result<Screen> {
    let number = |what| unsafe { GetSystemMetrics(what) };
    let (left, top) = (number(SM_XVIRTUALSCREEN), number(SM_YVIRTUALSCREEN));
    let (width, height) = (number(SM_CXVIRTUALSCREEN), number(SM_CYVIRTUALSCREEN));
    if width <= 0 || height <= 0 {
        return Err(Error::Refused);
    }
    let mut canvas = Canvas::new(width, height)?;
    unsafe {
        let source = GetDC(None);
        let copied = BitBlt(
            canvas.dc,
            0,
            0,
            width,
            height,
            Some(source),
            left,
            top,
            SRCCOPY | CAPTUREBLT,
        );
        ReleaseDC(None, source);
        copied?;
    }
    let mut bgra = canvas.bytes().to_vec();
    // Windows leaves anything in the fourth byte.
    bgra.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
    Ok(Screen {
        left,
        top,
        pixels: Pixels {
            width: width as u32,
            height: height as u32,
            bgra,
        },
    })
}

/// Where Windows and its Snipping Tool keep screenshots.
pub fn folder() -> Result<PathBuf> {
    let path = unsafe { SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, None) }?;
    let path = take_string(path).ok_or_else(NativeError::empty)?;
    Ok(path.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "looks at the real screen, and keeps nothing"]
    fn sees_the_screen() {
        let screen = screen().unwrap();
        let pixels = &screen.pixels;
        assert_eq!(
            pixels.bgra.len(),
            pixels.width as usize * pixels.height as usize * 4
        );
        assert!(folder().unwrap().is_absolute());
    }
}
