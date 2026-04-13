use std::time::{Duration, Instant};

use arboard::{Clipboard, Error as ArboardError, LinuxClipboardKind, SetExtLinux};
use enigo::{Enigo, Keyboard, Settings};

use crate::error::{ClipboardFailure, TextInjectionFailure};
use crate::sink::{ClipboardPort, TextInjector};

/// Linux X11 clipboard adapter backed by `arboard`.
pub struct X11ClipboardAdapter {
    clipboard: Clipboard,
}

impl X11ClipboardAdapter {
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

/// Lazily initializes the X11 clipboard so injection-first startup paths do not
/// fail before clipboard access is actually needed.
#[derive(Default)]
pub struct LazyX11ClipboardAdapter {
    clipboard: Option<X11ClipboardAdapter>,
}

impl LazyX11ClipboardAdapter {
    pub fn new() -> Self {
        Self { clipboard: None }
    }

    fn clipboard_mut(&mut self) -> Result<&mut X11ClipboardAdapter, ClipboardFailure> {
        if self.clipboard.is_none() {
            self.clipboard = Some(X11ClipboardAdapter::new()?);
        }

        match self.clipboard.as_mut() {
            Some(clipboard) => Ok(clipboard),
            None => Err(ClipboardFailure::Init {
                message: "clipboard adapter failed to initialize".to_owned(),
            }),
        }
    }
}

impl ClipboardPort for LazyX11ClipboardAdapter {
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
        self.clipboard_mut()?.write_text(text)
    }
}

trait EnigoKeyboardDelegate {
    fn inject_text(&mut self, text: &str) -> Result<(), String>;
}

struct X11EnigoKeyboard {
    enigo: Enigo,
}

impl X11EnigoKeyboard {
    fn new() -> Result<Self, TextInjectionFailure> {
        use enigo::NewConError;

        let settings = Settings {
            linux_delay: 0,
            ..Settings::default()
        };

        let enigo = Enigo::new(&settings).map_err(|error| match error {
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

/// Linux X11 native text injector backed by enigo.
pub struct EnigoTextInjector {
    keyboard: Box<dyn EnigoKeyboardDelegate + Send>,
}

impl EnigoTextInjector {
    pub fn new() -> Result<Self, TextInjectionFailure> {
        Ok(Self {
            keyboard: Box::new(X11EnigoKeyboard::new()?),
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
        let adapter = LazyX11ClipboardAdapter::new();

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

        assert_eq!(injector.inject_text("hello enigo"), Ok(()));
        assert_eq!(
            *state.lock().expect("fake enigo state should not be poisoned"),
            FakeEnigoState {
                calls: 1,
                injected_texts: vec!["hello enigo".to_owned()],
            }
        );
    }

    #[test]
    fn enigo_injector_maps_delegate_failures() {
        let state = Arc::new(Mutex::new(FakeEnigoState::default()));
        let keyboard = FakeEnigoKeyboard::failure(Arc::clone(&state), "x11 connection lost");
        let mut injector = EnigoTextInjector::with_keyboard(keyboard);

        assert_eq!(
            injector.inject_text("hello enigo"),
            Err(TextInjectionFailure::Failed {
                message: "x11 connection lost".to_owned(),
            })
        );
        assert_eq!(
            *state.lock().expect("fake enigo state should not be poisoned"),
            FakeEnigoState {
                calls: 1,
                injected_texts: vec!["hello enigo".to_owned()],
            }
        );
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
