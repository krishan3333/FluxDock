use serde::{Serialize, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Windows reported an error: {0}")]
    Native(#[from] windows::core::Error),
    #[error("{0}")]
    Tauri(#[from] tauri::Error),
    #[error("Could not access a file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not encode an icon: {0}")]
    Icon(#[from] png::EncodingError),
    #[error("The application is not in the dock")]
    UnknownApp,
    #[error("The window no longer exists")]
    WindowGone,
    #[error("Windows did not allow the window to be changed")]
    Refused,
}

/// Commands report errors to the UI as plain text.
impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
