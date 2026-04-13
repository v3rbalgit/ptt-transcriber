//! Output delivery traits and composite sink.
//!
//! The three traits (`OutputSink`, `ClipboardPort`, `TextInjector`) form
//! narrow seams that isolate the app from OS-specific clipboard and input
//! simulation APIs, making the full delivery flow testable with fakes.

use ptt_transcription::Transcript;

use crate::delivery::{DeliveryMethod, DeliveryMode};
use crate::error::{ClipboardFailure, OutputError, Result, TextInjectionFailure};

/// Top-level delivery contract: take a transcript and a desired mode,
/// deliver it somehow, and report what actually happened. Platform adapters
/// implement this; the app only depends on this trait.
pub trait OutputSink: Send {
    /// Delivers the transcript using the requested mode and returns which
    /// method was actually used.
    fn deliver(&mut self, transcript: &Transcript, mode: DeliveryMode) -> Result<DeliveryMethod>;
}

/// Write-only clipboard access. Separated from `OutputSink` so the
/// clipboard and injector can be tested and swapped independently.
pub trait ClipboardPort {
    /// Writes the given text to the system clipboard.
    fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure>;
}

/// Native keystroke injection (e.g. enigo/xdotool). Separated from
/// `OutputSink` for the same testability reason as `ClipboardPort`.
pub trait TextInjector {
    /// Simulates keyboard input to type the given text into the focused window.
    fn inject_text(&mut self, text: &str) -> std::result::Result<(), TextInjectionFailure>;
}

/// Composite `OutputSink` that owns a clipboard and an injector and routes
/// delivery based on the requested `DeliveryMode`. In `InjectWithFallback`
/// mode (the production default), a failed injection is logged and the
/// transcript is written to the clipboard instead.
#[derive(Debug)]
pub struct DirectInjectorSink<C, I> {
    clipboard: C,
    injector: I,
}

impl<C, I> DirectInjectorSink<C, I> {
    /// Creates a new composite sink from a clipboard and an injector.
    pub const fn new(clipboard: C, injector: I) -> Self {
        Self { clipboard, injector }
    }
}

impl<C, I> OutputSink for DirectInjectorSink<C, I>
where
    C: ClipboardPort + Send,
    I: TextInjector + Send,
{
    fn deliver(&mut self, transcript: &Transcript, mode: DeliveryMode) -> Result<DeliveryMethod> {
        match mode {
            DeliveryMode::ClipboardOnly => {
                self.clipboard.write_text(transcript.text())?;
                Ok(DeliveryMethod::ClipboardOnly)
            }
            DeliveryMode::Inject => match self.injector.inject_text(transcript.text()) {
                Ok(()) => Ok(DeliveryMethod::TextInjection),
                Err(error) => Err(OutputError::TextInjection(error)),
            },
            DeliveryMode::InjectWithFallback => match self.injector.inject_text(transcript.text()) {
                Ok(()) => Ok(DeliveryMethod::TextInjection),
                Err(error) => {
                    tracing::warn!(%error, "text injection failed, falling back to clipboard");
                    self.clipboard.write_text(transcript.text())?;
                    Ok(DeliveryMethod::ClipboardOnly)
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum FakeClipboardBehavior {
        Healthy,
        WriteFails,
    }

    #[derive(Debug, Clone)]
    struct FakeClipboard {
        current: Option<String>,
        behavior: FakeClipboardBehavior,
        writes: Vec<String>,
    }

    impl FakeClipboard {
        fn healthy() -> Self {
            Self {
                current: Some("existing clipboard".to_owned()),
                behavior: FakeClipboardBehavior::Healthy,
                writes: Vec::new(),
            }
        }

        fn with_behavior(behavior: FakeClipboardBehavior) -> Self {
            Self {
                behavior,
                ..Self::healthy()
            }
        }
    }

    impl ClipboardPort for FakeClipboard {
        fn write_text(&mut self, text: &str) -> std::result::Result<(), ClipboardFailure> {
            if self.behavior == FakeClipboardBehavior::WriteFails {
                return Err(ClipboardFailure::Write {
                    message: "clipboard write failed".to_owned(),
                });
            }

            self.current = Some(text.to_owned());
            self.writes.push(text.to_owned());
            Ok(())
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FakeInjectorBehavior {
        Success,
        Failed,
    }

    #[derive(Debug, Clone)]
    struct FakeInjector {
        behavior: FakeInjectorBehavior,
        calls: usize,
        injected_texts: Vec<String>,
    }

    impl FakeInjector {
        fn new(behavior: FakeInjectorBehavior) -> Self {
            Self {
                behavior,
                calls: 0,
                injected_texts: Vec::new(),
            }
        }
    }

    impl TextInjector for FakeInjector {
        fn inject_text(&mut self, text: &str) -> std::result::Result<(), TextInjectionFailure> {
            self.calls += 1;
            self.injected_texts.push(text.to_owned());

            match self.behavior {
                FakeInjectorBehavior::Success => Ok(()),
                FakeInjectorBehavior::Failed => Err(TextInjectionFailure::Failed {
                    message: "native injection failed".to_owned(),
                }),
            }
        }
    }

    fn transcript_fixture() -> Transcript {
        Transcript::new("hello output boundary").expect("fixture transcript should be valid")
    }

    #[test]
    fn clipboard_only_delivery_writes_without_paste() {
        let clipboard = FakeClipboard::healthy();
        let injector = FakeInjector::new(FakeInjectorBehavior::Success);
        let mut sink = DirectInjectorSink::new(clipboard, injector);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryMode::ClipboardOnly)
            .expect("clipboard-only delivery should succeed");

        assert_eq!(outcome, DeliveryMethod::ClipboardOnly);
        assert_eq!(sink.clipboard.writes, vec!["hello output boundary".to_owned()]);
        assert_eq!(sink.injector.calls, 0);
    }

    #[test]
    fn clipboard_write_failure_is_reported() {
        let clipboard = FakeClipboard::with_behavior(FakeClipboardBehavior::WriteFails);
        let injector = FakeInjector::new(FakeInjectorBehavior::Success);
        let mut sink = DirectInjectorSink::new(clipboard, injector);

        let error = sink
            .deliver(&transcript_fixture(), DeliveryMode::ClipboardOnly)
            .expect_err("clipboard write failure should be surfaced");

        assert_eq!(
            error,
            OutputError::Clipboard(ClipboardFailure::Write {
                message: "clipboard write failed".to_owned(),
            })
        );
    }

    #[test]
    fn text_injection_delivery_succeeds_without_touching_clipboard() {
        let clipboard = FakeClipboard::healthy();
        let injector = FakeInjector::new(FakeInjectorBehavior::Success);
        let mut sink = DirectInjectorSink::new(clipboard, injector);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryMode::Inject)
            .expect("native injection should succeed");

        assert_eq!(outcome, DeliveryMethod::TextInjection);
        assert_eq!(sink.injector.calls, 1);
        assert_eq!(sink.injector.injected_texts, vec!["hello output boundary".to_owned()]);
        assert_eq!(sink.clipboard.writes, Vec::<String>::new());
    }

    #[test]
    fn text_injection_failure_is_reported() {
        let clipboard = FakeClipboard::healthy();
        let injector = FakeInjector::new(FakeInjectorBehavior::Failed);
        let mut sink = DirectInjectorSink::new(clipboard, injector);

        let error = sink
            .deliver(&transcript_fixture(), DeliveryMode::Inject)
            .expect_err("native injection failure should be surfaced");

        assert_eq!(
            error,
            OutputError::TextInjection(TextInjectionFailure::Failed {
                message: "native injection failed".to_owned(),
            })
        );
        assert_eq!(sink.clipboard.writes, Vec::<String>::new());
    }

    #[test]
    fn inject_with_fallback_succeeds_via_injection_when_available() {
        let clipboard = FakeClipboard::healthy();
        let injector = FakeInjector::new(FakeInjectorBehavior::Success);
        let mut sink = DirectInjectorSink::new(clipboard, injector);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryMode::InjectWithFallback)
            .expect("injection should succeed without touching clipboard");

        assert_eq!(outcome, DeliveryMethod::TextInjection);
        assert_eq!(sink.injector.calls, 1);
        assert_eq!(sink.clipboard.writes, Vec::<String>::new());
    }

    #[test]
    fn inject_with_fallback_writes_clipboard_when_injection_fails() {
        let clipboard = FakeClipboard::healthy();
        let injector = FakeInjector::new(FakeInjectorBehavior::Failed);
        let mut sink = DirectInjectorSink::new(clipboard, injector);

        let outcome = sink
            .deliver(&transcript_fixture(), DeliveryMode::InjectWithFallback)
            .expect("clipboard fallback should succeed after injection failure");

        assert_eq!(outcome, DeliveryMethod::ClipboardOnly);
        assert_eq!(sink.injector.calls, 1);
        assert_eq!(sink.clipboard.writes, vec!["hello output boundary".to_owned()]);
    }

    #[test]
    fn inject_with_fallback_reports_error_when_clipboard_also_fails() {
        let clipboard = FakeClipboard::with_behavior(FakeClipboardBehavior::WriteFails);
        let injector = FakeInjector::new(FakeInjectorBehavior::Failed);
        let mut sink = DirectInjectorSink::new(clipboard, injector);

        let error = sink
            .deliver(&transcript_fixture(), DeliveryMode::InjectWithFallback)
            .expect_err("error should surface when both injection and clipboard fail");

        assert_eq!(
            error,
            OutputError::Clipboard(ClipboardFailure::Write {
                message: "clipboard write failed".to_owned(),
            })
        );
    }
}
