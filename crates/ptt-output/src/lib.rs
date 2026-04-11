//! Output delivery abstraction for push-to-talk transcription.
//!
//! This crate provides a trait-based abstraction for delivering transcribed text
//! to the user's active input field. Multiple backends are supported:
//! - Text injection (xdotool on X11, enigo on macOS/Windows)
//! - Clipboard paste (fallback when injection unavailable)
//! - Platform-specific implementations with graceful degradation
//!
//! # Design Principles
//!
//! - **Trait-based abstraction**: Single `OutputDelivery` trait with pluggable implementations
//! - **Typed errors**: Domain-level error hierarchy (not backend-specific)
//! - **Testability**: Fake implementation with configurable failure modes
//! - **Fallback contracts**: Graceful degradation through fallback chains
//!
//! # Example
//!
//! ```ignore
//! use ptt_output::{OutputDelivery, DeliveryError, create_output_delivery};
//! use ptt_config::OutputConfig;
//!
//! let config = OutputConfig::default();
//! let mut delivery = create_output_delivery(&config)?;
//! delivery.deliver("Hello, world!")?;
//! ```

pub mod error;

pub use error::{DeliveryError, Result};

/// Text output delivery to active window or clipboard.
///
/// Implementations may use keyboard simulation (xdotool, enigo) or clipboard
/// operations (xclip, arboard) depending on platform and availability.
///
/// All methods should be non-blocking for desktop responsiveness.
pub trait OutputDelivery: Send {
    /// Deliver text to the user's active input field.
    ///
    /// Implementations may:
    /// - Simulate keyboard input (text injection)
    /// - Write to clipboard and trigger paste
    /// - Fall back through a chain of strategies
    ///
    /// # Errors
    ///
    /// Returns `DeliveryError` if injection fails, clipboard unavailable, or
    /// platform constraints prevent delivery.
    fn deliver(&mut self, text: &str) -> Result<()>;
}

/// Create an output delivery implementation based on configuration.
///
/// Selects the appropriate backend for the current platform and returns
/// a trait object suitable for long-lived use.
///
/// # Errors
///
/// Returns `DeliveryError::NotSupported` if the platform is unsupported
/// or required dependencies are missing.
///
/// # Example
///
/// ```ignore
/// let config = OutputConfig { strategy: OutputStrategy::InjectWithFallback, .. };
/// let delivery = create_output_delivery(&config)?;
/// ```
pub fn create_output_delivery(
    _config: &ptt_config::OutputConfig,
) -> Result<Box<dyn OutputDelivery>> {
    // TODO: Platform-specific selection logic (Week 2-3)
    // - Linux: X11 (xdotool) + Wayland fallback (wtype/ydotool)
    // - macOS: enigo + clipboard
    // - Windows: enigo SendInput + clipboard

    Err(DeliveryError::NotSupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_delivery_trait_is_object_safe() {
        // Verifies that OutputDelivery can be used as trait object
        let _: Box<dyn OutputDelivery> = Box::new(MockDelivery::new());
    }

    #[test]
    fn test_create_output_delivery_returns_err_not_supported() {
        let config = ptt_config::OutputConfig::default();
        let result = create_output_delivery(&config);
        assert!(matches!(
            result,
            Err(DeliveryError::NotSupported)
        ));
    }

    /// Mock implementation for testing (in-memory, no I/O).
    struct MockDelivery {
        delivered_texts: Vec<String>,
    }

    impl MockDelivery {
        fn new() -> Self {
            Self {
                delivered_texts: Vec::new(),
            }
        }

        #[allow(dead_code)]
        fn delivered_texts(&self) -> &[String] {
            &self.delivered_texts
        }
    }

    impl OutputDelivery for MockDelivery {
        fn deliver(&mut self, text: &str) -> Result<()> {
            self.delivered_texts.push(text.to_string());
            Ok(())
        }
    }

    #[test]
    fn test_mock_delivery_records_text() {
        let mut mock = MockDelivery::new();
        assert!(mock.deliver("hello").is_ok());
        assert!(mock.deliver("world").is_ok());
        assert_eq!(mock.delivered_texts(), &["hello", "world"]);
    }

    #[test]
    fn test_mock_delivery_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<MockDelivery>();
    }
}
