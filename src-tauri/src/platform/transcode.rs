//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Turns sound and video into other formats with Windows' own converter.

use std::{
    path::Path,
    sync::mpsc::{channel, RecvTimeoutError},
};

use windows::{
    core::HSTRING,
    Media::{
        MediaProperties::{
            AudioEncodingQuality, MediaEncodingProfile, VideoEncodingProperties,
            VideoEncodingQuality,
        },
        Transcoding::{MediaTranscoder, TranscodeFailureReason},
    },
    Storage::StorageFile,
};
use windows_future::{
    AsyncActionProgressHandler, AsyncActionWithProgressCompletedHandler, AsyncStatus,
};

use super::com::ComGuard;
use crate::tools::{failed, Halt, Job, Step, To, LOOK};

const SMALL_SIDE: f64 = 720.0;
const PROBLEM: &str = "This file could not be converted";

/// `exact` when the size and the rest will be set afterwards. `Auto`, which takes
/// them from the film, gives nothing that can be changed.
fn profile(to: To, exact: bool) -> windows::core::Result<MediaEncodingProfile> {
    let sound = AudioEncodingQuality::High;
    match to {
        To::Mp3 => MediaEncodingProfile::CreateMp3(sound),
        To::M4a => MediaEncodingProfile::CreateM4a(sound),
        To::Flac => MediaEncodingProfile::CreateFlac(sound),
        To::Mp4 if exact => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p),
        To::Mp4 => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Auto),
        To::Mp4Small => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD720p),
        _ => MediaEncodingProfile::CreateWav(sound),
    }
}

/// With the short side at most 720, upright or not. Nothing is made larger, and
/// encoders want even numbers.
fn small_size(width: u32, height: u32) -> (u32, u32) {
    let scale = (SMALL_SIDE / f64::from(width.min(height).max(1))).min(1.0);
    let even = |side: u32| ((f64::from(side) * scale / 2.0).round() as u32 * 2).max(2);
    (even(width), even(height))
}

/// As many bits for each point as before, so that it does get smaller.
fn small_rate(rate: u32, own: (u32, u32), new: (u32, u32)) -> u32 {
    let points = |size: (u32, u32)| f64::from(size.0.max(1)) * f64::from(size.1.max(1));
    (f64::from(rate) * (points(new) / points(own)).min(1.0)) as u32
}

/// What is usual for a film of this size, for one that does not say.
fn usual_rate((width, height): (u32, u32), frames: f64) -> u32 {
    const BITS_FOR_A_POINT: f64 = 0.1;
    let rate = f64::from(width) * f64::from(height) * frames.clamp(1.0, 120.0) * BITS_FOR_A_POINT;
    rate.max(500_000.0) as u32
}

/// Keeps the shape and the speed of the film.
fn fit(
    made: &VideoEncodingProperties,
    own: &VideoEncodingProperties,
    to: To,
) -> windows::core::Result<()> {
    let (size, rate) = ((own.Width()?, own.Height()?), own.Bitrate()?);
    if size.0 == 0 || size.1 == 0 {
        return Ok(());
    }
    let (numerator, denominator) = (
        own.FrameRate()?.Numerator()?,
        own.FrameRate()?.Denominator()?,
    );
    let known = numerator > 0 && denominator > 0;
    let frames = if known {
        f64::from(numerator) / f64::from(denominator)
    } else {
        30.0
    };
    let new = if to == To::Mp4Small {
        small_size(size.0, size.1)
    } else {
        (size.0.next_multiple_of(2), size.1.next_multiple_of(2))
    };
    let new_rate = match rate {
        0 => usual_rate(new, frames),
        rate => small_rate(rate, size, new),
    };
    made.SetWidth(new.0)?;
    made.SetHeight(new.1)?;
    made.SetBitrate(if to == To::Mp4Small {
        new_rate.min(made.Bitrate()?)
    } else {
        new_rate
    })?;
    if known {
        made.FrameRate()?.SetNumerator(numerator)?;
        made.FrameRate()?.SetDenominator(denominator)?;
    }
    Ok(())
}

/// Fills `target`, which has to exist already.
pub fn convert(from: &Path, target: &Path, to: To, job: Job) -> Step<()> {
    let _com = ComGuard::multithreaded();
    run(from, target, to, job).unwrap_or_else(|error| Err(failed(PROBLEM, error)))
}

enum News {
    Part(f64),
    Over(AsyncStatus),
}

fn run(from: &Path, target: &Path, to: To, job: Job) -> windows::core::Result<Step<()>> {
    let source = StorageFile::GetFileFromPathAsync(&HSTRING::from(from))?.join()?;
    let made = StorageFile::GetFileFromPathAsync(&HSTRING::from(target))?.join()?;
    // Files of a kind Windows does not know fail with a better reason below.
    let own = MediaEncodingProfile::CreateFromFileAsync(&source).and_then(|own| own.join());
    let video = own.as_ref().ok().and_then(|own| own.Video().ok());
    let is_silent = own.is_ok_and(|own| own.Audio().is_err());
    // Some do not say how many bits they use, and then `Auto` gives up.
    let rate = video.as_ref().and_then(|video| video.Bitrate().ok());
    let exact = to == To::Mp4Small || rate == Some(0);
    let profile = profile(to, exact)?;
    match (profile.Video(), video) {
        (Ok(made), Some(video)) => {
            if exact {
                fit(&made, &video, to)?;
            }
            if is_silent {
                profile.SetAudio(None)?;
            }
        }
        (Err(_), Some(_)) if is_silent => {
            return Ok(Err(Halt::Failed("There is no sound in that video".into())));
        }
        _ => {}
    }
    let prepared = MediaTranscoder::new()?
        .PrepareFileTranscodeAsync(&source, &made, &profile)?
        .join()?;
    if !prepared.CanTranscode()? {
        let why = match prepared.FailureReason()? {
            TranscodeFailureReason::CodecNotFound => "Windows does not know this file's format",
            TranscodeFailureReason::InvalidProfile => "This file cannot be made into that format",
            _ => PROBLEM,
        };
        return Ok(Err(Halt::Failed(why.into())));
    }
    let work = prepared.TranscodeAsync()?;
    let (sender, news) = channel();
    let over = sender.clone();
    work.SetProgress(&AsyncActionProgressHandler::<f64>::new(move |_, part| {
        let _ = sender.send(News::Part(*part));
        Ok(())
    }))?;
    work.SetCompleted(&AsyncActionWithProgressCompletedHandler::new(
        move |_, status| {
            let _ = over.send(News::Over(status));
            Ok(())
        },
    ))?;
    let mut stopping = false;
    loop {
        match news.recv_timeout(LOOK) {
            Ok(News::Part(percent)) => job.tell((percent / 100.0) as f32),
            Ok(News::Over(AsyncStatus::Completed)) => return Ok(Ok(())),
            Ok(News::Over(_)) if stopping => return Ok(Err(Halt::Stopped)),
            Ok(News::Over(_)) | Err(RecvTimeoutError::Disconnected) => {
                work.GetResults()?;
                return Ok(Err(Halt::Failed(PROBLEM.into())));
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if !stopping && job.is_stopped() {
            stopping = true;
            work.Cancel()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_film_keeps_its_shape() {
        assert_eq!(small_size(1920, 1080), (1280, 720));
        assert_eq!(small_size(1080, 1920), (720, 1280));
        assert_eq!(small_size(640, 360), (640, 360));
        assert_eq!(small_size(641, 361).0 % 2, 0);
        assert_eq!(small_rate(9_000_000, (1920, 1080), (1280, 720)), 4_000_000);
    }
}
