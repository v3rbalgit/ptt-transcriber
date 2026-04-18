// NOTE: On Windows, `SendInput()` silently fails when the target window runs at
// a higher integrity level (elevated/admin). This is a UIPI (User Interface
// Privilege Isolation) OS constraint with no practical user-space workaround
// short of code-signing with `uiAccess=true`. Document this to users.

use arboard::{Clipboard, Error as ArboardError};
use enigo::{Enigo, Keyboard, Settings};

use super::shared::{EnigoKeyboardDelegate, InitClipboard, LazyClipboardAdapter};
use crate::error::{ClipboardFailure, TextInjectionFailure};
use crate::sink::ClipboardPort;

/// Windows clipboard adapter backed by `arboard`.
pub struct WindowsClipboardAdapter {
    clipboard: Clipboard,
}

impl WindowsClipboardAdapter {
    /// Creates a new Windows clipboard adapter backed by `arboard`.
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

impl ClipboardPort for WindowsClipboardAdapter {
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
        self.clipboard.set_text(text.to_owned()).map_err(Self::map_write_error)
    }
}

impl InitClipboard for WindowsClipboardAdapter {
    fn init() -> Result<Self, ClipboardFailure> {
        Self::new()
    }
}

/// Lazily initializes the Windows clipboard so injection-first startup paths
/// do not fail before clipboard access is actually needed.
pub type LazyWindowsClipboardAdapter = LazyClipboardAdapter<WindowsClipboardAdapter>;

/// Windows enigo keyboard (SendInput API).
///
/// Can be used from any thread. Note that injection silently fails when the
/// target window is running at a higher integrity level than this process
/// (UIPI limitation).
pub(crate) struct WindowsEnigoKeyboard {
    enigo: Enigo,
}

impl WindowsEnigoKeyboard {
    pub(crate) fn new() -> Result<Self, TextInjectionFailure> {
        let enigo = Enigo::new(&Settings::default()).map_err(|error| TextInjectionFailure::Unavailable {
            message: error.to_string(),
        })?;

        Ok(Self { enigo })
    }
}

impl EnigoKeyboardDelegate for WindowsEnigoKeyboard {
    fn inject_text(&mut self, text: &str) -> Result<(), String> {
        self.enigo.text(text).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lazy_clipboard_starts_uninitialized() {
        let adapter = LazyWindowsClipboardAdapter::new();

        assert!(!adapter.is_initialized());
    }
}
