//! App-level output wiring.
//!
//! Bridges the config layer (`OutputMode`) to the output boundary
//! (`DeliveryMode`) and constructs the platform-specific output sink.
//! The only platform-varying piece is the clipboard adapter -- the text
//! injector and delivery logic are shared.

use ptt_config::{OutputConfig, OutputMode};
use ptt_output::platforms::LazyEnigoTextInjector;
#[cfg(target_os = "linux")]
use ptt_output::platforms::linux::LazyX11ClipboardAdapter;
#[cfg(target_os = "macos")]
use ptt_output::platforms::macos::LazyMacosClipboardAdapter;
#[cfg(target_os = "windows")]
use ptt_output::platforms::windows::LazyWindowsClipboardAdapter;
use ptt_output::{DeliveryMethod, DeliveryMode, DirectInjectorSink, OutputError, OutputSink};
use ptt_transcription::Transcript;

#[cfg(target_os = "linux")]
pub type PlatformOutputSink = DirectInjectorSink<LazyX11ClipboardAdapter, LazyEnigoTextInjector>;
#[cfg(target_os = "macos")]
pub type PlatformOutputSink = DirectInjectorSink<LazyMacosClipboardAdapter, LazyEnigoTextInjector>;
#[cfg(target_os = "windows")]
pub type PlatformOutputSink = DirectInjectorSink<LazyWindowsClipboardAdapter, LazyEnigoTextInjector>;

/// Pairs an `OutputSink` with a `DeliveryMode` so callers only need to pass
/// the transcript, not repeat the mode on every delivery call.
///
/// The mode is live-mutable through [`AppOutput::set_mode`] so the settings
/// command can flip Inject ↔ ClipboardOnly without rebuilding the sink (which
/// owns platform handles like the X11 clipboard adapter).
pub struct AppOutput<S> {
    sink: S,
    mode: DeliveryMode,
}

impl<S> AppOutput<S>
where
    S: OutputSink,
{
    /// Wraps an `OutputSink` with the initial delivery mode pulled from config.
    pub const fn new(sink: S, mode: DeliveryMode) -> Self {
        Self { sink, mode }
    }

    /// Returns the active delivery mode. Used by tray status logging at
    /// startup and by tests.
    pub const fn mode(&self) -> DeliveryMode {
        self.mode
    }

    /// Replaces the active delivery mode without rebuilding the sink. Used by
    /// the live-apply path so the next transcript respects the new setting
    /// without restarting the daemon.
    pub const fn set_mode(&mut self, mode: DeliveryMode) {
        self.mode = mode;
    }

    /// Delivers the transcript through the sink using the current mode.
    /// Failures propagate verbatim -- the orchestrator decides how to recover.
    pub fn deliver_transcript(&mut self, transcript: &Transcript) -> Result<DeliveryMethod, OutputError> {
        self.sink.deliver(transcript, self.mode)
    }
}

/// Maps the user-facing `OutputMode` to the internal `DeliveryMode`.
///
/// Config `Inject` always maps to `InjectWithFallback` (clipboard safety net)
/// because hard-failing on injection would silently lose the transcript.
pub const fn delivery_mode_from_config(config: &OutputConfig) -> DeliveryMode {
    match config.mode {
        OutputMode::Inject => DeliveryMode::InjectWithFallback,
        OutputMode::ClipboardOnly => DeliveryMode::ClipboardOnly,
    }
}

/// Constructs the platform-specific `AppOutput` from config.
///
/// Picks the correct lazy clipboard adapter for the build target, pairs it
/// with a lazy text injector, and wires both into a `DirectInjectorSink`.
/// Both adapters defer their underlying OS-resource acquisition until first
/// use -- this keeps clipboard-only output mode usable on hosts where the
/// X11 text-injection backend can't initialize (e.g. when many keyboard
/// layout groups have exhausted free keycodes), and turns inject-mode init
/// failures into per-call clipboard fallbacks instead of daemon bootstrap
/// crashes. No fallible setup happens here -- hence the bare `AppOutput`
/// return rather than `Result`.
pub fn build_platform_output(config: &OutputConfig) -> AppOutput<PlatformOutputSink> {
    #[cfg(target_os = "linux")]
    let clipboard = LazyX11ClipboardAdapter::new();
    #[cfg(target_os = "macos")]
    let clipboard = LazyMacosClipboardAdapter::new();
    #[cfg(target_os = "windows")]
    let clipboard = LazyWindowsClipboardAdapter::new();

    let injector = LazyEnigoTextInjector::new();
    let sink = DirectInjectorSink::new(clipboard, injector);
    AppOutput::new(sink, delivery_mode_from_config(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ptt_output::{DeliveryMethod, DeliveryMode, TextInjectionFailure};

    #[derive(Debug, Clone, Copy)]
    enum FakeSinkBehavior {
        Success,
        Failure,
    }

    #[derive(Debug)]
    struct FakeSink {
        behavior: FakeSinkBehavior,
        calls: usize,
        last_text: Option<String>,
        last_mode: Option<DeliveryMode>,
    }

    impl FakeSink {
        fn success() -> Self {
            Self {
                behavior: FakeSinkBehavior::Success,
                calls: 0,
                last_text: None,
                last_mode: None,
            }
        }

        fn failure() -> Self {
            Self {
                behavior: FakeSinkBehavior::Failure,
                calls: 0,
                last_text: None,
                last_mode: None,
            }
        }
    }

    impl OutputSink for FakeSink {
        fn deliver(&mut self, transcript: &Transcript, mode: DeliveryMode) -> Result<DeliveryMethod, OutputError> {
            self.calls += 1;
            self.last_text = Some(transcript.text().to_owned());
            self.last_mode = Some(mode);

            match self.behavior {
                FakeSinkBehavior::Success => Ok(DeliveryMethod::TextInjection),
                FakeSinkBehavior::Failure => Err(OutputError::TextInjection(TextInjectionFailure::Failed {
                    message: "fake sink failed".to_owned(),
                })),
            }
        }
    }

    fn transcript_fixture() -> Transcript {
        Transcript::new("hello from app output").expect("fixture transcript should be valid")
    }

    #[test]
    fn clipboard_only_mode_maps_to_delivery_mode() {
        let config = OutputConfig {
            mode: OutputMode::ClipboardOnly,
        };

        assert_eq!(delivery_mode_from_config(&config), DeliveryMode::ClipboardOnly);
    }

    #[test]
    fn inject_mode_maps_to_delivery_mode() {
        let config = OutputConfig {
            mode: OutputMode::Inject,
        };

        assert_eq!(delivery_mode_from_config(&config), DeliveryMode::InjectWithFallback);
    }

    #[test]
    fn app_output_forwards_transcript_and_request() {
        let sink = FakeSink::success();
        let mode = DeliveryMode::Inject;
        let mut output = AppOutput::new(sink, mode);

        let outcome = output
            .deliver_transcript(&transcript_fixture())
            .expect("fake sink should succeed");

        assert_eq!(outcome, DeliveryMethod::TextInjection);
        assert_eq!(output.sink.calls, 1);
        assert_eq!(output.sink.last_text, Some("hello from app output".to_owned()));
        assert_eq!(output.sink.last_mode, Some(mode));
    }

    #[test]
    fn app_output_propagates_sink_failures() {
        let sink = FakeSink::failure();
        let mode = DeliveryMode::Inject;
        let mut output = AppOutput::new(sink, mode);

        let error = output
            .deliver_transcript(&transcript_fixture())
            .expect_err("fake sink failure should propagate");

        assert_eq!(
            error,
            OutputError::TextInjection(TextInjectionFailure::Failed {
                message: "fake sink failed".to_owned(),
            })
        );
        assert_eq!(output.sink.calls, 1);
        assert_eq!(output.sink.last_mode, Some(mode));
    }

    #[test]
    fn app_output_returns_delivery_outcome() {
        let sink = FakeSink::success();
        let mut output = AppOutput::new(sink, DeliveryMode::ClipboardOnly);

        let outcome = output
            .deliver_transcript(&transcript_fixture())
            .expect("delivery outcome should be returned");

        assert_eq!(outcome, DeliveryMethod::TextInjection);
    }

    #[test]
    fn app_output_propagates_native_injection_failures() {
        struct FailingInjector;

        impl OutputSink for FailingInjector {
            fn deliver(
                &mut self,
                _transcript: &Transcript,
                _mode: DeliveryMode,
            ) -> Result<DeliveryMethod, OutputError> {
                Err(OutputError::TextInjection(TextInjectionFailure::Failed {
                    message: "native injection unavailable".to_owned(),
                }))
            }
        }

        let mut output = AppOutput::new(FailingInjector, DeliveryMode::Inject);

        let error = output
            .deliver_transcript(&transcript_fixture())
            .expect_err("native injection failure should propagate");

        assert_eq!(
            error,
            OutputError::TextInjection(TextInjectionFailure::Failed {
                message: "native injection unavailable".to_owned(),
            })
        );
    }
}
