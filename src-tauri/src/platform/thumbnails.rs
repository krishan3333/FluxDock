//! Live window previews, drawn by the Windows compositor itself.
//!
//! No pixels are captured or copied: DWM scales the window's own surface. A
//! thumbnail always covers its destination window, so each one gets a small
//! click-through window of its own that floats above the dock.

use std::mem::size_of;

use serde::{Deserialize, Serialize};
use windows::{
    core::{w, BOOL},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmSetWindowAttribute,
                DwmUnregisterThumbnail, DwmUpdateThumbnailProperties, DWMWA_BORDER_COLOR,
                DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL,
                DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE,
            },
            Gdi::CreateSolidBrush,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, GetWindowRect,
            IsIconic, IsWindow, KillTimer, RegisterClassW, SetLayeredWindowAttributes, SetTimer,
            SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW, GWLP_USERDATA, GWL_EXSTYLE,
            HWND_TOP, HWND_TOPMOST, LWA_ALPHA, SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE,
            SWP_SHOWWINDOW, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
};

use super::hwnd;
use crate::utils::Result;

const FADE_INTERVAL_MS: u32 = 15;
const FADE_STEP: isize = 32;
const BACKGROUND: COLORREF = COLORREF(0x00_24_1C_1C); // BGR

/// Where the UI wants a preview, in physical pixels within the dock window.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Preview {
    pub handle: i64,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SourceSize {
    width: i32,
    height: i32,
}

/// A registration with the compositor, ended when dropped.
struct Thumbnail(isize);

impl Thumbnail {
    fn new(destination: HWND, source: HWND) -> Result<Self> {
        Ok(Self(unsafe { DwmRegisterThumbnail(destination, source) }?))
    }
}

impl Drop for Thumbnail {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.0);
        }
    }
}

/// The size a window's preview would have, or `None` when there is nothing to
/// show: Windows keeps no picture of minimised windows.
pub fn source_size(dock: i64, source: i64) -> Option<SourceSize> {
    unsafe {
        if IsIconic(hwnd(source)).as_bool() {
            return None;
        }
        let thumbnail = Thumbnail::new(hwnd(dock), hwnd(source)).ok()?;
        let size = DwmQueryThumbnailSourceSize(thumbnail.0).ok()?;
        (size.cx > 0 && size.cy > 0).then_some(SourceSize {
            width: size.cx,
            height: size.cy,
        })
    }
}

struct Pane {
    source: i64,
    // Dropped before the window it draws on.
    thumbnail: Thumbnail,
    window: PaneWindow,
}

struct PaneWindow(HWND);

impl Drop for PaneWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

/// The previews on screen. Main thread only, like the windows it owns.
#[derive(Default)]
pub struct Previews {
    panes: Vec<Pane>,
}

impl Previews {
    /// Shows exactly these previews; an empty list hides them all.
    pub fn show(&mut self, dock: i64, previews: &[Preview]) -> Result<()> {
        self.panes
            .retain(|pane| previews.iter().any(|p| p.handle == pane.source));
        let mut dock_frame = RECT::default();
        unsafe { GetWindowRect(hwnd(dock), &mut dock_frame) }?;

        for preview in previews {
            if !unsafe { IsWindow(Some(hwnd(preview.handle))) }.as_bool() {
                continue;
            }
            let index = match self.panes.iter().position(|p| p.source == preview.handle) {
                Some(index) => index,
                None => {
                    let window = PaneWindow(create_window(hwnd(dock))?);
                    let thumbnail = Thumbnail::new(window.0, hwnd(preview.handle))?;
                    self.panes.push(Pane {
                        source: preview.handle,
                        thumbnail,
                        window,
                    });
                    self.panes.len() - 1
                }
            };
            self.panes[index].place(hwnd(dock), &dock_frame, preview)?;
        }
        Ok(())
    }
}

impl Pane {
    fn place(&self, dock: HWND, dock_frame: &RECT, preview: &Preview) -> Result<()> {
        let (width, height) = (preview.width.round() as i32, preview.height.round() as i32);
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
            rcDestination: RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            fVisible: true.into(),
            ..Default::default()
        };
        unsafe {
            DwmUpdateThumbnailProperties(self.thumbnail.0, &properties)?;
            let topmost = GetWindowLongPtrW(dock, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            SetWindowPos(
                self.window.0,
                Some(if topmost { HWND_TOPMOST } else { HWND_TOP }),
                dock_frame.left + preview.x.round() as i32,
                dock_frame.top + preview.y.round() as i32,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )?;
        }
        Ok(())
    }
}

fn animations_enabled() -> bool {
    let mut enabled = BOOL::from(true);
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast()),
            Default::default(),
        )
    };
    read.is_err() || enabled.as_bool()
}

/// Uses the window's user data as its current opacity while it fades in.
unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_TIMER {
            let opacity = (GetWindowLongPtrW(window, GWLP_USERDATA) + FADE_STEP).min(255);
            SetWindowLongPtrW(window, GWLP_USERDATA, opacity);
            let _ = SetLayeredWindowAttributes(window, COLORREF(0), opacity as u8, LWA_ALPHA);
            if opacity == 255 {
                let _ = KillTimer(Some(window), wparam.0);
            }
            return LRESULT(0);
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

fn create_window(dock: HWND) -> windows::core::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = w!("FluxDockPreview");
        static REGISTER: std::sync::Once = std::sync::Once::new();
        REGISTER.call_once(|| {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hbrBackground: CreateSolidBrush(BACKGROUND),
                lpszClassName: class,
                ..Default::default()
            });
        });
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("FluxDock preview"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            Some(dock),
            None,
            Some(instance),
            None,
        )?;
        // Cosmetic, so a failure is not worth reporting.
        let (corners, border) = (DWMWCP_ROUNDSMALL, DWMWA_COLOR_NONE);
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corners).cast(),
            size_of_val(&corners) as u32,
        );
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_BORDER_COLOR,
            (&raw const border).cast(),
            size_of::<u32>() as u32,
        );
        let opacity = if animations_enabled() {
            SetTimer(Some(window), 1, FADE_INTERVAL_MS, None);
            0
        } else {
            255
        };
        SetWindowLongPtrW(window, GWLP_USERDATA, opacity);
        SetLayeredWindowAttributes(window, COLORREF(0), opacity as u8, LWA_ALPHA)?;
        Ok(window)
    }
}
