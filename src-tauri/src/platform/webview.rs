//! What the dock needs from WebView2 beyond what Tauri offers.

use tauri::webview::PlatformWebview;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    },
    ProcessFailedEventHandler,
};

use crate::utils::Result;

/// The first part is what Tauri uses by default. Drawing on the processor halves
/// memory use, because no graphics driver is loaded, and leaves a second graphics
/// card asleep. Every window must use the same arguments.
pub const BROWSER_ARGUMENTS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The page crashed or hangs; loading it again is enough.
    Page,
    /// Everything WebView2 runs is gone, so the window is of no use any more.
    Browser,
}

/// Reports crashes the page itself cannot. WebView2 replaces its other helper
/// processes without help.
pub fn on_failure(webview: &PlatformWebview, report: impl Fn(Failure) + 'static) -> Result<()> {
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, details| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        if let Some(details) = details {
            unsafe { details.ProcessFailedKind(&mut kind)? };
            log::error!("A WebView2 process failed (kind {})", kind.0);
            match kind {
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => report(Failure::Browser),
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                    report(Failure::Page)
                }
                _ => {}
            }
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe {
        webview
            .controller()
            .CoreWebView2()?
            .add_ProcessFailed(&handler, &mut token)?
    };
    Ok(())
}
