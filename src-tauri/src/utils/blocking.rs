use super::Result;

/// Runs something slow on a thread that is meant to wait. The ones that carry
/// out commands are few, and a download or a question to the user would keep one
/// from everything else.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work).await?
}
