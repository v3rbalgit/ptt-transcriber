//! Output delivery error types.
//!
//! `DeliveryError` represents failures in text injection, clipboard operations,
//! or platform-specific constraints. Errors are domain-level (not backend-specific)
//! to support pluggable implementations.

/// Errors during text output delivery.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DeliveryError {
    /// A required tool (xdotool, wtype, enigo, etc.) is unavailable.
    ///
    /// Includes actionable installation hint for the user.
    #[error("Tool '{tool}' not found. Install with: {hint}")]
    ToolUnavailable { tool: String, hint: String },

    /// Text injection via keyboard simulation failed.
    ///
    /// May indicate process permissions, window focus loss, or unsupported target.
    #[error("Text injection failed: {0}")]
    DeliveryFailed(String),

    /// Clipboard operation failed (read/write).
    ///
    /// Fallback mechanism may be in use if this is returned.
    #[error("Clipboard operation failed: {0}")]
    ClipboardFailed(String),

    /// Operation not supported on this platform or configuration.
    ///
    /// May indicate missing platform features or unsupported desktop environment.
    #[error("Operation not supported on this platform")]
    NotSupported,

    /// Internal error in delivery logic.
    ///
    /// Typically indicates a bug or unrecoverable state.
    #[error("{0}")]
    Internal(String),
}

impl DeliveryError {
    /// Create a `ToolUnavailable` error with installation hint.
    pub fn tool_unavailable(tool: impl Into<String>, hint: impl Into<String>) -> Self {
        Self::ToolUnavailable {
            tool: tool.into(),
            hint: hint.into(),
        }
    }

    /// Create a `DeliveryFailed` error from a message.
    pub fn delivery_failed(msg: impl Into<String>) -> Self {
        Self::DeliveryFailed(msg.into())
    }

    /// Create a `ClipboardFailed` error from a message.
    pub fn clipboard_failed(msg: impl Into<String>) -> Self {
        Self::ClipboardFailed(msg.into())
    }

    /// Create an `Internal` error from a message.
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::Internal(msg.into())
    }
}

/// Result type for output delivery operations.
pub type Result<T> = std::result::Result<T, DeliveryError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_unavailable_error_message() {
        let err = DeliveryError::tool_unavailable("xdotool", "apt install xdotool");
        let msg = err.to_string();
        assert!(msg.contains("xdotool"));
        assert!(msg.contains("apt install xdotool"));
    }

    #[test]
    fn test_delivery_failed_error_message() {
        let err = DeliveryError::delivery_failed("permission denied");
        let msg = err.to_string();
        assert!(msg.contains("permission denied"));
    }

    #[test]
    fn test_clipboard_failed_error_message() {
        let err = DeliveryError::clipboard_failed("read failed");
        let msg = err.to_string();
        assert!(msg.contains("read failed"));
    }

    #[test]
    fn test_not_supported_error_message() {
        let err = DeliveryError::NotSupported;
        let msg = err.to_string();
        assert!(msg.contains("not supported"));
    }

    #[test]
    fn test_internal_error_message() {
        let err = DeliveryError::internal("unexpected null");
        let msg = err.to_string();
        assert!(msg.contains("unexpected null"));
    }

    #[test]
    fn test_error_debug_representation() {
        let err = DeliveryError::tool_unavailable("wtype", "pacman -S wtype");
        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("ToolUnavailable"));
    }

    #[test]
    fn test_result_type_alias_works() {
        let r: Result<()> = Ok(());
        assert!(r.is_ok());

        let err: Result<()> = Err(DeliveryError::NotSupported);
        assert!(err.is_err());
    }
}
