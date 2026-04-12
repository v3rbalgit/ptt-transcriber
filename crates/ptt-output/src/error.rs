use thiserror::Error;

/// Result type shared across the output boundary.
pub type Result<T> = std::result::Result<T, OutputError>;

/// Clipboard-specific delivery failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClipboardFailure {
    #[error("clipboard is unavailable: {message}")]
    Init { message: String },
    #[error("failed to write clipboard text: {message}")]
    Write { message: String },
}

/// Native text-injection failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TextInjectionFailure {
    #[error("text injection is unavailable on this adapter: {message}")]
    Unavailable { message: String },
    #[error("failed to inject text: {message}")]
    Failed { message: String },
}

/// Errors surfaced by the output boundary.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OutputError {
    #[error(transparent)]
    Clipboard(#[from] ClipboardFailure),
    #[error(transparent)]
    TextInjection(#[from] TextInjectionFailure),
}
