//! Error type used throughout the password store.
//!
//! Rust does not use integer return codes the way C does. Fallible functions
//! return [`Result<T>`], which is either `Ok(value)` or `Err(error)`. The `?`
//! operator returns early from the current function when it sees `Err`.
//!
//! User-facing failures become a short message on stderr and exit status 1,
//! matching the original `pass` `die` helper.

use std::fmt;
use std::io;

/// Convenient alias so signatures can say `Result<Foo>` instead of
/// `Result<Foo, PassError>`.
pub type Result<T> = std::result::Result<T, PassError>;

/// Every recoverable failure in this program.
#[derive(Debug)]
pub enum PassError {
    /// A message that is safe to print. Never put a password in here.
    Message(String),
    /// An I/O error plus the path or action that failed.
    Io { context: String, source: io::Error },
}

impl PassError {
    pub fn msg(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }

    pub fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

impl fmt::Display for PassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(text) => write!(f, "{text}"),
            Self::Io { context, source } => write!(f, "{context}: {source}"),
        }
    }
}

impl std::error::Error for PassError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Message(_) => None,
        }
    }
}

impl From<io::Error> for PassError {
    fn from(source: io::Error) -> Self {
        Self::Io {
            context: "I/O error".to_string(),
            source,
        }
    }
}

/// Print `error` to stderr and terminate with status 1.
///
/// `-> !` means this function never returns. The compiler knows that, so
/// callers do not need a dummy return value afterwards.
pub fn die(error: impl fmt::Display) -> ! {
    eprintln!("{error}");
    // Wipe any registered temp directories before leaving. Drop handlers on
    // the current stack would not run after `process::exit`, so we clean up
    // explicitly.
    crate::temp::wipe_all_registered();
    std::process::exit(1);
}
