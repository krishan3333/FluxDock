//! Extracts application icons from the shell as PNG images.

use std::{ffi::c_void, mem::size_of, thread, time::Duration};

use windows::{
    core::{Interface, HRESULT},
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::{
            DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
        },
        UI::{
            Shell::{IShellItemImageFactory, SIIGBF, SIIGBF_ICONONLY, SIIGBF_THUMBNAILONLY},
            WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO},
        },
    },
};

use super::{com::ComGuard, identity::shell_item};
use crate::{
    applications::LaunchTarget,
    utils::{Error, Result},
};

/// Covers a magnified icon at 200% display scaling.
const SIZE_PX: i32 = 96;
/// Enough for the preview of a file on a large screen.
const PICTURE_PX: i32 = 1024;
/// The largest size many older programs have.
const SMALL_SIZE_PX: i32 = 48;

/// "The data necessary to complete this operation is not yet available."
const PENDING: HRESULT = HRESULT(0x8000_000A_u32 as i32);
const PENDING_RETRIES: u32 = 30;
const PENDING_DELAY: Duration = Duration::from_millis(100);

/// Straight RGBA, from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Picture {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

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
    let (mut width, mut height, mut pixels) =
        read_pixels(&Bitmap(image(&factory, SIZE_PX, SIIGBF_ICONONLY)?))?;
    if is_framed(width as usize, height as usize, &pixels) {
        let small = Bitmap(image(&factory, SMALL_SIZE_PX, SIIGBF_ICONONLY)?);
        (width, height, pixels) = read_pixels(&small)?;
    }
    to_straight_rgba(&mut pixels);
    encode(&Picture {
        width,
        height,
        pixels,
    })
}

/// Fails for files that only have an icon.
pub fn picture_png(target: &LaunchTarget) -> Result<Vec<u8>> {
    let _com = ComGuard::new();
    let factory: IShellItemImageFactory = shell_item(target)?.cast()?;
    let bitmap = Bitmap(image(&factory, PICTURE_PX, SIIGBF_THUMBNAILONLY)?);
    let (width, height, mut pixels) = read_pixels(&bitmap)?;
    to_straight_rgba(&mut pixels);
    encode(&Picture {
        width,
        height,
        pixels,
    })
}

pub(super) fn encode(picture: &Picture) -> Result<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&picture.pixels)?;
    Ok(png)
}

/// Reads an icon that is already loaded, also one of another program.
pub(super) fn from_handle(icon: HICON) -> Result<Picture> {
    let mut parts = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut parts) }?;
    let (color, mask) = (Bitmap(parts.hbmColor), Bitmap(parts.hbmMask));
    if color.0.is_invalid() {
        return Err(Error::Icon("it has no colours".into()));
    }
    let (width, height, mut pixels) = read_pixels(&color)?;
    let (_, _, mask) = read_pixels(&mask)?;
    apply_mask(&mut pixels, &mask);
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

/// Unlike the shell's bitmaps, icons store straight colours. Old ones have no
/// alpha channel, but a mask that is white where they are transparent.
fn apply_mask(pixels: &mut [u8], mask: &[u8]) {
    let masked = pixels.chunks_exact(4).all(|pixel| pixel[3] == 0);
    for (pixel, mask) in pixels.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
        pixel.swap(0, 2);
        if masked {
            pixel[3] = if mask[0] == 0 { 255 } else { 0 };
        }
    }
}

/// The shell answers "pending" while it is still reading an icon for the first
/// time, so it is asked again for a moment.
fn image(
    factory: &IShellItemImageFactory,
    size: i32,
    kind: SIIGBF,
) -> windows::core::Result<HBITMAP> {
    let size = SIZE { cx: size, cy: size };
    for _ in 0..PENDING_RETRIES {
        match unsafe { factory.GetImage(size, kind) } {
            Err(error) if error.code() == PENDING => thread::sleep(PENDING_DELAY),
            result => return result,
        }
    }
    unsafe { factory.GetImage(size, kind) }
}

/// The shell puts icons that are too small for the requested size in the middle
/// of a thin box: a line all around with nothing just inside it.
fn is_framed(width: usize, height: usize, pixels: &[u8]) -> bool {
    let visible = |x: usize, y: usize| pixels[(y * width + x) * 4 + 3] != 0;
    let ring = |inset: usize| {
        let (right, bottom) = (width - 1 - inset, height - 1 - inset);
        let rows = (inset..=right).flat_map(move |x| [(x, inset), (x, bottom)]);
        let columns = (inset..=bottom).flat_map(move |y| [(inset, y), (right, y)]);
        rows.chain(columns)
    };
    width > 16
        && height > 16
        && ring(0).all(|(x, y)| visible(x, y))
        && ring(4).all(|(x, y)| !visible(x, y))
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
    fn icons_use_their_mask_only_without_alpha() {
        let mask = [255, 255, 255, 0, 0, 0, 0, 0];
        let mut old = [1, 2, 3, 0, 4, 5, 6, 0];
        apply_mask(&mut old, &mask);
        assert_eq!(old, [3, 2, 1, 0, 6, 5, 4, 255]);
        let mut new = [1, 2, 3, 128, 4, 5, 6, 0];
        apply_mask(&mut new, &mask);
        assert_eq!(new, [3, 2, 1, 128, 6, 5, 4, 0]);
    }

    #[test]
    fn reads_a_loaded_icon() {
        use windows::Win32::UI::WindowsAndMessaging::{LoadIconW, IDI_APPLICATION};
        let picture = from_handle(unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap()).unwrap();
        assert!(picture.pixels.chunks_exact(4).any(|pixel| pixel[3] > 200));
        assert!(encode(&picture).unwrap().starts_with(b"\x89PNG"));
    }

    #[test]
    fn recognises_the_box_around_small_icons() {
        let draw = |shows: fn(usize, usize) -> bool| -> Vec<u8> {
            let pixel = |i: usize| [0, 0, 0, if shows(i % 96, i / 96) { 90 } else { 0 }];
            (0..96 * 96).flat_map(pixel).collect()
        };
        let boxed = draw(|x, y| {
            [0, 95].contains(&x)
                || [0, 95].contains(&y)
                || (24..72).contains(&x) && (24..72).contains(&y)
        });
        assert!(is_framed(96, 96, &boxed));
        assert!(!is_framed(96, 96, &draw(|_, _| true)));
        assert!(!is_framed(96, 96, &draw(|x, y| x > 10 && y > 10)));
    }

    #[test]
    fn extracts_a_real_icon() {
        let explorer = std::path::Path::new(&std::env::var("WINDIR").unwrap()).join("explorer.exe");
        let png = icon_png(&LaunchTarget::Executable(explorer)).unwrap();
        assert!(png.starts_with(b"\x89PNG") && png.len() > 500);
    }
}
