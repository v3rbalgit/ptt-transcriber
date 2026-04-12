use ptt_audio::NormalizedAudio;
use ptt_output::{DeliveryMethod, OutputError, OutputSink};
use ptt_transcription::WhisperTranscriber;
use ptt_transcription::{Transcriber, Transcript, TranscriptionError};
use thiserror::Error;

use crate::output::AppOutput;
#[cfg(target_os = "linux")]
use crate::output::LinuxOutputSink;
#[cfg(target_os = "macos")]
use crate::output::MacosOutputSink;
#[cfg(target_os = "windows")]
use crate::output::WindowsOutputSink;

pub type Result<T> = std::result::Result<T, RuntimeError>;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error(transparent)]
    Transcription(#[from] TranscriptionError),
    #[error(transparent)]
    Delivery(#[from] OutputError),
}

/// Runtime bridge that turns normalized audio into a delivered transcript.
pub struct AppRuntime<T, S> {
    transcriber: T,
    output: AppOutput<S>,
}

impl<T, S> AppRuntime<T, S>
where
    T: Transcriber,
    S: OutputSink,
{
    pub fn new(transcriber: T, output: AppOutput<S>) -> Self {
        Self { transcriber, output }
    }

    pub fn output(&self) -> &AppOutput<S> {
        &self.output
    }

    pub fn deliver_transcript(&mut self, transcript: &Transcript) -> Result<DeliveryMethod> {
        self.output.deliver_transcript(transcript).map_err(RuntimeError::from)
    }

    pub fn transcribe_and_deliver(&mut self, audio: &NormalizedAudio) -> Result<DeliveryMethod> {
        let transcript = self.transcriber.transcribe(audio)?;
        self.deliver_transcript(&transcript)
    }
}

#[cfg(target_os = "linux")]
pub type LinuxAppRuntime = AppRuntime<WhisperTranscriber, LinuxOutputSink>;

#[cfg(target_os = "macos")]
pub type MacosAppRuntime = AppRuntime<WhisperTranscriber, MacosOutputSink>;

#[cfg(target_os = "windows")]
pub type WindowsAppRuntime = AppRuntime<WhisperTranscriber, WindowsOutputSink>;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ptt_audio::{AudioFormat, CapturedAudio, normalize};
    use ptt_output::{DeliveryMethod, DeliveryMode, OutputError, OutputSink};
    use ptt_transcription::{Transcriber, Transcript, TranscriptionError};

    use super::*;
    use crate::output::AppOutput;

    #[derive(Debug, Clone, Copy)]
    enum FakeTranscriberBehavior {
        Success,
        Failure,
    }

    struct FakeTranscriber {
        behavior: FakeTranscriberBehavior,
        calls: usize,
    }

    impl FakeTranscriber {
        fn success() -> Self {
            Self {
                behavior: FakeTranscriberBehavior::Success,
                calls: 0,
            }
        }

        fn failure() -> Self {
            Self {
                behavior: FakeTranscriberBehavior::Failure,
                calls: 0,
            }
        }
    }

    impl Transcriber for FakeTranscriber {
        fn transcribe(&mut self, _audio: &NormalizedAudio) -> ptt_transcription::Result<Transcript> {
            self.calls += 1;

            match self.behavior {
                FakeTranscriberBehavior::Success => Transcript::new("runtime transcript"),
                FakeTranscriberBehavior::Failure => Err(TranscriptionError::BackendFailure {
                    message: "transcriber failed".to_owned(),
                }),
            }
        }
    }

    struct FakeSink {
        state: Arc<Mutex<FakeSinkState>>,
    }

    #[derive(Debug, Default, Clone, PartialEq, Eq)]
    struct FakeSinkState {
        calls: usize,
        last_text: Option<String>,
    }

    impl FakeSink {
        fn new(state: Arc<Mutex<FakeSinkState>>) -> Self {
            Self { state }
        }
    }

    impl OutputSink for FakeSink {
        fn deliver(
            &mut self,
            transcript: &Transcript,
            _mode: DeliveryMode,
        ) -> std::result::Result<DeliveryMethod, OutputError> {
            let mut state = self.state.lock().expect("fake sink mutex should not be poisoned");
            state.calls += 1;
            state.last_text = Some(transcript.text().to_owned());

            Ok(DeliveryMethod::ClipboardOnly)
        }
    }

    fn normalized_audio_fixture() -> NormalizedAudio {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let captured =
            CapturedAudio::try_new(format, vec![0.0, 0.25, -0.25, 0.5]).expect("audio fixture should be valid");
        normalize(captured).expect("audio should normalize")
    }

    #[test]
    fn runtime_transcribes_and_delivers() {
        let transcriber = FakeTranscriber::success();
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let output = AppOutput::new(FakeSink::new(Arc::clone(&sink_state)), DeliveryMode::ClipboardOnly);
        let mut runtime = AppRuntime::new(transcriber, output);

        let outcome = runtime
            .transcribe_and_deliver(&normalized_audio_fixture())
            .expect("runtime flow should succeed");

        assert_eq!(outcome, DeliveryMethod::ClipboardOnly);
        assert_eq!(runtime.transcriber.calls, 1);
        assert_eq!(runtime.output.mode(), DeliveryMode::ClipboardOnly);
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState {
                calls: 1,
                last_text: Some("runtime transcript".to_owned()),
            }
        );
    }

    #[test]
    fn runtime_propagates_transcription_failure() {
        let transcriber = FakeTranscriber::failure();
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let output = AppOutput::new(FakeSink::new(Arc::clone(&sink_state)), DeliveryMode::ClipboardOnly);
        let mut runtime = AppRuntime::new(transcriber, output);

        let error = runtime
            .transcribe_and_deliver(&normalized_audio_fixture())
            .expect_err("transcription failure should propagate");

        assert!(matches!(
            error,
            RuntimeError::Transcription(TranscriptionError::BackendFailure { .. })
        ));
        assert_eq!(runtime.transcriber.calls, 1);
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState::default()
        );
    }

    #[test]
    fn runtime_delivers_existing_transcript() {
        let transcriber = FakeTranscriber::success();
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let output = AppOutput::new(FakeSink::new(Arc::clone(&sink_state)), DeliveryMode::ClipboardOnly);
        let mut runtime = AppRuntime::new(transcriber, output);
        let transcript = Transcript::new("delivered directly").expect("transcript should be valid");

        let outcome = runtime.deliver_transcript(&transcript).expect("direct delivery should succeed");

        assert_eq!(outcome, DeliveryMethod::ClipboardOnly);
        assert_eq!(runtime.transcriber.calls, 0);
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState {
                calls: 1,
                last_text: Some("delivered directly".to_owned()),
            }
        );
    }
}
