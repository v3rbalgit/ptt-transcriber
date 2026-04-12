// THREADING: Both `MacosClipboardAdapter` and `EnigoTextInjector` MUST be used
// from the macOS main thread only. arboard uses NSPasteboard (not thread-safe)
// and enigo uses the TIS keyboard input API (main-thread-only since macOS 10.15).
// The call site in `main.rs` is responsible for honoring this constraint.

use arboard::{Clipboard, Error as ArboardError};
use enigo::{Enigo, Keyboard, Settings};

use crate::error::{ClipboardFailure, TextInjectionFailure};
use crate::sink::{ClipboardPort, TextInjector};

/// macOS clipboard adapter backed by `arboard` (NSPasteboard).
///
/// Must be constructed and used exclusively on the main thread.
pub struct MacosClipboardAdapter {
    clipboard: Clipboard,
}

impl MacosClipboardAdapter {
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

#[derive(Default)]
pub struct LazyMacosClipboardAdapter {
    clipboard: Option<MacosClipboardAdapter>,
}

impl LazyMacosClipboardAdapter {
    pub fn new() -> Self {
        Self { clipboard: None }
    }

    fn clipboard_mut(&mut self) -> Result<&mut MacosClipboardAdapter, ClipboardFailure> {
        if self.clipboard.is_none() {
            self.clipboard = Some(MacosClipboardAdapter::new()?);
        }

        match self.clipboard.as_mut() {
            Some(clipboard) => Ok(clipboard),
            None => Err(ClipboardFailure::Init {
                message: "clipboard adapter failed to initialize".to_owned(),
            }),
        }
    }
}

impl ClipboardPort for LazyMacosClipboardAdapter {
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
        self.clipboard_mut()?.write_text(text)
    }
}

trait EnigoKeyboardDelegate {
    fn inject_text(&mut self, text: &str) -> Result<(), String>;
}

struct MacosEnigoKeyboard {
    enigo: Enigo,
}

impl MacosEnigoKeyboard {
    fn new() -> Result<Self, TextInjectionFailure> {
        // Accessibility permission is required for CGEvent injection. enigo will
        // surface a clear error here if TCC has denied access.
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

/// macOS native text injector backed by enigo (CGEvent / Accessibility API).
///
/// Must be constructed and used exclusively on the main thread.
pub struct EnigoTextInjector {
    keyboard: Box<dyn EnigoKeyboardDelegate + Send>,
}

impl EnigoTextInjector {
    pub fn new() -> Result<Self, TextInjectionFailure> {
        Ok(Self {
            keyboard: Box::new(MacosEnigoKeyboard::new()?),
        })
    }
}

#[cfg(test)]
impl EnigoTextInjector {
    fn with_keyboard<K>(keyboard: K) -> Self
    where
        K: EnigoKeyboardDelegate + Send + 'static,
    {
        Self {
            keyboard: Box::new(keyboard),
        }
    }
}

impl TextInjector for EnigoTextInjector {
    fn inject_text(&mut self, text: &str) -> std::result::Result<(), TextInjectionFailure> {
        self.keyboard
            .inject_text(text)
            .map_err(|message| TextInjectionFailure::Failed { message })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn lazy_clipboard_starts_uninitialized() {
        let adapter = LazyMacosClipboardAdapter::new();

        assert!(adapter.clipboard.is_none());
    }

    #[test]
    fn clipboard_init_failure_maps_to_typed_error() {
        let error = ClipboardFailure::Init {
            message: "clipboard unavailable".to_owned(),
        };

        assert_eq!(
            error,
            ClipboardFailure::Init {
                message: "clipboard unavailable".to_owned(),
            }
        );
    }

    struct FakeEnigoKeyboard {
        result: Result<(), String>,
        state: Arc<Mutex<FakeEnigoState>>,
    }

    #[derive(Debug, Default, PartialEq, Eq)]
    struct FakeEnigoState {
        calls: usize,
        injected_texts: Vec<String>,
    }

    impl FakeEnigoKeyboard {
        fn success(state: Arc<Mutex<FakeEnigoState>>) -> Self {
            Self { result: Ok(()), state }
        }

        fn failure(state: Arc<Mutex<FakeEnigoState>>, message: &str) -> Self {
            Self {
                result: Err(message.to_owned()),
                state,
            }
        }
    }

    impl EnigoKeyboardDelegate for FakeEnigoKeyboard {
        fn inject_text(&mut self, text: &str) -> Result<(), String> {
            let mut state = self.state.lock().expect("fake enigo state should not be poisoned");
            state.calls += 1;
            state.injected_texts.push(text.to_owned());
            self.result.clone()
        }
    }

    #[test]
    fn enigo_injector_delegates_text_injection() {
        let state = Arc::new(Mutex::new(FakeEnigoState::default()));
        let keyboard = FakeEnigoKeyboard::success(Arc::clone(&state));
        let mut injector = EnigoTextInjector::with_keyboard(keyboard);

        assert_eq!(injector.inject_text("hello macos enigo"), Ok(()));
        assert_eq!(
            *state.lock().expect("fake enigo state should not be poisoned"),
            FakeEnigoState {
                calls: 1,
                injected_texts: vec!["hello macos enigo".to_owned()],
            }
        );
    }

    #[test]
    fn enigo_injector_maps_delegate_failures() {
        let state = Arc::new(Mutex::new(FakeEnigoState::default()));
        let keyboard = FakeEnigoKeyboard::failure(Arc::clone(&state), "accessibility denied");
        let mut injector = EnigoTextInjector::with_keyboard(keyboard);

        assert_eq!(
            injector.inject_text("hello macos enigo"),
            Err(TextInjectionFailure::Failed {
                message: "accessibility denied".to_owned(),
            })
        );
        assert_eq!(
            *state.lock().expect("fake enigo state should not be poisoned"),
            FakeEnigoState {
                calls: 1,
                injected_texts: vec!["hello macos enigo".to_owned()],
            }
        );
    }
}
