//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Reads and writes picture files with Windows' own codecs. Photos are turned
//! the way their camera was held.

use std::path::Path;

use windows::{
    core::{w, Interface, GUID, HSTRING, PWSTR},
    Win32::{
        Foundation::GENERIC_READ,
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatBmp, GUID_ContainerFormatJpeg,
            GUID_ContainerFormatPng, GUID_ContainerFormatTiff, GUID_WICPixelFormat24bppBGR,
            GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA, IWICBitmapDecoder,
            IWICBitmapFrameDecode, IWICBitmapSource, IWICImagingFactory, WICBitmapCacheOnLoad,
            WICBitmapDitherTypeNone, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant,
            WICBitmapPaletteTypeCustom, WICBitmapTransformFlipHorizontal,
            WICBitmapTransformFlipVertical, WICBitmapTransformOptions, WICBitmapTransformRotate0,
            WICBitmapTransformRotate180, WICBitmapTransformRotate270, WICBitmapTransformRotate90,
            WICDecodeMetadataCacheOnDemand, WICRect,
        },
        System::{
            Com::{
                CoCreateInstance, IStream,
                StructuredStorage::{
                    CreateStreamOnHGlobal, PropVariantToUInt16, PROPBAG2, PROPVARIANT,
                },
                CLSCTX_INPROC_SERVER, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
            },
            Variant::VARIANT,
        },
    },
};

use super::com::ComGuard;
use crate::utils::{Error, Result};

/// Endings of files Windows can read, some with an extension from the Store.
pub const ENDINGS: [&str; 14] = [
    "png", "jpg", "jpeg", "jfif", "bmp", "gif", "ico", "tif", "tiff", "webp", "heic", "heif",
    "avif", "jxr",
];

/// More would fill the memory. Well beyond any camera or screen.
const MOST_PIXELS: u64 = 120_000_000;
const JPEG_QUALITY: f32 = 0.92;

#[derive(Clone, Copy)]
pub enum Source<'a> {
    File(&'a Path),
    /// A whole picture file, already in memory.
    Bytes(&'a [u8]),
}

/// Premultiplied blue, green, red and alpha, from the top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Bmp,
    Tiff,
}

impl Format {
    fn container(self) -> GUID {
        match self {
            Self::Png => GUID_ContainerFormatPng,
            Self::Jpeg => GUID_ContainerFormatJpeg,
            Self::Bmp => GUID_ContainerFormatBmp,
            Self::Tiff => GUID_ContainerFormatTiff,
        }
    }

    fn is_transparent(self) -> bool {
        matches!(self, Self::Png | Self::Tiff)
    }
}

/// The whole picture, with no side longer than `longest`.
pub fn read(source: Source, longest: u32) -> Result<Pixels> {
    with_picture(source, |factory, picture, (width, height)| {
        let scale = (f64::from(longest) / f64::from(width.max(height))).min(1.0);
        let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
        scaled(factory, picture, (fit(width), fit(height)))
    })
}

/// The middle of the picture, in the shape of `size` and then at that size.
pub fn read_cut(source: Source, size: (u32, u32)) -> Result<Pixels> {
    with_picture(source, |factory, picture, own| unsafe {
        let (x, y, width, height) = middle(own, size);
        let part = factory.CreateBitmapClipper()?;
        let rect = WICRect {
            X: x as i32,
            Y: y as i32,
            Width: width as i32,
            Height: height as i32,
        };
        part.Initialize(picture, &rect)?;
        scaled(factory, &part.cast()?, size)
    })
}

/// A picture file with these pixels.
pub fn encode(pixels: &Pixels, format: Format) -> Result<Vec<u8>> {
    let _com = ComGuard::multithreaded();
    // A name, or it would only be let go after COM.
    let factory = factory()?;
    Ok(unsafe { write(&factory, pixels, format) }?)
}

fn factory() -> windows::core::Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// Everything that is read from the picture has to be read by `work`.
fn with_picture(
    source: Source,
    work: impl FnOnce(
        &IWICImagingFactory,
        &IWICBitmapSource,
        (u32, u32),
    ) -> windows::core::Result<Pixels>,
) -> Result<Pixels> {
    let _com = ComGuard::multithreaded();
    let factory = factory()?;
    unsafe {
        let decoder: IWICBitmapDecoder = match source {
            Source::File(path) => factory.CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?,
            Source::Bytes(bytes) => {
                let stream = factory.CreateStream()?;
                stream.InitializeFromMemory(bytes)?;
                factory.CreateDecoderFromStream(
                    &stream,
                    std::ptr::null(),
                    WICDecodeMetadataCacheOnDemand,
                )?
            }
        };
        let frame = decoder.GetFrame(0)?;
        let (width, height) = size_of_picture(&frame.cast()?)?;
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MOST_PIXELS {
            return Err(Error::told("That picture is too large"));
        }
        let picture = upright(&factory, &frame)?;
        let size = size_of_picture(&picture)?;
        Ok(work(&factory, &picture, size)?)
    }
}

fn size_of_picture(picture: &IWICBitmapSource) -> windows::core::Result<(u32, u32)> {
    let (mut width, mut height) = (0, 0);
    unsafe { picture.GetSize(&mut width, &mut height) }?;
    Ok((width, height))
}

/// How to turn a photo whose camera noted this orientation (EXIF, 1 to 8).
fn turn(orientation: u16) -> WICBitmapTransformOptions {
    let both = |a: WICBitmapTransformOptions, b: WICBitmapTransformOptions| {
        WICBitmapTransformOptions(a.0 | b.0)
    };
    match orientation {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => both(
            WICBitmapTransformRotate270,
            WICBitmapTransformFlipHorizontal,
        ),
        6 => WICBitmapTransformRotate90,
        7 => both(WICBitmapTransformRotate90, WICBitmapTransformFlipHorizontal),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

unsafe fn upright(
    factory: &IWICImagingFactory,
    frame: &IWICBitmapFrameDecode,
) -> windows::core::Result<IWICBitmapSource> {
    let orientation = || {
        let mut value = PROPVARIANT::default();
        frame
            .GetMetadataQueryReader()?
            .GetMetadataByName(w!("System.Photo.Orientation"), &mut value)?;
        PropVariantToUInt16(&value)
    };
    // Most pictures say nothing about it, and are upright.
    let turn = turn(orientation().unwrap_or(1));
    if turn == WICBitmapTransformRotate0 {
        return frame.cast();
    }
    // Turning reads it sideways, so it is decoded once and not for every row.
    let whole = factory.CreateBitmapFromSource(frame, WICBitmapCacheOnLoad)?;
    let turned = factory.CreateBitmapFlipRotator()?;
    turned.Initialize(&whole, turn)?;
    turned.cast()
}

fn scaled(
    factory: &IWICImagingFactory,
    picture: &IWICBitmapSource,
    (width, height): (u32, u32),
) -> windows::core::Result<Pixels> {
    unsafe {
        let converted = factory.CreateFormatConverter()?;
        converted.Initialize(
            picture,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&converted, width, height, WICBitmapInterpolationModeFant)?;
        let mut bgra = vec![0; width as usize * height as usize * 4];
        scaler.CopyPixels(std::ptr::null(), width * 4, &mut bgra)?;
        Ok(Pixels {
            width,
            height,
            bgra,
        })
    }
}

/// The largest part in the middle with the shape of `to`: where it begins, and
/// its size.
fn middle((width, height): (u32, u32), to: (u32, u32)) -> (u32, u32, u32, u32) {
    let scale = |a: u32, b: u32, c: u32| (u64::from(a) * u64::from(b) / u64::from(c.max(1))) as u32;
    let wide = scale(height, to.0, to.1).clamp(1, width.max(1));
    let high = scale(width, to.1, to.0).clamp(1, height.max(1));
    ((width - wide) / 2, (height - high) / 2, wide, high)
}

/// As it would look on paper: blue, green and red.
fn on_white(bgra: &[u8]) -> Vec<u8> {
    bgra.chunks_exact(4)
        .flat_map(|pixel| [0, 1, 2].map(|part| pixel[part].saturating_add(255 - pixel[3])))
        .collect()
}

unsafe fn write(
    factory: &IWICImagingFactory,
    pixels: &Pixels,
    format: Format,
) -> windows::core::Result<Vec<u8>> {
    let &Pixels {
        width,
        height,
        ref bgra,
    } = pixels;
    let solid = !format.is_transparent() || bgra.chunks_exact(4).all(|pixel| pixel[3] == 255);
    let source: IWICBitmapSource = if solid {
        let (kind, row) = (&GUID_WICPixelFormat24bppBGR, width * 3);
        factory
            .CreateBitmapFromMemory(width, height, kind, row, &on_white(bgra))?
            .cast()?
    } else {
        let (kind, row) = (&GUID_WICPixelFormat32bppPBGRA, width * 4);
        let whole = factory.CreateBitmapFromMemory(width, height, kind, row, bgra)?;
        let straight = factory.CreateFormatConverter()?;
        straight.Initialize(
            &whole,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        straight.cast()?
    };
    let stream = CreateStreamOnHGlobal(Default::default(), true)?;
    let encoder = factory.CreateEncoder(&format.container(), std::ptr::null())?;
    encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
    let (mut frame, mut options) = (None, None);
    encoder.CreateNewFrame(&mut frame, &mut options)?;
    let frame = frame.ok_or_else(windows::core::Error::empty)?;
    if let (Format::Jpeg, Some(options)) = (format, &options) {
        let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
        let quality = PROPBAG2 {
            pstrName: PWSTR(name.as_mut_ptr()),
            ..Default::default()
        };
        options.Write(1, &quality, &VARIANT::from(JPEG_QUALITY))?;
    }
    frame.Initialize(options.as_ref())?;
    frame.SetSize(width, height)?;
    frame.WriteSource(&source, std::ptr::null())?;
    frame.Commit()?;
    encoder.Commit()?;
    all_of(&stream)
}

unsafe fn all_of(stream: &IStream) -> windows::core::Result<Vec<u8>> {
    let mut about = STATSTG::default();
    stream.Stat(&mut about, STATFLAG_NONAME)?;
    stream.Seek(0, STREAM_SEEK_SET, None)?;
    let mut bytes = vec![0; about.cbSize as usize];
    let mut read = 0;
    stream
        .Read(
            bytes.as_mut_ptr().cast(),
            bytes.len() as u32,
            Some(&mut read),
        )
        .ok()?;
    bytes.truncate(read as usize);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half transparent red beside solid blue.
    fn sample() -> Pixels {
        Pixels {
            width: 2,
            height: 1,
            bgra: vec![0, 0, 128, 128, 255, 0, 0, 255],
        }
    }

    #[test]
    fn every_format_can_be_read_back() {
        for format in [Format::Png, Format::Jpeg, Format::Bmp, Format::Tiff] {
            let bytes = encode(&sample(), format).unwrap();
            let back = read(Source::Bytes(&bytes), 100).unwrap();
            assert_eq!((back.width, back.height), (2, 1), "{format:?}");
            assert_eq!(back.bgra[3] < 255, format.is_transparent(), "{format:?}");
        }
        assert!(read(Source::Bytes(b"<html>not a picture</html>"), 100).is_err());
    }

    #[test]
    fn a_cut_has_exactly_the_size_asked_for() {
        let wide = Pixels {
            width: 300,
            height: 100,
            bgra: [[9, 9, 9, 255]; 30_000].concat(),
        };
        let png = encode(&wide, Format::Png).unwrap();
        let cut = read_cut(Source::Bytes(&png), (64, 36)).unwrap();
        assert_eq!(
            (cut.width, cut.height, cut.bgra.len()),
            (64, 36, 64 * 36 * 4)
        );
        assert_eq!(middle((300, 100), (16, 9)), (61, 0, 177, 100));
        assert_eq!(middle((100, 300), (16, 9)), (0, 122, 100, 56));
        assert_eq!(middle((1920, 1080), (3840, 2160)), (0, 0, 1920, 1080));
    }

    #[test]
    fn transparent_parts_become_white_on_paper() {
        assert_eq!(
            on_white(&[0, 0, 0, 0, 10, 20, 30, 255]),
            [255, 255, 255, 10, 20, 30]
        );
        assert_eq!(on_white(&[0, 0, 128, 128]), [127, 127, 255]);
    }

    #[test]
    fn photos_are_turned_upright() {
        assert_eq!(turn(1), WICBitmapTransformRotate0);
        assert_eq!(turn(6), WICBitmapTransformRotate90);
        assert_eq!(turn(8), WICBitmapTransformRotate270);
        assert_eq!(turn(99), WICBitmapTransformRotate0);
    }
}
