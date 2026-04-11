use thiserror::Error;

/// Result type shared across the output boundary.
pub type Result<T> = std::result::Result<T, OutputError>;

/// Clipboard-specific delivery failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClipboardFailure {
    #[error("clipboard is unavailable: {message}")]
    Init { message: String },
    #[error("failed to read clipboard: {message}")]
    Read { message: String },
    #[error("failed to write clipboard text: {message}")]
    Write { message: String },
    #[error("failed to restore clipboard: {message}")]
    Restore { message: String },
}

/// Paste-trigger failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PasteFailure {
    #[error("paste delivery is unavailable on this adapter")]
    Unavailable,
    #[error("failed to trigger paste delivery: {message}")]
    Trigger { message: String },
}

/// Errors surfaced by the output boundary.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OutputError {
    #[error(transparent)]
    Clipboard(#[from] ClipboardFailure),
    #[error(transparent)]
    Paste(#[from] PasteFailure),
}
