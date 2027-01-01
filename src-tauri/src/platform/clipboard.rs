//! Reads what other programs copy, and copies things itself.
//!
//! Windows announces every change, so nothing is polled. What a program marks as
//! private, as password managers do, is never read.

use std::{
    cell::{Cell, RefCell},
    io::Cursor,
    mem::size_of,
    path::PathBuf,
    slice,
    sync::mpsc,
    thread,
    time::Duration,
};

use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{BITMAPINFOHEADER, BI_BITFIELDS, BI_RGB},
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
                GetClipboardOwner, IsClipboardFormatAvailable, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            LibraryLoader::GetModuleHandleW,
            Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
            Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT, CLIPBOARD_FORMAT, DROPEFFECT_COPY},
        },
        UI::{
            Shell::{DragQueryFileW, DROPFILES, HDROP},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
                KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, HWND_MESSAGE,
                MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY,
                WM_TIMER, WNDCLASSW,
            },
        },
    },
};

use super::{com::ComGuard, handle, hwnd, identity::Resolver};
use crate::{
    clipboard::{Content, Copied, Picture},
    utils::Result,
};

/// Programs often write several times in a row, or hold on for a moment.
const SETTLE_MS: u32 = 80;
const ATTEMPTS: u32 = 6;
const RETRY: Duration = Duration::from_millis(25);
/// Longer than this is data on its way, not something to pick from a list.
const LONGEST_TEXT: usize = 1024 * 1024;
const MOST_PIXELS: u64 = 64 * 1024 * 1024;
const READ_TIMER: usize = 1;

/// A program asks with these that nobody remembers what it copied.
const PRIVATE: [PCWSTR; 2] = [
    w!("ExcludeClipboardContentFromMonitorProcessing"),
    w!("Clipboard Viewer Ignore"),
];
/// The same, when it holds a zero.
const MAY_REMEMBER: PCWSTR = w!("CanIncludeInClipboardHistory");
/// Marks what the dock itself copies.
const OURS: PCWSTR = w!("FluxDock Clip");
/// Used by browsers and picture editors. It keeps transparency.
const PNG: PCWSTR = w!("PNG");
/// Says whether pasting files copies or moves them.
const PASTE_EFFECT: PCWSTR = w!("Preferred DropEffect");

fn format(name: PCWSTR) -> u32 {
    unsafe { RegisterClipboardFormatW(name) }
}

fn has(format: u32) -> bool {
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// Closes the clipboard again, however the work on it ends.
struct Open;

impl Open {
    fn new(owner: HWND) -> windows::core::Result<Self> {
        let mut attempt = 1;
        loop {
            match unsafe { OpenClipboard(Some(owner)) } {
                Ok(()) => return Ok(Self),
                Err(error) if attempt == ATTEMPTS => return Err(error),
                Err(_) => attempt += 1,
            }
            thread::sleep(RETRY);
        }
    }

    fn bytes(&self, format: u32, limit: usize) -> Option<Vec<u8>> {
        unsafe {
            let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
            let size = GlobalSize(memory);
            let data = GlobalLock(memory).cast::<u8>();
            if data.is_null() {
                return None;
            }
            let bytes = (size <= limit).then(|| slice::from_raw_parts(data, size).to_vec());
            let _ = GlobalUnlock(memory);
            bytes
        }
    }

    fn set(&self, format: u32, bytes: &[u8]) -> windows::core::Result<()> {
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))?;
            let data = GlobalLock(memory).cast::<u8>();
            if data.is_null() {
                let error = windows::core::Error::from_thread();
                let _ = GlobalFree(Some(memory));
                return Err(error);
            }
            data.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            let _ = GlobalUnlock(memory);
            // From here on it belongs to Windows, unless this fails.
            SetClipboardData(format, Some(HANDLE(memory.0))).inspect_err(|_| {
                let _ = GlobalFree(Some(memory));
            })?;
        }
        Ok(())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

const fn standard(format: CLIPBOARD_FORMAT) -> u32 {
    format.0 as u32
}

/// What was read, before the slow work that does not need the clipboard.
enum Raw {
    Ready(Content),
    Png(Vec<u8>),
    Dib(Vec<u8>),
}

fn read(owner: HWND) -> windows::core::Result<Option<Raw>> {
    if has(format(OURS)) || PRIVATE.iter().any(|&name| has(format(name))) {
        return Ok(None);
    }
    let open = Open::new(owner)?;
    if has(format(MAY_REMEMBER)) {
        let answer = open.bytes(format(MAY_REMEMBER), 64);
        if answer.is_none_or(|bytes| bytes.iter().take(4).all(|&byte| byte == 0)) {
            return Ok(None);
        }
    }
    if has(standard(CF_HDROP)) {
        let files =
            unsafe { GetClipboardData(standard(CF_HDROP)) }.map(|data| files(HDROP(data.0)));
        return Ok(files
            .ok()
            .filter(|files| !files.is_empty())
            .map(|files| Raw::Ready(Content::Files(files))));
    }
    // Before pictures: spreadsheets offer a picture of the cells as well.
    if has(standard(CF_UNICODETEXT)) {
        let bytes = open.bytes(standard(CF_UNICODETEXT), LONGEST_TEXT * 2 + 2);
        return Ok(bytes
            .map(|bytes| text(&bytes))
            .filter(|text| !text.trim().is_empty())
            .map(|text| Raw::Ready(Content::Text(text))));
    }
    let most = MOST_PIXELS as usize * 4 + 1024;
    if let Some(png) = has(format(PNG))
        .then(|| open.bytes(format(PNG), most))
        .flatten()
    {
        return Ok(Some(Raw::Png(png)));
    }
    let dib = has(standard(CF_DIB)).then(|| open.bytes(standard(CF_DIB), most));
    Ok(dib.flatten().map(Raw::Dib))
}

impl Raw {
    fn finish(self) -> Option<Content> {
        match self {
            Self::Ready(content) => Some(content),
            Self::Png(png) => {
                let size = png::Decoder::new(Cursor::new(&png)).read_info().ok()?;
                let (width, height) = size.info().size();
                Some(Content::Image(Picture {
                    png: png.into(),
                    width,
                    height,
                }))
            }
            Self::Dib(dib) => {
                let bitmap = Bitmap::from_dib(&dib)?;
                bitmap.into_picture().ok().map(Content::Image)
            }
        }
    }
}

fn text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

pub(super) fn files(drop: HDROP) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    if let Some(files) = wide_files(HGLOBAL(drop.0)) {
        return files;
    }
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        (0..count)
            .map(|index| {
                let length = DragQueryFileW(drop, index, None) as usize;
                let mut path = vec![0; length + 1];
                let copied = DragQueryFileW(drop, index, Some(&mut path)) as usize;
                std::ffi::OsString::from_wide(&path[..copied]).into()
            })
            .collect()
    }
}

/// Reads all paths in one go. Windows starts over for each one it is asked for,
/// which takes many seconds for thousands of files. `None` if they are not in
/// Unicode, which only very old programs do.
fn wide_files(memory: HGLOBAL) -> Option<Vec<PathBuf>> {
    use std::os::windows::ffi::OsStringExt;
    unsafe {
        let size = GlobalSize(memory);
        let data = GlobalLock(memory).cast::<u8>();
        if data.is_null() {
            return None;
        }
        let bytes = slice::from_raw_parts(data, size);
        let paths = bytes
            .get(..size_of::<DROPFILES>())
            .map(|head| head.as_ptr().cast::<DROPFILES>().read_unaligned())
            .filter(|head| head.fWide.as_bool())
            .and_then(|head| bytes.get(head.pFiles as usize..))
            .map(|list| {
                let units: Vec<u16> = list
                    .chunks_exact(2)
                    .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                    .collect();
                units
                    .split(|&unit| unit == 0)
                    .take_while(|path| !path.is_empty())
                    .map(|path| std::ffi::OsString::from_wide(path).into())
                    .collect()
            });
        let _ = GlobalUnlock(memory);
        paths
    }
}

/// Colours without transparency, which this format rarely means seriously.
#[derive(Debug, PartialEq)]
struct Bitmap {
    width: u32,
    height: u32,
    /// Three bytes for each pixel, from the top left.
    rgb: Vec<u8>,
}

impl Bitmap {
    /// Understands the true-colour kinds, which is what programs copy today.
    fn from_dib(dib: &[u8]) -> Option<Self> {
        let number = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
        let header = number(0)? as usize;
        let (width, height) = (number(4)? as i32, number(8)? as i32);
        let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?);
        let compression = number(16)?;
        let colors = number(32)? as usize;
        if header < size_of::<BITMAPINFOHEADER>() || width <= 0 || height == 0 {
            return None;
        }
        let mut start = header;
        if compression == BI_BITFIELDS.0 {
            // Right after the plain header, and inside the longer ones.
            let masks = [number(40)?, number(44)?, number(48)?];
            if masks != [0xff_0000, 0xff00, 0xff] {
                return None;
            }
            if header == size_of::<BITMAPINFOHEADER>() {
                start += 12;
            }
        } else if compression != BI_RGB.0 {
            return None;
        }
        let depth = match bits {
            24 => 3,
            32 => 4,
            _ => return None,
        };
        start = start.checked_add(colors.checked_mul(4)?)?;
        let (columns, rows) = (width as usize, height.unsigned_abs() as usize);
        if columns as u64 * rows as u64 > MOST_PIXELS {
            return None;
        }
        let stride = (columns * depth).next_multiple_of(4);
        let pixels = dib.get(start..start.checked_add(stride.checked_mul(rows)?)?)?;
        let mut rgb = Vec::with_capacity(columns * rows * 3);
        for row in 0..rows {
            // The lowest row comes first unless the height is negative.
            let row = if height > 0 { rows - 1 - row } else { row };
            for pixel in pixels[row * stride..][..columns * depth].chunks_exact(depth) {
                rgb.extend([pixel[2], pixel[1], pixel[0]]);
            }
        }
        Some(Self {
            width: width as u32,
            height: rows as u32,
            rgb,
        })
    }

    fn to_dib(&self) -> Vec<u8> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: self.width as i32,
            biHeight: self.height as i32,
            biPlanes: 1,
            biBitCount: 24,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        // SAFETY: a plain structure without padding.
        let head = unsafe {
            slice::from_raw_parts((&raw const header).cast::<u8>(), size_of_val(&header))
        };
        let row = self.width as usize * 3;
        let padding = row.next_multiple_of(4) - row;
        let mut dib = Vec::with_capacity(head.len() + (row + padding) * self.height as usize);
        dib.extend(head);
        for line in self.rgb.chunks_exact(row).rev() {
            dib.extend(
                line.chunks_exact(3)
                    .flat_map(|rgb| [rgb[2], rgb[1], rgb[0]]),
            );
            dib.extend(std::iter::repeat_n(0, padding));
        }
        dib
    }

    fn into_picture(self) -> Result<Picture> {
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header()?.write_image_data(&self.rgb)?;
        Ok(Picture {
            png: png.into(),
            width: self.width,
            height: self.height,
        })
    }

    /// Transparent parts become white, as they would on paper.
    fn from_png(png: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(png));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (width, height) = reader.info().size();
        if u64::from(width) * u64::from(height) > MOST_PIXELS {
            return None;
        }
        let mut data = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut data).ok()?;
        data.truncate(frame.buffer_size());
        let samples = frame.color_type.samples();
        let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
        for pixel in data.chunks_exact(samples) {
            let (color, alpha) = match *pixel {
                [gray] => ([gray; 3], 255),
                [gray, alpha] => ([gray; 3], alpha),
                [r, g, b] => ([r, g, b], 255),
                [r, g, b, alpha] => ([r, g, b], alpha),
                _ => return None,
            };
            let alpha = u32::from(alpha);
            rgb.extend(
                color.map(|part| ((u32::from(part) * alpha + 255 * (255 - alpha)) / 255) as u8),
            );
        }
        Some(Self { width, height, rgb })
    }
}

/// `CF_HDROP`: a header, then each path, then an empty one.
fn drop_list(paths: &[PathBuf]) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    let header = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: true.into(),
        ..Default::default()
    };
    // SAFETY: a plain structure without padding.
    let head =
        unsafe { slice::from_raw_parts((&raw const header).cast::<u8>(), size_of_val(&header)) };
    let mut data = head.to_vec();
    for path in paths {
        data.extend(
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .flat_map(u16::to_le_bytes),
        );
    }
    data.extend([0, 0]);
    data
}

/// A window nobody sees, because only a window can own the clipboard.
struct Owner(HWND);

impl Owner {
    fn new() -> windows::core::Result<Self> {
        unsafe { message_window(w!("STATIC")).map(Self) }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

unsafe fn message_window(class: PCWSTR) -> windows::core::Result<HWND> {
    let instance = GetModuleHandleW(None)?.into();
    CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class,
        w!("FluxDock clipboard"),
        WINDOW_STYLE::default(),
        0,
        0,
        0,
        0,
        Some(HWND_MESSAGE),
        None,
        Some(instance),
        None,
    )
}

/// The picture, or the picture file, that lies on the clipboard now. Only for
/// when the user asks for something to be done with it.
pub fn picture() -> Result<Option<Content>> {
    let owner = Owner::new()?;
    let open = Open::new(owner.0)?;
    let most = MOST_PIXELS as usize * 4 + 1024;
    let copied = |kind: u32| has(kind).then(|| open.bytes(kind, most)).flatten();
    let raw = copied(format(PNG))
        .map(Raw::Png)
        .or_else(|| copied(standard(CF_DIB)).map(Raw::Dib));
    if raw.is_none() && has(standard(CF_HDROP)) {
        let data = unsafe { GetClipboardData(standard(CF_HDROP)) }?;
        return Ok(Some(Content::Files(files(HDROP(data.0)))));
    }
    drop(open);
    Ok(raw.and_then(Raw::finish))
}

pub fn write(content: &Content) -> Result<()> {
    // Prepared first, so that other programs do not have to wait.
    let mut data: Vec<(u32, Vec<u8>)> = match content {
        Content::Text(text) => {
            let units = text.encode_utf16().chain([0]);
            vec![(
                standard(CF_UNICODETEXT),
                units.flat_map(u16::to_le_bytes).collect(),
            )]
        }
        Content::Files(paths) => vec![
            (standard(CF_HDROP), drop_list(paths)),
            (
                format(PASTE_EFFECT),
                DROPEFFECT_COPY.0.to_le_bytes().to_vec(),
            ),
        ],
        Content::Image(picture) => {
            let mut data = vec![(format(PNG), picture.png.to_vec())];
            if let Some(bitmap) = Bitmap::from_png(&picture.png) {
                data.push((standard(CF_DIB), bitmap.to_dib()));
            }
            data
        }
    };
    // Last, so that a half-written clipboard does not carry the mark.
    data.push((format(OURS), vec![1]));
    Ok(put(&data)?)
}

fn put(data: &[(u32, Vec<u8>)]) -> windows::core::Result<()> {
    let owner = Owner::new()?;
    let open = Open::new(owner.0)?;
    unsafe { EmptyClipboard()? };
    data.iter()
        .try_for_each(|(format, bytes)| open.set(*format, bytes))
}

type Handler = Box<dyn Fn(Copied)>;

struct Context {
    handler: Handler,
    resolver: RefCell<Resolver>,
    failures: Cell<u32>,
}

thread_local! {
    static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

/// Stops listening when it is dropped.
pub struct Listener(i64);

impl Drop for Listener {
    fn drop(&mut self) {
        let closed = unsafe { PostMessageW(Some(hwnd(self.0)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        if let Err(error) = closed {
            log::warn!("The clipboard thread is not responding: {error}");
        }
    }
}

/// `handler` runs on a thread of its own.
pub fn listen(handler: impl Fn(Copied) + Send + 'static) -> Result<Listener> {
    let (sender, started) = mpsc::channel();
    thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || {
            let _com = ComGuard::new();
            CONTEXT.set(Some(Context {
                handler: Box::new(handler),
                resolver: RefCell::default(),
                failures: Cell::new(0),
            }));
            let window = start();
            let running = window.is_ok();
            let _ = sender.send(window.map(|window| Listener(handle(window))));
            let mut message = MSG::default();
            while running && unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
                unsafe { DispatchMessageW(&message) };
            }
            CONTEXT.set(None);
        })?;
    Ok(started
        .recv()
        .unwrap_or_else(|_| Err(windows::core::Error::from_thread()))?)
}

fn start() -> windows::core::Result<HWND> {
    unsafe {
        let class = w!("FluxDockClipboard");
        // Fails when it was registered the last time, which is just as good.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(None)?.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let window = message_window(class)?;
        AddClipboardFormatListener(window).inspect_err(|_| {
            let _ = DestroyWindow(window);
        })?;
        Ok(window)
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // Starts again with every change, so only the last one is read.
        WM_CLIPBOARDUPDATE => {
            SetTimer(Some(window), READ_TIMER, SETTLE_MS, None);
        }
        WM_TIMER if wparam.0 == READ_TIMER => {
            let _ = KillTimer(Some(window), READ_TIMER);
            CONTEXT.with_borrow(|context| {
                if let Some(context) = context {
                    context.look(window);
                }
            });
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}

impl Context {
    fn look(&self, window: HWND) {
        // Asked first: afterwards someone else may own it.
        let owner = unsafe { GetClipboardOwner() };
        match read(window) {
            Ok(raw) => {
                self.failures.set(0);
                let Some(content) = raw.and_then(Raw::finish) else {
                    return;
                };
                let source = owner
                    .ok()
                    .and_then(|owner| self.resolver.borrow_mut().for_window(owner))
                    .map(|app| app.name);
                (self.handler)(Copied { content, source });
            }
            Err(error) if self.failures.get() < ATTEMPTS => {
                log::debug!("The clipboard is busy: {error}");
                self.failures.set(self.failures.get() + 1);
                unsafe { SetTimer(Some(window), READ_TIMER, SETTLE_MS * 4, None) };
            }
            Err(error) => {
                self.failures.set(0);
                log::warn!("Could not read the clipboard: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Bitmap {
        // Three wide, so that rows need padding.
        Bitmap {
            width: 3,
            height: 2,
            rgb: (1..=18).collect(),
        }
    }

    #[test]
    fn pictures_survive_both_formats() {
        let dib = sample().to_dib();
        assert_eq!(dib.len(), 40 + 12 * 2);
        assert_eq!(Bitmap::from_dib(&dib), Some(sample()));
        let picture = sample().into_picture().unwrap();
        assert_eq!((picture.width, picture.height), (3, 2));
        assert_eq!(Bitmap::from_png(&picture.png), Some(sample()));
    }

    #[test]
    fn reads_rows_from_the_top_and_masks() {
        let mut dib = sample().to_dib();
        dib[8..12].copy_from_slice(&(-2i32).to_le_bytes());
        let flipped = Bitmap::from_dib(&dib).unwrap();
        assert_eq!(flipped.rgb[..9], sample().rgb[9..]);

        // One pixel of 32 bits with its masks after the header.
        let mut masked = sample().to_dib()[..40].to_vec();
        masked[4..8].copy_from_slice(&1i32.to_le_bytes());
        masked[8..12].copy_from_slice(&1i32.to_le_bytes());
        masked[14..16].copy_from_slice(&32u16.to_le_bytes());
        masked[16..20].copy_from_slice(&BI_BITFIELDS.0.to_le_bytes());
        for mask in [0xff_0000u32, 0xff00, 0xff] {
            masked.extend(mask.to_le_bytes());
        }
        masked.extend([3, 2, 1, 0]);
        assert_eq!(Bitmap::from_dib(&masked).unwrap().rgb, [1, 2, 3]);
    }

    #[test]
    fn damaged_pictures_are_refused() {
        let dib = sample().to_dib();
        for length in 0..dib.len() {
            assert_eq!(Bitmap::from_dib(&dib[..length]), None, "{length}");
        }
        let mut huge = dib.clone();
        huge[4..12].copy_from_slice(&[0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff, 0x7f]);
        assert_eq!(Bitmap::from_dib(&huge), None);
        let mut palette = dib;
        palette[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Bitmap::from_dib(&palette), None);
        assert!(Raw::Png(vec![1, 2, 3]).finish().is_none());
    }

    #[test]
    fn transparent_parts_become_white() {
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[9, 9, 9, 0, 10, 20, 30, 255])
            .unwrap();
        writer.finish().unwrap();
        assert_eq!(
            Bitmap::from_png(&png).unwrap().rgb,
            [255, 255, 255, 10, 20, 30]
        );
    }

    /// Every window station has a clipboard of its own, so the user's is safe.
    #[test]
    #[ignore = "Windows integration: starts a process in a window station of its own"]
    fn remembers_what_others_copy_unless_it_is_private() {
        // The station belongs to the whole process, and other tests share this one.
        const ALONE: &str = "FLUXDOCK_TEST_ALONE";
        if std::env::var_os(ALONE).is_none() {
            let name = thread::current().name().unwrap().to_owned();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([&name, "--exact", "--ignored", "--test-threads=2"])
                .env(ALONE, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && said.contains("1 passed"),
                "{said}"
            );
            return;
        }
        use windows::Win32::System::StationsAndDesktops::{
            CreateDesktopW, CreateWindowStationW, SetProcessWindowStation, SetThreadDesktop,
            DESKTOP_CONTROL_FLAGS,
        };
        const ALL: u32 = 0x1000_0000; // GENERIC_ALL
        let isolate = || unsafe {
            CreateDesktopW(
                w!("Default"),
                None,
                None,
                DESKTOP_CONTROL_FLAGS::default(),
                ALL,
                None,
            )
            .and_then(|desktop| SetThreadDesktop(desktop))
        };
        unsafe {
            let station = CreateWindowStationW(None, 0, ALL, None).unwrap();
            SetProcessWindowStation(station).unwrap();
        }
        let (sender, copied) = mpsc::channel();
        thread::spawn(move || {
            isolate().unwrap();
            let listener = listen(move |copied| sender.send(copied.content).unwrap()).unwrap();
            let next = || copied.recv_timeout(Duration::from_secs(3)).unwrap();
            let nothing = || {
                let pause = Duration::from_millis(u64::from(SETTLE_MS) * 4);
                assert!(copied.recv_timeout(pause).is_err());
            };
            let words = |text: &str| -> (u32, Vec<u8>) {
                let units = text.encode_utf16().chain([0]);
                let bytes = units.flat_map(u16::to_le_bytes).collect();
                (standard(CF_UNICODETEXT), bytes)
            };
            let dib = (standard(CF_DIB), sample().to_dib());

            put(&[words("héllo")]).unwrap();
            assert_eq!(next(), Content::Text("héllo".into()));
            put(&[words("cells"), dib.clone()]).unwrap();
            assert_eq!(next(), Content::Text("cells".into()));
            put(&[dib]).unwrap();
            let picture = next();
            assert_eq!(picture, Content::Image(sample().into_picture().unwrap()),);
            let paths = vec![PathBuf::from("C:\\é.txt"), "C:\\b".into()];
            put(&[(standard(CF_HDROP), drop_list(&paths))]).unwrap();
            assert_eq!(next(), Content::Files(paths));

            for name in PRIVATE {
                put(&[words("password"), (format(name), vec![1])]).unwrap();
                nothing();
            }
            put(&[words("password"), (format(MAY_REMEMBER), vec![0; 4])]).unwrap();
            nothing();
            put(&[words("fine"), (format(MAY_REMEMBER), vec![1, 0, 0, 0])]).unwrap();
            assert_eq!(next(), Content::Text("fine".into()));

            // What the dock copies itself is there for others, and not news.
            write(&picture).unwrap();
            nothing();
            assert!(has(format(PNG)) && has(standard(CF_DIB)));
            write(&Content::Files(vec!["C:\\b".into()])).unwrap();
            nothing();
            assert!(has(standard(CF_HDROP)) && has(format(PASTE_EFFECT)));
            write(&Content::Text("ours".into())).unwrap();
            nothing();
            let owner = Owner::new().unwrap();
            let bytes = Open::new(owner.0)
                .unwrap()
                .bytes(standard(CF_UNICODETEXT), 100);
            assert_eq!(text(&bytes.unwrap()), "ours");

            drop(listener);
            thread::sleep(Duration::from_millis(100));
            put(&[words("after")]).unwrap();
            nothing();
        })
        .join()
        .unwrap();
    }

    fn dropped(list: &[u8]) -> Vec<PathBuf> {
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, list.len()).unwrap();
            let data = GlobalLock(memory).cast::<u8>();
            data.copy_from_nonoverlapping(list.as_ptr(), list.len());
            let _ = GlobalUnlock(memory);
            let files = files(HDROP(memory.0));
            let _ = GlobalFree(Some(memory));
            files
        }
    }

    #[test]
    fn reads_any_number_of_paths_with_any_names() {
        use std::os::windows::ffi::OsStringExt;
        let half = std::ffi::OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xd800, 0x41]);
        let odd = vec![
            "C:\\a, b & 100% (é) 'x' ^;=!\\📁 .txt".into(),
            PathBuf::from(half),
            format!("C:\\{}", "long\\".repeat(500)).into(),
        ];
        assert_eq!(dropped(&drop_list(&odd)), odd);
        assert!(dropped(&drop_list(&[])).is_empty());
        // Cut off, and without anything after the header.
        let list = drop_list(&["C:\\ab".into()]);
        assert_eq!(dropped(&list[..list.len() - 6]), [PathBuf::from("C:\\a")]);
        assert!(dropped(&list[..size_of::<DROPFILES>()]).is_empty());

        let mut old = list[..size_of::<DROPFILES>()].to_vec();
        old[size_of::<DROPFILES>() - 4..].fill(0);
        old.extend(b"C:\\old\0C:\\b\0\0");
        assert_eq!(dropped(&old), ["C:\\old", "C:\\b"].map(PathBuf::from));

        let many: Vec<PathBuf> = (0..50_000)
            .map(|n| format!("C:\\Users\\me\\Pictures\\Holidays\\Picture {n}.jpg").into())
            .collect();
        let started = std::time::Instant::now();
        assert!(dropped(&drop_list(&many)) == many);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn texts_end_at_the_first_zero() {
        assert_eq!(text(&[b'a', 0, 0xe9, 0, 0, 0, b'x', 0]), "aé");
        assert_eq!(text(&[]), "");
    }
}
