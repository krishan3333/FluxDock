//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Draws the pages of a PDF, which Windows can do by itself.

use std::{
    fs,
    path::{Path, PathBuf},
};

use windows::{
    core::{Error as NativeError, HSTRING},
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Storage::{
        StorageFile,
        Streams::{DataReader, InMemoryRandomAccessStream},
    },
    Win32::{
        Foundation::ERROR_WRONG_PASSWORD,
        Graphics::Imaging::{CLSID_WICJpegEncoder, CLSID_WICPngEncoder},
    },
};

use super::com::ComGuard;
use crate::tools::{failed, Halt, Job, Step, To, LOCKED};

/// Pages are measured at 96 points to the inch and drawn at 200.
const SCALE: f32 = 200.0 / 96.0;
/// Posters would fill the memory.
const LONGEST: f32 = 6000.0;

fn why(error: &NativeError) -> Halt {
    if error.code() == ERROR_WRONG_PASSWORD.to_hresult() {
        Halt::Failed(LOCKED.into())
    } else {
        failed("That PDF cannot be read", error)
    }
}

fn open(file: &Path) -> Step<PdfDocument> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(file)).and_then(|file| file.join());
    let document = file
        .and_then(|file| PdfDocument::LoadFromFileAsync(&file)?.join())
        .map_err(|error| why(&error))?;
    Ok(document)
}

/// Whether it opens without a password.
pub fn check(file: &Path) -> Step<()> {
    let _com = ComGuard::multithreaded();
    open(file).map(drop)
}

fn size(width: f32, height: f32) -> (u32, u32) {
    let scale = SCALE.min(LONGEST / width.max(height).max(1.0));
    let side = |side: f32| (side * scale).round().max(1.0) as u32;
    (side(width), side(height))
}

fn page(document: &PdfDocument, index: u32, to: To) -> windows::core::Result<Vec<u8>> {
    let page = document.GetPage(index)?;
    let own = page.Size()?;
    let (width, height) = size(own.Width, own.Height);
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth(width)?;
    options.SetDestinationHeight(height)?;
    options.SetBitmapEncoderId(if to == To::Jpg {
        CLSID_WICJpegEncoder
    } else {
        CLSID_WICPngEncoder
    })?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .join()?;
    let length = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(length)?.join()?;
    let mut bytes = vec![0; length as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Draws every page into this folder.
pub fn draw(file: &Path, to: To, folder: &Path, job: Job) -> Step<Vec<PathBuf>> {
    let _com = ComGuard::multithreaded();
    let document = open(file)?;
    let count = document.PageCount().map_err(|error| why(&error))?;
    (0..count)
        .map(|index| {
            job.check()?;
            let path = folder.join(format!("page{index}.{}", to.ending()));
            let bytes = page(&document, index, to).map_err(|error| why(&error))?;
            fs::write(&path, bytes)
                .map_err(|error| failed("There is no room for the pictures", error))?;
            job.tell((index + 1) as f32 / count as f32);
            Ok(path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_sharp_but_posters_have_a_limit() {
        // A4.
        assert_eq!(size(793.7, 1122.5), (1654, 2339));
        assert_eq!(size(10_000.0, 5_000.0), (6000, 3000));
        assert_eq!(size(0.0, 0.0), (1, 1));
    }
}
