//! Output error types. Variants are self-documenting via `thiserror` messages.

use thiserror::Error;

/// Result type shared across the output boundary.
pub type Result<T> = std::result::Result<T, OutputError>;

/// Clipboard-specific delivery failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClipboardFailure {
    /// The clipboard subsystem could not be initialized.
    #[error("clipboard is unavailable: {message}")]
    Init {
        /// Description of the initialization failure.
        message: String,
    },
    /// A write to the clipboard failed.
    #[error("failed to write clipboard text: {message}")]
    Write {
        /// Description of the write failure.
        message: String,
    },
}

/// Native text-injection failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TextInjectionFailure {
    /// The injector could not initialize because the process lacks permission to
    /// simulate input (for example, the X11 session denied access or macOS
    /// Accessibility is not granted). The user must grant the required
    /// permission and restart the application.
    #[error("permission denied for text injection: {message}")]
    PermissionDenied {
        /// Description of the permission failure.
        message: String,
    },
    /// The injector backend is not available on this session (for example, no
    /// display server connection could be established).
    #[error("text injection is unavailable on this adapter: {message}")]
    Unavailable {
        /// Description of the availability failure.
        message: String,
    },
    /// Injection was attempted but the display server rejected the input event.
    #[error("failed to inject text: {message}")]
    Failed {
        /// Description of the injection failure.
        message: String,
    },
}

/// Errors surfaced by the output boundary.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OutputError {
    /// A clipboard operation failed.
    #[error(transparent)]
    Clipboard(#[from] ClipboardFailure),
    /// A text injection operation failed.
    #[error(transparent)]
    TextInjection(#[from] TextInjectionFailure),
}
