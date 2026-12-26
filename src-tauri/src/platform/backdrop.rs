//! Real desktop blur behind each capsule.
//!
//! A click-through window sits directly behind the dock and hosts one visual per
//! capsule, painted with the compositor's host backdrop brush. CSS cannot see
//! past its own window, and the built-in window backdrops only fill a whole
//! rectangular window.

use std::mem::size_of;

use windows::{
    core::{w, Interface, BOOL},
    System::{DispatcherQueue, DispatcherQueueController},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH},
        System::{
            LibraryLoader::GetModuleHandleW,
            WinRT::{
                Composition::ICompositorDesktopInterop, CreateDispatcherQueueController,
                DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
            },
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowPos,
            ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, WNDCLASSW,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
            WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    UI::Composition::{
        CompositionBackdropBrush, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual,
        Desktop::DesktopWindowTarget, SpriteVisual,
    },
};
use windows_numerics::{Vector2, Vector3};

use super::hit_test::Region;
use crate::utils::Result;

struct Pane {
    visual: SpriteVisual,
    shape: CompositionRoundedRectangleGeometry,
}

/// Must be created, used and dropped on the main thread.
pub struct Backdrop {
    window: HWND,
    compositor: Compositor,
    brush: CompositionBackdropBrush,
    root: ContainerVisual,
    panes: Vec<Pane>,
    // Owned only to keep the compositor alive.
    _target: DesktopWindowTarget,
    _queue: Option<DispatcherQueueController>,
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

impl Backdrop {
    pub fn new() -> Result<Self> {
        unsafe {
            // The compositor needs a dispatcher queue on its thread.
            let queue = match DispatcherQueue::GetForCurrentThread() {
                Ok(_) => None,
                Err(_) => Some(CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })?),
            };
            let compositor = Compositor::new()?;
            let brush = compositor.CreateHostBackdropBrush()?;
            let root = compositor.CreateContainerVisual()?;

            let window = create_window()?;
            let enabled = BOOL::from(true);
            let target = DwmSetWindowAttribute(
                window,
                DWMWA_USE_HOSTBACKDROPBRUSH,
                (&raw const enabled).cast(),
                size_of::<BOOL>() as u32,
            )
            .and_then(|()| {
                let interop: ICompositorDesktopInterop = compositor.cast()?;
                let target = interop.CreateDesktopWindowTarget(window, false)?;
                target.SetRoot(&root)?;
                Ok(target)
            })
            .inspect_err(|_| {
                let _ = DestroyWindow(window);
            })?;

            Ok(Self {
                window,
                compositor,
                brush,
                root,
                panes: Vec::new(),
                _target: target,
                _queue: queue,
            })
        }
    }

    /// The dock uses this as its owner, which keeps it directly in front.
    pub fn window(&self) -> HWND {
        self.window
    }

    pub fn place(&self, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        unsafe { SetWindowPos(self.window, None, x, y, width, height, flags) }?;
        Ok(())
    }

    pub fn set_visible(&self, visible: bool) {
        let command = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        unsafe {
            let _ = ShowWindow(self.window, command);
        }
    }

    pub fn update(&mut self, regions: &[Region]) -> Result<()> {
        let regions: Vec<_> = regions.iter().filter(|region| region.blur).collect();
        let children = self.root.Children()?;
        while self.panes.len() > regions.len() {
            if let Some(pane) = self.panes.pop() {
                children.Remove(&pane.visual)?;
            }
        }
        while self.panes.len() < regions.len() {
            let visual = self.compositor.CreateSpriteVisual()?;
            let shape = self.compositor.CreateRoundedRectangleGeometry()?;
            visual.SetBrush(&self.brush)?;
            visual.SetClip(&self.compositor.CreateGeometricClipWithGeometry(&shape)?)?;
            children.InsertAtTop(&visual)?;
            self.panes.push(Pane { visual, shape });
        }
        for (pane, region) in self.panes.iter().zip(regions) {
            // Half a pixel in, so blur never fringes outside the border.
            let size = Vector2::new(region.width - 1.0, region.height - 1.0);
            let radius = (region.radius - 0.5).max(0.0);
            pane.visual
                .SetOffset(Vector3::new(region.x + 0.5, region.y + 0.5, 0.0))?;
            pane.visual.SetSize(size)?;
            pane.shape.SetSize(size)?;
            pane.shape.SetCornerRadius(Vector2::new(radius, radius))?;
        }
        Ok(())
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

fn create_window() -> windows::core::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = w!("FluxDockBackdrop");
        // Registering twice fails harmlessly.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE,
            class,
            w!("FluxDock backdrop"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}
