use std::time::{Duration, Instant};

use arboard::{Clipboard, Error as ArboardError, LinuxClipboardKind, SetExtLinux};
use enigo::{Enigo, Keyboard, Settings};

use super::shared::{EnigoKeyboardDelegate, InitClipboard, LazyClipboardAdapter};
use crate::error::{ClipboardFailure, TextInjectionFailure};
use crate::sink::ClipboardPort;

/// Linux X11 clipboard adapter backed by `arboard`.
pub struct X11ClipboardAdapter {
    clipboard: Clipboard,
}

impl X11ClipboardAdapter {
    /// Creates a new X11 clipboard adapter backed by `arboard`.
    pub fn new() -> Result<Self, ClipboardFailure> {
        let clipboard = Clipboard::new().map_err(|error| ClipboardFailure::Init {
            message: error.to_string(),
        })?;

        Ok(Self { clipboard })
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "called as map_err callback which passes the error by value"
    )]
    fn map_write_error(error: ArboardError) -> ClipboardFailure {
        ClipboardFailure::Write {
            message: error.to_string(),
        }
    }

    fn write_selection(&mut self, selection: LinuxClipboardKind, text: &str) -> Result<(), ClipboardFailure> {
        self.clipboard
            .set()
            .clipboard(selection)
            .wait_until(Instant::now() + Duration::from_millis(250))
            .text(text.to_owned())
            .map_err(Self::map_write_error)
    }
}

impl ClipboardPort for X11ClipboardAdapter {
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
        self.write_selection(LinuxClipboardKind::Clipboard, text)?;
        self.write_selection(LinuxClipboardKind::Primary, text)
    }
}

impl InitClipboard for X11ClipboardAdapter {
    fn init() -> Result<Self, ClipboardFailure> {
        Self::new()
    }
}

/// Lazily initializes the X11 clipboard so injection-first startup paths do not
/// fail before clipboard access is actually needed.
pub type LazyX11ClipboardAdapter = LazyClipboardAdapter<X11ClipboardAdapter>;

/// Linux X11 enigo keyboard using the default x11rb backend.
///
/// Uses x11rb (XTest extension) rather than xdo/xdotool because libxdo's
/// `XKeysymToKeycode` resolves keycodes across all XKB groups, producing
/// wrong characters when multiple keyboard layouts are configured.
pub(crate) struct X11EnigoKeyboard {
    enigo: Enigo,
}

impl X11EnigoKeyboard {
    pub(crate) fn new() -> Result<Self, TextInjectionFailure> {
        use enigo::NewConError;

        let enigo = Enigo::new(&Settings::default()).map_err(|error| match error {
            NewConError::NoPermission => TextInjectionFailure::PermissionDenied {
                message: error.to_string(),
            },
            _ => TextInjectionFailure::Unavailable {
                message: error.to_string(),
            },
        })?;

        Ok(Self { enigo })
    }
}

impl EnigoKeyboardDelegate for X11EnigoKeyboard {
    fn inject_text(&mut self, text: &str) -> Result<(), String> {
        self.enigo.text(text).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lazy_clipboard_starts_uninitialized() {
        let adapter = LazyX11ClipboardAdapter::new();

        assert!(!adapter.is_initialized());
    }

    #[test]
    fn permission_denied_variant_is_distinct_from_unavailable() {
        let permission_denied = TextInjectionFailure::PermissionDenied {
            message: "access denied by X11 server".to_owned(),
        };
        let unavailable = TextInjectionFailure::Unavailable {
            message: "no display connection".to_owned(),
        };

        assert_ne!(permission_denied, unavailable);
        assert!(permission_denied.to_string().contains("permission denied"));
        assert!(unavailable.to_string().contains("unavailable"));
    }
}
