use crate::runtime::{AppRuntime, RuntimeError};
use ptt_audio::CpalRecorder;
use ptt_audio::CpalRecorderError;
use ptt_audio::NormalizedAudio;
use ptt_core::{PttAction, PttEvent, PttState, transition};
use ptt_output::{DeliveryMethod, OutputSink};
use ptt_transcription::Transcriber;
use thiserror::Error;

/// Recording boundary used by the app-level orchestrator.
///
/// The orchestrator coordinates the press/release flow behind a narrow
/// recording seam so the app remains testable even though the production path
/// is now wired to the real CPAL recorder.
pub trait RecordingPort {
    fn start_recording(&mut self) -> Result<(), RecordingError>;
    fn stop_recording(&mut self) -> Result<NormalizedAudio, RecordingError>;
}

impl RecordingPort for CpalRecorder {
    fn start_recording(&mut self) -> Result<(), RecordingError> {
        CpalRecorder::start_recording(self).map_err(|source| RecordingError::Start { source })
    }

    fn stop_recording(&mut self) -> Result<NormalizedAudio, RecordingError> {
        CpalRecorder::stop_recording(self).map_err(|source| RecordingError::Stop { source })
    }
}

/// Typed recording failures surfaced before real device integration exists.
#[derive(Debug, Error)]
pub enum RecordingError {
    #[error("failed to start recording: {source}")]
    Start {
        #[source]
        source: CpalRecorderError,
    },
    #[error("failed to stop recording: {source}")]
    Stop {
        #[source]
        source: CpalRecorderError,
    },
}

/// App-level orchestration failures.
#[derive(Debug, Error)]
pub enum OrchestratorError {
    #[error(transparent)]
    Recording(#[from] RecordingError),
    #[error(transparent)]
    Runtime(#[from] RuntimeError),
}

/// Observable outcome of applying one press/release event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrchestratorOutcome {
    Noop,
    RecordingStarted,
    TranscriptDelivered(DeliveryMethod),
}

/// Pure coordinator for the press -> record -> transcribe -> deliver flow.
///
/// This layer is intentionally small: it translates domain-level press/release
/// events into recording and runtime actions while preserving a deterministic
/// state machine that can be verified entirely with fakes.
pub struct AppOrchestrator<T, S, R> {
    state: PttState,
    runtime: AppRuntime<T, S>,
    recorder: R,
}

impl<T, S, R> AppOrchestrator<T, S, R>
where
    T: Transcriber,
    S: OutputSink,
    R: RecordingPort,
{
    pub fn new(runtime: AppRuntime<T, S>, recorder: R) -> Self {
        Self {
            state: PttState::Idle,
            runtime,
            recorder,
        }
    }

    #[cfg(test)]
    pub fn state(&self) -> PttState {
        self.state
    }

    pub fn handle_event(&mut self, event: PttEvent) -> Result<OrchestratorOutcome, OrchestratorError> {
        let next = transition(self.state, event);
        self.state = next.next_state;

        match next.action {
            PttAction::Noop => Ok(OrchestratorOutcome::Noop),
            PttAction::StartRecording => match self.recorder.start_recording() {
                Ok(()) => Ok(OrchestratorOutcome::RecordingStarted),
                Err(error) => {
                    self.state = PttState::Idle;
                    Err(error.into())
                }
            },
            PttAction::StopRecording => {
                let audio = self.recorder.stop_recording()?;
                let outcome = self.runtime.transcribe_and_deliver(&audio)?;
                Ok(OrchestratorOutcome::TranscriptDelivered(outcome))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ptt_audio::{AudioFormat, CapturedAudio, normalize};
    use ptt_output::{DeliveryMethod, DeliveryMode, OutputError, OutputSink, TextInjectionFailure};
    use ptt_transcription::{Transcript, TranscriptionError};

    use super::*;
    use crate::output::AppOutput;

    #[derive(Debug, Clone, Copy)]
    enum FakeRecorderBehavior {
        Healthy,
        StartFails,
        StopFails,
    }

    #[derive(Debug)]
    struct FakeRecorder {
        behavior: FakeRecorderBehavior,
        starts: usize,
        stops: usize,
    }

    impl FakeRecorder {
        fn healthy() -> Self {
            Self {
                behavior: FakeRecorderBehavior::Healthy,
                starts: 0,
                stops: 0,
            }
        }

        fn start_fails() -> Self {
            Self {
                behavior: FakeRecorderBehavior::StartFails,
                starts: 0,
                stops: 0,
            }
        }

        fn stop_fails() -> Self {
            Self {
                behavior: FakeRecorderBehavior::StopFails,
                starts: 0,
                stops: 0,
            }
        }
    }

    impl RecordingPort for FakeRecorder {
        fn start_recording(&mut self) -> Result<(), RecordingError> {
            self.starts += 1;
            match self.behavior {
                FakeRecorderBehavior::StartFails => Err(RecordingError::Start {
                    source: CpalRecorderError::NoInputDevice,
                }),
                FakeRecorderBehavior::Healthy | FakeRecorderBehavior::StopFails => Ok(()),
            }
        }

        fn stop_recording(&mut self) -> Result<NormalizedAudio, RecordingError> {
            self.stops += 1;
            match self.behavior {
                FakeRecorderBehavior::StopFails => Err(RecordingError::Stop {
                    source: CpalRecorderError::NotRecording,
                }),
                FakeRecorderBehavior::Healthy | FakeRecorderBehavior::StartFails => Ok(normalized_audio_fixture()),
            }
        }
    }

    #[derive(Debug, Clone, Copy)]
    enum FakeTranscriberBehavior {
        Success,
        Failure,
    }

    #[derive(Debug)]
    struct FakeTranscriber {
        behavior: FakeTranscriberBehavior,
        calls: Arc<Mutex<usize>>,
    }

    impl FakeTranscriber {
        fn success(calls: Arc<Mutex<usize>>) -> Self {
            Self {
                behavior: FakeTranscriberBehavior::Success,
                calls,
            }
        }

        fn failure(calls: Arc<Mutex<usize>>) -> Self {
            Self {
                behavior: FakeTranscriberBehavior::Failure,
                calls,
            }
        }
    }

    impl Transcriber for FakeTranscriber {
        fn transcribe(&mut self, _audio: &NormalizedAudio) -> ptt_transcription::Result<Transcript> {
            let mut calls = self.calls.lock().expect("fake transcriber mutex should not be poisoned");
            *calls += 1;
            match self.behavior {
                FakeTranscriberBehavior::Success => Transcript::new("hello from orchestrator"),
                FakeTranscriberBehavior::Failure => Err(TranscriptionError::BackendFailure {
                    message: "transcriber failed".to_owned(),
                }),
            }
        }
    }

    #[derive(Debug, Clone, Copy)]
    enum FakeSinkBehavior {
        Success,
        Failure,
    }

    struct FakeSink {
        behavior: FakeSinkBehavior,
        state: Arc<Mutex<FakeSinkState>>,
    }

    #[derive(Debug, Default, Clone, PartialEq, Eq)]
    struct FakeSinkState {
        calls: usize,
        last_text: Option<String>,
    }

    impl FakeSink {
        fn success(state: Arc<Mutex<FakeSinkState>>) -> Self {
            Self {
                behavior: FakeSinkBehavior::Success,
                state,
            }
        }

        fn failure(state: Arc<Mutex<FakeSinkState>>) -> Self {
            Self {
                behavior: FakeSinkBehavior::Failure,
                state,
            }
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

            match self.behavior {
                FakeSinkBehavior::Success => Ok(DeliveryMethod::ClipboardOnly),
                FakeSinkBehavior::Failure => Err(OutputError::TextInjection(TextInjectionFailure::Failed {
                    message: "delivery failed".to_owned(),
                })),
            }
        }
    }

    fn normalized_audio_fixture() -> NormalizedAudio {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let captured =
            CapturedAudio::try_new(format, vec![0.0, 0.25, -0.25, 0.5]).expect("audio fixture should be valid");
        normalize(captured).expect("audio should normalize")
    }

    fn build_orchestrator(
        transcriber: FakeTranscriber,
        sink: FakeSink,
        recorder: FakeRecorder,
    ) -> AppOrchestrator<FakeTranscriber, FakeSink, FakeRecorder> {
        let output = AppOutput::new(sink, DeliveryMode::ClipboardOnly);
        let runtime = AppRuntime::new(transcriber, output);
        AppOrchestrator::new(runtime, recorder)
    }

    #[test]
    fn first_press_starts_recording() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::success(Arc::clone(&transcriber_calls)),
            FakeSink::success(Arc::clone(&sink_state)),
            FakeRecorder::healthy(),
        );

        let outcome = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect("recording should start");

        assert_eq!(outcome, OrchestratorOutcome::RecordingStarted);
        assert_eq!(orchestrator.state(), PttState::Recording);
        assert_eq!(orchestrator.recorder.starts, 1);
        assert_eq!(orchestrator.recorder.stops, 0);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            0
        );
    }

    #[test]
    fn duplicate_press_is_ignored_while_recording() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::success(Arc::clone(&transcriber_calls)),
            FakeSink::success(Arc::clone(&sink_state)),
            FakeRecorder::healthy(),
        );

        let _ = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect("first press should start recording");
        let outcome = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect("second press should be ignored");

        assert_eq!(outcome, OrchestratorOutcome::Noop);
        assert_eq!(orchestrator.state(), PttState::Recording);
        assert_eq!(orchestrator.recorder.starts, 1);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            0
        );
    }

    #[test]
    fn idle_release_is_ignored() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::success(Arc::clone(&transcriber_calls)),
            FakeSink::success(Arc::clone(&sink_state)),
            FakeRecorder::healthy(),
        );

        let outcome = orchestrator
            .handle_event(PttEvent::HotkeyReleased)
            .expect("idle release should be a noop");

        assert_eq!(outcome, OrchestratorOutcome::Noop);
        assert_eq!(orchestrator.state(), PttState::Idle);
        assert_eq!(orchestrator.recorder.starts, 0);
        assert_eq!(orchestrator.recorder.stops, 0);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            0
        );
    }

    #[test]
    fn release_after_recording_transcribes_and_delivers() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::success(Arc::clone(&transcriber_calls)),
            FakeSink::success(Arc::clone(&sink_state)),
            FakeRecorder::healthy(),
        );

        let _ = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect("recording should start");
        let outcome = orchestrator
            .handle_event(PttEvent::HotkeyReleased)
            .expect("release should finish the flow");

        assert_eq!(outcome, OrchestratorOutcome::TranscriptDelivered(DeliveryMethod::ClipboardOnly));
        assert_eq!(orchestrator.state(), PttState::Idle);
        assert_eq!(orchestrator.recorder.starts, 1);
        assert_eq!(orchestrator.recorder.stops, 1);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            1
        );
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState {
                calls: 1,
                last_text: Some("hello from orchestrator".to_owned()),
            }
        );
    }

    #[test]
    fn recording_start_failure_resets_to_idle() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::success(Arc::clone(&transcriber_calls)),
            FakeSink::success(Arc::clone(&sink_state)),
            FakeRecorder::start_fails(),
        );

        let error = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect_err("recording start failure should be surfaced");

        assert!(matches!(error, OrchestratorError::Recording(RecordingError::Start { .. })));
        assert_eq!(orchestrator.state(), PttState::Idle);
        assert_eq!(orchestrator.recorder.starts, 1);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            0
        );
    }

    #[test]
    fn transcription_failure_stops_before_delivery() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::failure(Arc::clone(&transcriber_calls)),
            FakeSink::success(Arc::clone(&sink_state)),
            FakeRecorder::healthy(),
        );

        let _ = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect("recording should start");
        let error = orchestrator
            .handle_event(PttEvent::HotkeyReleased)
            .expect_err("transcription failure should be surfaced");

        assert!(matches!(
            error,
            OrchestratorError::Runtime(RuntimeError::Transcription(TranscriptionError::BackendFailure { .. }))
        ));
        assert_eq!(orchestrator.state(), PttState::Idle);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            1
        );
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState::default()
        );
    }

    #[test]
    fn delivery_failure_is_propagated_after_transcription() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::success(Arc::clone(&transcriber_calls)),
            FakeSink::failure(Arc::clone(&sink_state)),
            FakeRecorder::healthy(),
        );

        let _ = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect("recording should start");
        let error = orchestrator
            .handle_event(PttEvent::HotkeyReleased)
            .expect_err("delivery failure should be surfaced");

        assert!(matches!(
            error,
            OrchestratorError::Runtime(RuntimeError::Delivery(OutputError::TextInjection(
                TextInjectionFailure::Failed { .. }
            )))
        ));
        assert_eq!(orchestrator.state(), PttState::Idle);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            1
        );
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState {
                calls: 1,
                last_text: Some("hello from orchestrator".to_owned()),
            }
        );
    }

    #[test]
    fn stop_failure_is_propagated_without_transcribing() {
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let transcriber_calls = Arc::new(Mutex::new(0));
        let mut orchestrator = build_orchestrator(
            FakeTranscriber::success(Arc::clone(&transcriber_calls)),
            FakeSink::success(Arc::clone(&sink_state)),
            FakeRecorder::stop_fails(),
        );

        let _ = orchestrator
            .handle_event(PttEvent::HotkeyPressed)
            .expect("recording should start");
        let error = orchestrator
            .handle_event(PttEvent::HotkeyReleased)
            .expect_err("stop failure should be surfaced");

        assert!(matches!(error, OrchestratorError::Recording(RecordingError::Stop { .. })));
        assert_eq!(orchestrator.state(), PttState::Idle);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            0
        );
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState::default()
        );
    }
}
