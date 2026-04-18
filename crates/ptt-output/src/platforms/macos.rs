// THREADING: Both `MacosClipboardAdapter` and `EnigoTextInjector` MUST be used
// from the macOS main thread only. arboard uses NSPasteboard (not thread-safe)
// and enigo uses the TIS keyboard input API (main-thread-only since macOS 10.15).
// The call site in `main.rs` is responsible for honoring this constraint.

use arboard::{Clipboard, Error as ArboardError};
use enigo::{Enigo, Keyboard, Settings};

use super::shared::{EnigoKeyboardDelegate, InitClipboard, LazyClipboardAdapter};
use crate::error::{ClipboardFailure, TextInjectionFailure};
use crate::sink::ClipboardPort;

/// macOS clipboard adapter backed by `arboard` (NSPasteboard).
///
/// Must be constructed and used exclusively on the main thread.
pub struct MacosClipboardAdapter {
    clipboard: Clipboard,
}

impl MacosClipboardAdapter {
    /// Creates a new macOS clipboard adapter backed by `arboard`.
    pub fn new() -> Result<Self, ClipboardFailure> {
        let clipboard = Clipboard::new().map_err(|error| ClipboardFailure::Init {
            message: error.to_string(),
        })?;

        Ok(Self { clipboard })
    }

    fn map_write_error(error: ArboardError) -> ClipboardFailure {
        ClipboardFailure::Write {
            message: error.to_string(),
        }
    }
}

impl ClipboardPort for MacosClipboardAdapter {
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
        self.clipboard.set_text(text.to_owned()).map_err(Self::map_write_error)
    }
}

impl InitClipboard for MacosClipboardAdapter {
    fn init() -> Result<Self, ClipboardFailure> {
        Self::new()
    }
}

/// Lazily initializes the macOS clipboard so injection-first startup paths
/// do not fail before clipboard access is actually needed.
pub type LazyMacosClipboardAdapter = LazyClipboardAdapter<MacosClipboardAdapter>;

/// macOS enigo keyboard (CGEvent / Accessibility API).
///
/// Must be constructed and used exclusively on the main thread.
pub(crate) struct MacosEnigoKeyboard {
    enigo: Enigo,
}

impl MacosEnigoKeyboard {
    // Accessibility permission is required for CGEvent injection. enigo will
    // surface a clear error here if TCC has denied access.
    pub(crate) fn new() -> Result<Self, TextInjectionFailure> {
        let enigo = Enigo::new(&Settings::default()).map_err(|error| TextInjectionFailure::Unavailable {
            message: error.to_string(),
        })?;

        Ok(Self { enigo })
    }
}

impl EnigoKeyboardDelegate for MacosEnigoKeyboard {
    fn inject_text(&mut self, text: &str) -> Result<(), String> {
        self.enigo.text(text).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lazy_clipboard_starts_uninitialized() {
        let adapter = LazyMacosClipboardAdapter::new();

        assert!(!adapter.is_initialized());
    }
}
