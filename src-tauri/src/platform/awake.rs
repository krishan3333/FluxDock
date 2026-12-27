//! Keeps the computer and its screen on while the user asks for it.

use std::sync::{Mutex, PoisonError};

use windows::{
    core::{w, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            Power::{
                PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired,
                PowerSetRequest,
            },
            SystemServices::POWER_REQUEST_CONTEXT_VERSION,
            Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0},
        },
    },
};

use crate::utils::Result;

/// Windows lists it under `powercfg /requests`, and drops it with the process.
struct Request(HANDLE);

// SAFETY: a kernel handle may be used from any thread.
unsafe impl Send for Request {}

impl Drop for Request {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

static REQUEST: Mutex<Option<Request>> = Mutex::new(None);

pub fn is_on() -> bool {
    REQUEST
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
}

pub fn set(on: bool) -> Result<()> {
    let mut current = REQUEST.lock().unwrap_or_else(PoisonError::into_inner);
    if on != current.is_some() {
        *current = if on { Some(request()?) } else { None };
    }
    Ok(())
}

fn request() -> Result<Request> {
    let context = REASON_CONTEXT {
        Version: POWER_REQUEST_CONTEXT_VERSION,
        Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
        Reason: REASON_CONTEXT_0 {
            SimpleReasonString: PWSTR(w!("Keep awake is on in FluxDock").as_ptr().cast_mut()),
        },
    };
    unsafe {
        let request = Request(PowerCreateRequest(&context)?);
        PowerSetRequest(request.0, PowerRequestSystemRequired)?;
        PowerSetRequest(request.0, PowerRequestDisplayRequired)?;
        Ok(request)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn turns_on_and_off() {
        for on in [true, true, false, false] {
            super::set(on).unwrap();
            assert_eq!(super::is_on(), on);
        }
    }
}
