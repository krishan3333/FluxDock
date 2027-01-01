//! Lets the user pick the colour of any point on the screen.
//!
//! An ordinary window of our own lies over the screen and shows a still picture
//! of it with a magnifier, so the click and the keys go to that window. Nothing
//! is hooked, and no other program is asked for anything.

use std::{cell::RefCell, sync::Once};

use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CreateFontW, DeleteObject, DrawTextW, EndPaint, InvalidateRect,
            MonitorFromPoint, SelectObject, SetBkMode, SetTextColor, UpdateWindow,
            ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_LEFT, DT_NOCLIP,
            DT_SINGLELINE, DT_VCENTER, FW_SEMIBOLD, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS,
            PAINTSTRUCT, SRCCOPY, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::{
                SetFocus, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
                GetMessageW, PostQuitMessage, RegisterClassW, SetCursor, SetForegroundWindow,
                SetWindowPos, HWND_TOPMOST, MSG, SWP_SHOWWINDOW, WA_INACTIVE, WM_ACTIVATE,
                WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
                WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
};

use super::{
    capture::{self, Canvas, Screen},
    picture::Pixels,
};
use crate::utils::Result;

const CLASS: PCWSTR = w!("FluxDock colour picker");

/// So many points across are magnified; an odd number has one in the middle.
const CELLS: i32 = 11;
/// In logical pixels.
const CELL: f32 = 13.0;
const LABEL: (f32, f32) = (104.0, 32.0);
const GAP: f32 = 10.0;

type Rgb = [u8; 3];

struct Picker {
    screen: Screen,
    canvas: Canvas,
    /// What was drawn last, and has to go before the next.
    drawn: Option<RECT>,
    /// From the top left of the picture. The arrow keys move only this, not the
    /// real pointer.
    at: (i32, i32),
    pressed: bool,
    result: Option<Rgb>,
}

thread_local! {
    static PICKER: RefCell<Option<Picker>> = const { RefCell::new(None) };
}

/// `None` when the user changed their mind. Blocks until they decide.
pub fn pick() -> Result<Option<Rgb>> {
    let screen = capture::screen()?;
    let (left, top) = (screen.left, screen.top);
    let (width, height) = (screen.pixels.width as i32, screen.pixels.height as i32);
    let mut canvas = Canvas::new(width, height)?;
    canvas.bytes().copy_from_slice(&screen.pixels.bgra);
    let mut pointer = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pointer);
    }
    let mut picker = Picker {
        at: (pointer.x - left, pointer.y - top),
        screen,
        canvas,
        drawn: None,
        pressed: false,
        result: None,
    };
    picker.draw();
    PICKER.set(Some(picker));
    register_class();
    let window = unsafe { ask((left, top), (width, height)) };
    // Taken before the window goes: that may still have something to say, and a
    // second request to stop would end whatever this thread does next.
    let result = PICKER.take().and_then(|picker| picker.result);
    unsafe {
        let _ = DestroyWindow(window?);
    }
    Ok(result)
}

/// Returns the window once the user has decided.
unsafe fn ask((left, top): (i32, i32), (width, height): (i32, i32)) -> windows::core::Result<HWND> {
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("FluxDock colour picker"),
            WS_POPUP,
            left,
            top,
            width,
            height,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?;
        let shown = SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            left,
            top,
            width,
            height,
            SWP_SHOWWINDOW,
        );
        if let Err(error) = shown {
            let _ = DestroyWindow(window);
            return Err(error);
        }
        // Without the keyboard the mouse still works.
        if !SetForegroundWindow(window).as_bool() {
            log::info!("The colour picker has no keyboard");
        }
        let _ = SetFocus(Some(window));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
        Ok(window)
    }
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return;
        };
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
    });
}

fn with_picker<T>(work: impl FnOnce(&mut Picker) -> T) -> Option<T> {
    // Windows may call while a message is being handled; those can be missed.
    PICKER.with(|picker| picker.try_borrow_mut().ok()?.as_mut().map(work))
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let point = || {
        let part = |shift: u32| i32::from((lparam.0 >> shift) as i16);
        (part(0), part(16))
    };
    match message {
        WM_PAINT => paint(window),
        WM_ERASEBKGND => return LRESULT(1),
        WM_SETCURSOR => {
            // The magnifier takes its place.
            SetCursor(None);
            return LRESULT(1);
        }
        WM_MOUSEMOVE => move_to(window, |_| point()),
        WM_LBUTTONDOWN => {
            with_picker(|picker| picker.pressed = true);
        }
        // Not when it goes down, or the other half of the click would reach
        // whatever is below.
        WM_LBUTTONUP => {
            if with_picker(|picker| picker.pressed) == Some(true) {
                finish(true);
            }
        }
        WM_RBUTTONUP => finish(false),
        WM_ACTIVATE if wparam.0 as u32 & 0xffff == WA_INACTIVE => finish(false),
        WM_KEYDOWN => {
            let key = wparam.0 as u16;
            let step = [
                (VK_LEFT, (-1, 0)),
                (VK_RIGHT, (1, 0)),
                (VK_UP, (0, -1)),
                (VK_DOWN, (0, 1)),
            ]
            .into_iter()
            .find(|(arrow, _)| arrow.0 == key);
            if let Some((_, (x, y))) = step {
                move_to(window, |at| (at.0 + x, at.1 + y));
            } else if key == VK_RETURN.0 || key == VK_SPACE.0 {
                finish(true);
            } else if key == VK_ESCAPE.0 {
                finish(false);
            }
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}

fn finish(take: bool) {
    let asked = with_picker(|picker| {
        if take {
            picker.result = color_at(&picker.screen.pixels, picker.at);
        }
    });
    if asked.is_some() {
        unsafe { PostQuitMessage(0) };
    }
}

fn move_to(window: HWND, place: impl FnOnce((i32, i32)) -> (i32, i32)) {
    let changed = with_picker(|picker| {
        let (x, y) = place(picker.at);
        let Pixels { width, height, .. } = picker.screen.pixels;
        let at = (x.clamp(0, width as i32 - 1), y.clamp(0, height as i32 - 1));
        if at == picker.at {
            return Vec::new();
        }
        picker.at = at;
        let before = picker.drawn;
        picker.draw();
        before.into_iter().chain(picker.drawn).collect()
    });
    for area in changed.unwrap_or_default() {
        unsafe {
            let _ = InvalidateRect(Some(window), Some(&area), false);
        }
    }
    unsafe {
        let _ = UpdateWindow(window);
    }
}

fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    unsafe {
        let target = BeginPaint(window, &mut paint);
        let area = paint.rcPaint;
        with_picker(|picker| {
            let _ = BitBlt(
                target,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                Some(picker.canvas.dc),
                area.left,
                area.top,
                SRCCOPY,
            );
        });
        let _ = EndPaint(window, &paint);
    }
}

fn color_at(pixels: &Pixels, (x, y): (i32, i32)) -> Option<Rgb> {
    if x < 0 || y < 0 || x >= pixels.width as i32 || y >= pixels.height as i32 {
        return None;
    }
    let start = (y as usize * pixels.width as usize + x as usize) * 4;
    let pixel = pixels.bgra.get(start..start + 3)?;
    Some([pixel[2], pixel[1], pixel[0]])
}

/// Where the parts of the magnifier go.
struct Layout {
    /// The middle of the glass.
    center: (i32, i32),
    cell: i32,
    /// Of the glass without its rim.
    radius: f32,
    rim: f32,
    label: RECT,
}

impl Layout {
    fn new(at: (i32, i32), scale: f32, height: i32) -> Self {
        let size = |logical: f32| (logical * scale).round() as i32;
        let cell = size(CELL).max(3);
        let radius = (CELLS * cell) as f32 / 2.0;
        let rim = 7.0 * scale;
        let (wide, high) = (size(LABEL.0), size(LABEL.1));
        let reach = (radius + rim).ceil() as i32 + size(GAP);
        let below = at.1 + reach;
        let top = if below + high <= height {
            below
        } else {
            at.1 - reach - high
        };
        Self {
            center: at,
            cell,
            radius,
            rim,
            label: RECT {
                left: at.0 - wide / 2,
                top,
                right: at.0 - wide / 2 + wide,
                bottom: top + high,
            },
        }
    }

    fn bounds(&self) -> RECT {
        let reach = (self.radius + self.rim).ceil() as i32 + 2;
        RECT {
            left: (self.center.0 - reach).min(self.label.left),
            top: (self.center.1 - reach).min(self.label.top),
            right: (self.center.0 + reach).max(self.label.right),
            bottom: (self.center.1 + reach).max(self.label.bottom),
        }
    }
}

const WHITE: Rgb = [255; 3];
const DARK: Rgb = [20, 20, 28];

/// The colour and how much of it covers one point of the magnifier, or nothing.
fn shade(layout: &Layout, pixels: &Pixels, chosen: Rgb, (x, y): (i32, i32)) -> Option<(Rgb, f32)> {
    let (dx, dy) = (x - layout.center.0, y - layout.center.1);
    let distance = ((dx * dx + dy * dy) as f32).sqrt();
    let outer = layout.radius + layout.rim;
    // How much of the point lies inside a circle of this radius.
    let inside = |radius: f32| (radius - distance + 0.5).clamp(0.0, 1.0);
    if inside(outer) == 0.0 {
        return rounded(&layout.label, (x, y)).map(|cover| (DARK, cover * 0.94));
    }
    if distance > layout.radius {
        // The chosen colour between two white lines.
        let line = layout.rim / 4.0;
        let white = inside(layout.radius + line) + 1.0 - inside(outer - line);
        let rim = mix(chosen, WHITE, white.clamp(0.0, 1.0));
        return Some((rim, inside(outer)));
    }
    let cell = layout.cell;
    let place = |offset: i32| (offset + cell / 2).div_euclid(cell);
    let within = |offset: i32| (offset + cell / 2).rem_euclid(cell);
    let (column, row) = (place(dx), place(dy));
    let source = (layout.center.0 + column, layout.center.1 + row);
    let color = color_at(pixels, source).unwrap_or(DARK);
    let (u, v) = (within(dx), within(dy));
    if (column, row) == (0, 0) {
        let edge = u.min(v).min(cell - 1 - u).min(cell - 1 - v);
        let frame = (cell / 8).max(1);
        return Some(match edge {
            edge if edge < frame => (DARK, 1.0),
            edge if edge < frame * 2 => (WHITE, 1.0),
            _ => (color, 1.0),
        });
    }
    let grid = if u == 0 || v == 0 { 0.16 } else { 0.0 };
    Some((mix(color, [128; 3], grid), 1.0))
}

fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    std::array::from_fn(|part| {
        let (from, to) = (f32::from(from[part]), f32::from(to[part]));
        (from + (to - from) * amount).round() as u8
    })
}

/// How much of a point a rectangle with round ends covers, if any.
fn rounded(area: &RECT, (x, y): (i32, i32)) -> Option<f32> {
    let radius = (area.bottom - area.top) as f32 / 2.0;
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let (left, right) = (area.left as f32 + radius, area.right as f32 - radius);
    let (dx, dy) = (px - px.clamp(left, right), py - (area.top as f32 + radius));
    let cover = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
    (cover > 0.0).then_some(cover)
}

impl Picker {
    fn draw(&mut self) {
        let pixels = &self.screen.pixels;
        let (width, height) = (pixels.width as i32, pixels.height as i32);
        let clip = |area: RECT| RECT {
            left: area.left.max(0),
            top: area.top.max(0),
            right: area.right.min(width),
            bottom: area.bottom.min(height),
        };
        let row = |x: i32, y: i32| (y as usize * width as usize + x as usize) * 4;
        let scale = self.scale();
        let Some(chosen) = color_at(pixels, self.at) else {
            return;
        };
        let layout = Layout::new(self.at, scale, height);
        let bytes = self.canvas.bytes();
        if let Some(old) = self.drawn {
            for y in old.top..old.bottom {
                let range = row(old.left, y)..row(old.right, y);
                bytes[range.clone()].copy_from_slice(&pixels.bgra[range]);
            }
        }
        let area = clip(layout.bounds());
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let Some((color, cover)) = shade(&layout, pixels, chosen, (x, y)) else {
                    continue;
                };
                let start = row(x, y);
                let below = &mut bytes[start..start + 3];
                let mixed = mix([below[2], below[1], below[0]], color, cover);
                below.copy_from_slice(&[mixed[2], mixed[1], mixed[0]]);
            }
        }
        self.write(&layout, chosen, scale);
        self.drawn = Some(area);
    }

    /// Of the display the pointer is on.
    fn scale(&self) -> f32 {
        let point = POINT {
            x: self.at.0 + self.screen.left,
            y: self.at.1 + self.screen.top,
        };
        let (mut dpi, mut same) = (96, 96);
        unsafe {
            let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        }
        dpi as f32 / 96.0
    }

    /// The name of the colour, beside a sample of it.
    fn write(&mut self, layout: &Layout, [red, green, blue]: Rgb, scale: f32) {
        let mut text: Vec<u16> = format!("#{red:02X}{green:02X}{blue:02X}")
            .encode_utf16()
            .collect();
        let mut area = RECT {
            left: layout.label.left + (20.0 * scale) as i32,
            ..layout.label
        };
        unsafe {
            let dc = self.canvas.dc;
            let font = CreateFontW(
                -(14.0 * scale).round() as i32,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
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
            let before = SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0xff_ffff));
            let how = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP;
            DrawTextW(dc, &mut text, &mut area, how);
            SelectObject(dc, before);
            let _ = DeleteObject(font.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every point has its own colour.
    fn screen(width: u32, height: u32) -> Screen {
        let pixel = |index: u32| [(index % width) as u8, (index / width) as u8, 7, 255];
        Screen {
            left: 0,
            top: 0,
            pixels: Pixels {
                width,
                height,
                bgra: (0..width * height).flat_map(pixel).collect(),
            },
        }
    }

    fn picker(at: (i32, i32)) -> Picker {
        let screen = screen(240, 250);
        let mut canvas = Canvas::new(240, 250).unwrap();
        canvas.bytes().copy_from_slice(&screen.pixels.bgra);
        Picker {
            screen,
            canvas,
            drawn: None,
            at,
            pressed: false,
            result: None,
        }
    }

    #[test]
    fn reads_the_very_point() {
        let screen = screen(200, 100);
        assert_eq!(color_at(&screen.pixels, (199, 99)), Some([7, 99, 199]));
        assert_eq!(color_at(&screen.pixels, (200, 0)), None);
        assert_eq!(color_at(&screen.pixels, (0, -1)), None);
    }

    #[test]
    fn magnifies_what_lies_around_the_point() {
        let pixels = screen(200, 200).pixels;
        let layout = Layout::new((100, 100), 1.0, 1000);
        let at = |x, y| shade(&layout, &pixels, [1, 2, 3], (x, y));
        assert_eq!(at(100, 100), Some(([7, 100, 100], 1.0)));
        // Two cells to the right, and one up.
        assert_eq!(at(126, 87), Some(([7, 99, 102], 1.0)));
        assert_eq!(at(100, 10), None);
    }

    #[test]
    fn leaves_nothing_behind_and_survives_every_corner() {
        let mut picker = picker((0, 0));
        for at in [(0, 0), (239, 0), (120, 125), (0, 249), (239, 249)] {
            picker.at = at;
            picker.draw();
        }
        let drawn = picker.drawn.unwrap();
        let (original, now) = (picker.screen.pixels.bgra.clone(), picker.canvas.bytes());
        let same = |x: i32, y: i32| {
            let start = (y * 240 + x) as usize * 4;
            original[start..start + 3] == now[start..start + 3]
        };
        let outside = |x: i32, y: i32| x < drawn.left || y < drawn.top;
        for (x, y) in (0..250).flat_map(|y| (0..240).map(move |x| (x, y))) {
            assert!(!outside(x, y) || same(x, y), "{x} {y}");
        }
        // The chosen point is in the middle, and looks as it did.
        assert!(same(239, 249) && !same(209, 219));
    }

    #[test]
    fn a_window_that_goes_after_the_choice_ends_nothing_else() {
        use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, PM_REMOVE, WM_QUIT};
        let is_ended = || unsafe {
            let mut message = MSG::default();
            PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool()
                && message.message == WM_QUIT
        };
        PICKER.set(Some(picker((5, 7))));
        finish(true);
        assert!(is_ended());
        let picked = PICKER.take().and_then(|picker| picker.result);
        assert_eq!(picked, Some([7, 7, 5]));
        finish(false);
        assert!(!is_ended());
    }

    /// To look at: set `FLUXDOCK_LENS` to a file to write.
    #[test]
    fn draws_the_magnifier() {
        let mut picker = picker((120, 110));
        picker.draw();
        let Some(file) = std::env::var_os("FLUXDOCK_LENS") else {
            return;
        };
        let pixels = Pixels {
            width: 240,
            height: 250,
            bgra: picker.canvas.bytes().to_vec(),
        };
        let mut pixels = pixels;
        pixels.bgra.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        let png = super::super::picture::encode(&pixels, super::super::picture::Format::Png);
        std::fs::write(file, png.unwrap()).unwrap();
    }
}
