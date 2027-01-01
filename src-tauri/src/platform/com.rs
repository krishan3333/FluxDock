use std::{marker::PhantomData, sync::Once};

use windows::{
    core::PWSTR,
    Win32::System::Com::{
        CoIncrementMTAUsage, CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT,
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
    },
};

/// Keeps COM initialised on the current thread for as long as it lives.
pub struct ComGuard {
    initialized: bool,
    /// COM must be uninitialised on the thread that initialised it.
    _not_send: PhantomData<*const ()>,
}

impl ComGuard {
    pub fn new() -> Self {
        Self::with(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }

    /// For threads that block while waiting instead of handling messages.
    pub fn multithreaded() -> Self {
        // The bindings remember parts of WinRT for good. Those would be gone
        // whenever the last thread like this ends, and the next use would crash.
        static KEEP: Once = Once::new();
        KEEP.call_once(|| {
            if let Err(error) = unsafe { CoIncrementMTAUsage() } {
                log::warn!("Could not keep COM ready: {error}");
            }
        });
        Self::with(COINIT_MULTITHREADED)
    }

    fn with(model: COINIT) -> Self {
        // Fails when the thread already uses the other threading model, which
        // is fine: COM is usable, it just is not ours to uninitialise.
        let result = unsafe { CoInitializeEx(None, model) };
        Self {
            initialized: result.is_ok(),
            _not_send: PhantomData,
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.initialized {
            unsafe { CoUninitialize() };
        }
    }
}

/// Takes ownership of a string allocated by the shell. Empty becomes `None`.
pub fn take_string(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    let result = unsafe { text.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
    result.filter(|text| !text.is_empty())
}
