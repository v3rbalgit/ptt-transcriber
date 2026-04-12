use ptt_config::{OutputConfig, OutputMode};
#[cfg(target_os = "linux")]
use ptt_output::platforms::linux::{EnigoTextInjector, LazyX11ClipboardAdapter};
#[cfg(target_os = "macos")]
use ptt_output::platforms::macos::{EnigoTextInjector as MacosEnigoTextInjector, LazyMacosClipboardAdapter};
#[cfg(target_os = "windows")]
use ptt_output::platforms::windows::{EnigoTextInjector as WindowsEnigoTextInjector, LazyWindowsClipboardAdapter};
use ptt_output::{DeliveryMethod, DeliveryMode, DirectInjectorSink, OutputError, OutputSink};
use ptt_transcription::Transcript;

/// App-level output orchestration over the existing output boundary.
pub struct AppOutput<S> {
    sink: S,
    mode: DeliveryMode,
}

impl<S> AppOutput<S>
where
    S: OutputSink,
{
    pub fn new(sink: S, mode: DeliveryMode) -> Self {
        Self { sink, mode }
    }

    pub fn mode(&self) -> DeliveryMode {
        self.mode
    }

    pub fn deliver_transcript(&mut self, transcript: &Transcript) -> Result<DeliveryMethod, OutputError> {
        self.sink.deliver(transcript, self.mode)
    }
}

pub fn delivery_mode_from_config(config: &OutputConfig) -> DeliveryMode {
    match config.mode {
        OutputMode::Inject => DeliveryMode::InjectWithFallback,
        OutputMode::ClipboardOnly => DeliveryMode::ClipboardOnly,
    }
}

#[cfg(target_os = "linux")]
pub type LinuxOutputSink = DirectInjectorSink<LazyX11ClipboardAdapter, EnigoTextInjector>;

#[cfg(target_os = "linux")]
pub fn build_linux_output(config: &OutputConfig) -> Result<AppOutput<LinuxOutputSink>, OutputError> {
    let clipboard = LazyX11ClipboardAdapter::new();
    let injector = EnigoTextInjector::new().map_err(OutputError::from)?;
    let sink = DirectInjectorSink::new(clipboard, injector);
    Ok(AppOutput::new(sink, delivery_mode_from_config(config)))
}

#[cfg(target_os = "macos")]
pub type MacosOutputSink = DirectInjectorSink<LazyMacosClipboardAdapter, MacosEnigoTextInjector>;

#[cfg(target_os = "macos")]
pub fn build_macos_output(config: &OutputConfig) -> Result<AppOutput<MacosOutputSink>, OutputError> {
    let clipboard = LazyMacosClipboardAdapter::new();
    let injector = MacosEnigoTextInjector::new().map_err(OutputError::from)?;
    let sink = DirectInjectorSink::new(clipboard, injector);
    Ok(AppOutput::new(sink, delivery_mode_from_config(config)))
}

#[cfg(target_os = "windows")]
pub type WindowsOutputSink = DirectInjectorSink<LazyWindowsClipboardAdapter, WindowsEnigoTextInjector>;

#[cfg(target_os = "windows")]
pub fn build_windows_output(config: &OutputConfig) -> Result<AppOutput<WindowsOutputSink>, OutputError> {
    let clipboard = LazyWindowsClipboardAdapter::new();
    let injector = WindowsEnigoTextInjector::new().map_err(OutputError::from)?;
    let sink = DirectInjectorSink::new(clipboard, injector);
    Ok(AppOutput::new(sink, delivery_mode_from_config(config)))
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
