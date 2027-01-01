use std::borrow::Cow;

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
    #[error("Could not encode a picture: {0}")]
    Encoding(#[from] png::EncodingError),
    #[error("Could not read an icon: {0}")]
    Icon(String),
    #[error("That setting is not valid: {0}")]
    Preference(#[from] serde_json::Error),
    #[error("That shortcut cannot be used")]
    Shortcut,
    #[error("Another program already uses that shortcut")]
    ShortcutTaken,
    #[error("The application is not in the dock")]
    UnknownApp,
    #[error("The window no longer exists")]
    WindowGone,
    #[error("Windows did not allow the change")]
    Refused,
    #[error("Windows does not remember that network")]
    UnknownNetwork,
    #[error("That sound device is not connected")]
    UnknownDevice,
    #[error("The brightness of this screen cannot be changed")]
    Brightness,
    #[error("{0}")]
    Control(&'static str),
    #[error("It is no longer in the clipboard history")]
    ClipGone,
    #[error("That notification is no longer there")]
    NoticeGone,
    #[error("{0}")]
    Todo(&'static str),
    #[error("It is no longer on the shelf")]
    NotOnShelf,
    #[error("It is no longer there. It may have been moved or deleted")]
    FileGone,
    #[error("Its drive or network does not answer")]
    DriveSilent,
    #[error("That cannot be put in the Recycle Bin from here")]
    NotRecyclable,
    #[error("This application cannot open files from the dock")]
    OpenWith,
    #[error("The recent items of this application could not be read")]
    JumpList,
    #[error("That item can no longer be opened")]
    JumpItem,
    #[error("That address cannot be opened")]
    Address,
    #[error("The service could not be reached")]
    Unreachable,
    #[error("The service gave no usable answer")]
    BadAnswer,
    #[error("Turn on the weather first")]
    WeatherOff,
    #[error("Type between 2 and 80 letters")]
    PlaceName,
    /// Anything else worth telling the user, in words for them.
    #[error("{0}")]
    Told(Cow<'static, str>),
}

impl Error {
    /// For words that are always the same.
    pub const fn told(text: &'static str) -> Self {
        Self::Told(Cow::Borrowed(text))
    }
}

/// Commands report errors to the UI as plain text.
impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
