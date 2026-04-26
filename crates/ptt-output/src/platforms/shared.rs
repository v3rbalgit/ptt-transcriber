use crate::error::{ClipboardFailure, TextInjectionFailure};
use crate::sink::{ClipboardPort, TextInjector};

/// Internal testability seam -- delegates text injection to a concrete
/// keyboard backend so tests can swap in fakes without touching real OS APIs.
pub(super) trait EnigoKeyboardDelegate: Send {
    fn inject_text(&mut self, text: &str) -> Result<(), String>;
}

/// Platform-agnostic text injector backed by enigo.
///
/// Construction is platform-specific (see the `new()` impls gated by
/// `target_os`), but the injection interface is identical across Linux,
/// macOS, and Windows.
pub struct EnigoTextInjector {
    keyboard: Box<dyn EnigoKeyboardDelegate + Send>,
}

impl EnigoTextInjector {
    fn from_keyboard(keyboard: impl EnigoKeyboardDelegate + 'static) -> Self {
        Self {
            keyboard: Box::new(keyboard),
        }
    }
}

#[cfg(target_os = "linux")]
impl EnigoTextInjector {
    /// Creates a text injector backed by the platform's enigo keyboard.
    pub fn new() -> Result<Self, TextInjectionFailure> {
        Ok(Self::from_keyboard(super::linux::X11EnigoKeyboard::new()?))
    }
}

#[cfg(target_os = "macos")]
impl EnigoTextInjector {
    /// Creates a text injector backed by the platform's enigo keyboard.
    pub fn new() -> Result<Self, TextInjectionFailure> {
        Ok(Self::from_keyboard(super::macos::MacosEnigoKeyboard::new()?))
    }
}

#[cfg(target_os = "windows")]
impl EnigoTextInjector {
    /// Creates a text injector backed by the platform's enigo keyboard.
    pub fn new() -> Result<Self, TextInjectionFailure> {
        Ok(Self::from_keyboard(super::windows::WindowsEnigoKeyboard::new()?))
    }
}

#[cfg(test)]
impl EnigoTextInjector {
    fn with_keyboard(keyboard: impl EnigoKeyboardDelegate + 'static) -> Self {
        Self::from_keyboard(keyboard)
    }
}

impl TextInjector for EnigoTextInjector {
    fn inject_text(&mut self, text: &str) -> std::result::Result<(), TextInjectionFailure> {
        self.keyboard
            .inject_text(text)
            .map_err(|message| TextInjectionFailure::Failed { message })
    }
}

/// Lazily initializes an `EnigoTextInjector` on first injection.
///
/// `EnigoTextInjector::new()` connects to the platform input backend (X11
/// XTest on Linux, CGEvent on macOS, SendInput on Windows). On X11 with
/// many keyboard layout groups loaded, that connection can fail at
/// construction time because enigo's x11rb backend exhausts free keycodes
/// trying to reserve a slot to remap. Deferring construction lets
/// clipboard-only output mode work even on systems where the injector
/// would otherwise refuse to initialize, and turns the failure mode for
/// inject mode into a per-call clipboard fallback rather than a daemon
/// bootstrap crash.
#[derive(Default)]
pub struct LazyEnigoTextInjector {
    inner: Option<EnigoTextInjector>,
}

impl LazyEnigoTextInjector {
    /// Creates an uninitialized injector. The underlying enigo connection is
    /// established on the first call to `inject_text`.
    pub const fn new() -> Self {
        Self { inner: None }
    }

    #[cfg(test)]
    pub(super) const fn is_initialized(&self) -> bool {
        self.inner.is_some()
    }
}

impl TextInjector for LazyEnigoTextInjector {
    fn inject_text(&mut self, text: &str) -> std::result::Result<(), TextInjectionFailure> {
        let injector = match self.inner.as_mut() {
            Some(injector) => injector,
            None => {
                self.inner = Some(EnigoTextInjector::new()?);
                self.inner.as_mut().expect("injector was just initialized")
            }
        };
        injector.inject_text(text)
    }
}

/// Lazy initialization trait for clipboard adapters.
///
/// Each platform clipboard type implements this with its platform-specific
/// construction logic so that `LazyClipboardAdapter` can defer initialization
/// until the first write.
pub(super) trait InitClipboard: Sized {
    fn init() -> Result<Self, ClipboardFailure>;
}

/// Lazily initializes a clipboard adapter on first use.
///
/// Defers clipboard construction until the first write so that
/// injection-first startup paths do not fail before clipboard
/// access is actually needed.
pub struct LazyClipboardAdapter<C> {
    inner: Option<C>,
}

impl<C> Default for LazyClipboardAdapter<C> {
    fn default() -> Self {
        Self { inner: None }
    }
}

impl<C> LazyClipboardAdapter<C> {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub(super) const fn is_initialized(&self) -> bool {
        self.inner.is_some()
    }
}

impl<C: ClipboardPort + InitClipboard> ClipboardPort for LazyClipboardAdapter<C> {
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
        let clipboard = match self.inner.as_mut() {
            Some(c) => c,
            None => {
                self.inner = Some(C::init()?);
                self.inner.as_mut().expect("clipboard was just initialized")
            }
        };
        clipboard.write_text(text)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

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
    fn lazy_text_injector_starts_uninitialized() {
        // The platform-specific EnigoTextInjector::new() isn't called until
        // the first inject_text -- this guards against accidental eager init
        // (which would defeat the whole point on X11 keycode-exhausted hosts).
        let injector = LazyEnigoTextInjector::new();
        assert!(!injector.is_initialized());
    }

    #[test]
    fn enigo_injector_maps_delegate_failures() {
        let state = Arc::new(Mutex::new(FakeEnigoState::default()));
        let keyboard = FakeEnigoKeyboard::failure(Arc::clone(&state), "backend connection lost");
        let mut injector = EnigoTextInjector::with_keyboard(keyboard);

        assert_eq!(
            injector.inject_text("hello enigo"),
            Err(TextInjectionFailure::Failed {
                message: "backend connection lost".to_owned(),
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
}
