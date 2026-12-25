//! Extracts application icons from the shell as PNG images.

use std::{ffi::c_void, mem::size_of};

use windows::{
    core::Interface,
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::{
            DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
        },
        UI::Shell::{IShellItemImageFactory, SIIGBF_ICONONLY},
    },
};

use super::{com::ComGuard, identity::shell_item};
use crate::{applications::LaunchTarget, utils::Result};

/// Covers a magnified icon at 200% display scaling.
const SIZE_PX: i32 = 96;

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

pub fn icon_png(target: &LaunchTarget) -> Result<Vec<u8>> {
    let _com = ComGuard::new();
    let factory: IShellItemImageFactory = shell_item(target)?.cast()?;
    let size = SIZE {
        cx: SIZE_PX,
        cy: SIZE_PX,
    };
    let bitmap = Bitmap(unsafe { factory.GetImage(size, SIIGBF_ICONONLY) }?);
    let (width, height, mut pixels) = read_pixels(&bitmap)?;
    to_straight_rgba(&mut pixels);

    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&pixels)?;
    Ok(png)
}

/// Reads a bitmap as top-down BGRA.
fn read_pixels(bitmap: &Bitmap) -> Result<(u32, u32, Vec<u8>)> {
    let mut details = BITMAP::default();
    let read = unsafe {
        GetObjectW(
            bitmap.0.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut details).cast::<c_void>()),
        )
    };
    if read == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    let (width, height) = (details.bmWidth, details.bmHeight.abs());
    let mut info = BITMAPINFO {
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
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let lines = unsafe {
        let screen = GetDC(None);
        let lines = GetDIBits(
            screen,
            bitmap.0,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        lines
    };
    if lines == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    Ok((width as u32, height as u32, pixels))
}

/// Converts premultiplied BGRA, which the shell returns, to the straight RGBA
/// that PNG stores.
fn to_straight_rgba(pixels: &mut [u8]) {
    // Very old icons have no alpha channel at all.
    let opaque = pixels.chunks_exact(4).all(|pixel| pixel[3] == 0);
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        match pixel[3] {
            _ if opaque => pixel[3] = 255,
            0 | 255 => {}
            alpha => {
                for channel in &mut pixel[..3] {
                    let straight = u32::from(*channel) * 255 / u32::from(alpha);
                    *channel = straight.min(255) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_premultiplied_bgra() {
        let mut pixels = [0, 0, 64, 128, 10, 20, 30, 255];
        to_straight_rgba(&mut pixels);
        assert_eq!(pixels, [127, 0, 0, 128, 30, 20, 10, 255]);
    }

    #[test]
    fn icons_without_alpha_become_opaque() {
        let mut pixels = [1, 2, 3, 0, 4, 5, 6, 0];
        to_straight_rgba(&mut pixels);
        assert_eq!(pixels, [3, 2, 1, 255, 6, 5, 4, 255]);
    }

    #[test]
    fn extracts_a_real_icon() {
        let explorer = std::path::Path::new(&std::env::var("WINDIR").unwrap()).join("explorer.exe");
        let png = icon_png(&LaunchTarget::Executable(explorer)).unwrap();
        assert!(png.starts_with(b"\x89PNG") && png.len() > 500);
    }
}
