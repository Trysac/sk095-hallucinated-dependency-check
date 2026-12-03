#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

mod catalog;
mod check;
mod cli;
mod manifest;
mod render;

use std::fmt;

pub use catalog::Catalog;
pub use check::{Finding, check_path};
pub use cli::{Outcome, USAGE, run};
pub use render::{render_json, render_md};

/// Largest manifest, lockfile or catalog file that is read, in bytes.
pub const MAX_FILE_BYTES: u64 = 1_048_576;
/// Most directory entries visited in one scan.
pub const MAX_ENTRIES: usize = 10_000;
/// Deepest directory level scanned below the given path.
pub const MAX_DEPTH: usize = 8;
/// Longest dependency name that is checked, in bytes.
pub const MAX_NAME_BYTES: usize = 214;

/// Why a scan or a command was rejected. Every variant has a stable [`Error::code`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Bad command line, unsupported file or malformed catalog line.
    Usage(String),
    /// A file or directory could not be read.
    Io(String),
    /// A file is larger than [`MAX_FILE_BYTES`].
    TooLarge(String),
    /// The scan visited more than [`MAX_ENTRIES`] entries.
    Limit(String),
}

impl Error {
    /// Stable machine-readable code: `usage`, `io`, `too_large` or `limit`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Usage(_) => "usage",
            Self::Io(_) => "io",
            Self::TooLarge(_) => "too_large",
            Self::Limit(_) => "limit",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Usage(t) | Self::Io(t) | Self::TooLarge(t) | Self::Limit(t) => t,
        };
        let clipped: String = text.chars().take(200).collect();
        write!(f, "{}: {clipped}", self.code())
    }
}

impl std::error::Error for Error {}
