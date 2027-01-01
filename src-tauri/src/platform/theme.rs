//! The user's Windows theme and wallpaper.

use std::{
    env,
    path::{Path, PathBuf},
    time::SystemTime,
};

use windows::{
    core::HSTRING,
    Win32::{
        Foundation::GENERIC_READ,
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat24bppBGR, IWICImagingFactory,
            WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
            WICDecodeMetadataCacheOnDemand,
        },
        System::Com::{CoCreateInstance, CLSCTX_ALL},
        UI::Shell::{DesktopWallpaper, IDesktopWallpaper},
    },
};

use super::{
    com::{take_string, ComGuard},
    registry, screen,
};
use crate::utils::{color, Result};

pub(super) const PERSONALIZE: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
/// Enough to judge colours by.
const SAMPLE_PX: u32 = 72;

/// Settings > Personalisation > Colours > Choose your default Windows mode,
/// which is the one the taskbar follows.
pub fn is_light() -> bool {
    registry::number(PERSONALIZE, "SystemUsesLightTheme").unwrap_or(0) != 0
}

/// Settings > Personalisation > Colours > Transparency effects.
pub fn has_transparency() -> bool {
    registry::number(PERSONALIZE, "EnableTransparency").unwrap_or(1) != 0
}

#[derive(Clone, Debug, PartialEq)]
enum Background {
    Picture(PathBuf, Option<SystemTime>),
    Plain([u8; 3]),
}

/// Remembers the answer, because decoding a large picture takes a while.
#[derive(Default)]
pub struct WallpaperColor {
    source: Option<Background>,
    color: Option<String>,
    pub light_bottom: Option<bool>,
}

// Estimate contrast at the dock using the bottom eighth of the cached sample.
// At relative luminance ~0.179 black and white have equal contrast.
fn light_bottom(bgr: &[u8]) -> bool {
    let strip = &bgr[bgr.len() - bgr.len() / 8..];
    let sum: f32 = strip
        .chunks_exact(3)
        .map(|p| color::luminance([p[2], p[1], p[0]]))
        .sum();
    sum > 0.179 * (strip.len() / 3) as f32
}

impl WallpaperColor {
    /// `None` for a black-and-white picture.
    pub fn color(&self) -> Option<String> {
        self.color.clone()
    }

    /// Looks at the wallpaper behind the dock, if it changed.
    pub fn refresh(&mut self, display: Option<&str>) {
        let _com = ComGuard::new();
        let source = match current(display) {
            Ok(source) => source,
            Err(error) => return log::warn!("Could not find the wallpaper: {error}"),
        };
        if self.source.as_ref() == Some(&source) {
            return;
        }
        (self.color, self.light_bottom) = match &source {
            Background::Plain(color) => (
                color::accent([*color].into_iter()),
                Some(color::luminance(*color) > 0.179),
            ),
            Background::Picture(path, _) => match sample(path) {
                Ok(pixels) => (
                    color::accent(pixels.chunks_exact(3).map(|p| [p[2], p[1], p[0]])),
                    Some(light_bottom(&pixels)),
                ),
                Err(error) => {
                    log::warn!("Could not read the wallpaper: {error}");
                    (None, None)
                }
            },
        };
        self.source = Some(source);
    }
}

fn current(display: Option<&str>) -> Result<Background> {
    let displays = screen::displays();
    let display = screen::choose(&displays, display).map(|display| HSTRING::from(&display.id));
    let (picture, plain) = unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let picture = display.and_then(|id| desktop.GetWallpaper(&id).ok());
        let [red, green, blue, _] = desktop.GetBackgroundColor()?.0.to_le_bytes();
        (picture.and_then(take_string), [red, green, blue])
    };
    let Some(picture) = picture.map(PathBuf::from) else {
        return Ok(Background::Plain(plain));
    };
    // Windows keeps its own copy, which outlives the original file.
    let picture = Some(picture)
        .filter(|path| path.is_file())
        .or_else(|| {
            let copy = "Microsoft\\Windows\\Themes\\TranscodedWallpaper";
            Some(Path::new(&env::var_os("APPDATA")?).join(copy))
        })
        .unwrap_or_default();
    let changed = picture.metadata().and_then(|file| file.modified()).ok();
    Ok(Background::Picture(picture, changed))
}

/// A tiny version of the picture, as blue, green and red bytes.
fn sample(path: &Path) -> Result<Vec<u8>> {
    let mut pixels = vec![0; (SAMPLE_PX * SAMPLE_PX * 3) as usize];
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL)?;
        let picture = factory
            .CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?
            .GetFrame(0)?;
        let small = factory.CreateBitmapScaler()?;
        small.Initialize(
            &picture,
            SAMPLE_PX,
            SAMPLE_PX,
            WICBitmapInterpolationModeFant,
        )?;
        let converted = factory.CreateFormatConverter()?;
        converted.Initialize(
            &small,
            &GUID_WICPixelFormat24bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        converted.CopyPixels(std::ptr::null(), SAMPLE_PX * 3, &mut pixels)?;
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_follows_the_bottom_of_the_picture_in_bgr_order() {
        let mut pixels = [255; 24];
        pixels[21..].copy_from_slice(&[255, 0, 0]);
        assert!(!light_bottom(&pixels));
        pixels[..21].fill(0);
        pixels[21..].copy_from_slice(&[0, 0, 255]);
        assert!(light_bottom(&pixels));
    }

    #[test]
    fn samples_a_known_picture_without_using_the_desktop() {
        let _com = ComGuard::new();
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/128x128.png");
        let pixels = sample(&picture).unwrap();
        assert_eq!(pixels.len(), (SAMPLE_PX * SAMPLE_PX * 3) as usize);
        assert!(pixels.iter().any(|&byte| byte != 0));
    }

    #[test]
    #[ignore = "Windows integration: requires a desktop and access to its current wallpaper"]
    fn reads_the_wallpaper_of_this_computer() {
        let mut wallpaper = WallpaperColor::default();
        wallpaper.refresh(None);
        assert!(wallpaper.source.is_some());
        if let Some(Background::Picture(path, _)) = &wallpaper.source {
            let _com = ComGuard::new();
            // A black picture is valid. Decoding errors must still fail the test.
            let pixels = sample(path).unwrap();
            assert_eq!(pixels.len(), (SAMPLE_PX * SAMPLE_PX * 3) as usize);
            assert_eq!(
                wallpaper.color(),
                color::accent(pixels.chunks_exact(3).map(|p| [p[2], p[1], p[0]]))
            );
        }
    }
}
