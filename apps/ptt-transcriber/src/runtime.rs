//! Runtime bridge between transcription and delivery.
//!
//! `AppRuntime` composes a `Transcriber` with an `AppOutput` to turn
//! normalized audio into a delivered transcript in a single call. It is
//! the narrowest seam the orchestrator uses -- start/stop recording is
//! handled separately through `RecordingPort`.

use ptt_audio::NormalizedAudio;
use ptt_output::{DeliveryMethod, DeliveryMode, OutputError, OutputSink};
use ptt_transcription::{Transcriber, Transcript, TranscriptionError, WhisperTranscriber};
use thiserror::Error;

use crate::output::AppOutput;

pub type Result<T> = std::result::Result<T, RuntimeError>;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error(transparent)]
    Transcription(#[from] TranscriptionError),
    #[error(transparent)]
    Delivery(#[from] OutputError),
}

/// Composes a transcriber and output sink into a single transcribe-and-deliver
/// pipeline. Generic over both so the orchestrator can be tested with fakes.
///
/// Also exposes thin live-apply setters
/// ([`AppRuntime::set_output_mode`], [`AppRuntime::set_language`]) that
/// forward to the underlying components. The daemon calls these from its
/// control-message drain so a subset of settings updates take effect on the
/// next transcribe call without restarting the process.
pub struct AppRuntime<T, S> {
    transcriber: T,
    output: AppOutput<S>,
}

impl<T, S> AppRuntime<T, S>
where
    T: Transcriber,
    S: OutputSink,
{
    /// Bundles a transcriber with its delivery sink. Both are owned -- the
    /// runtime is the single owner that the orchestrator threads through the
    /// hotkey state machine.
    pub const fn new(transcriber: T, output: AppOutput<S>) -> Self {
        Self { transcriber, output }
    }

    /// Borrows the output for read-only inspection (mode logging at startup,
    /// test assertions). Mutations go through the dedicated setters.
    pub const fn output(&self) -> &AppOutput<S> {
        &self.output
    }

    /// Live-apply: forwards a new delivery mode to the underlying output.
    pub const fn set_output_mode(&mut self, mode: DeliveryMode) {
        self.output.set_mode(mode);
    }

    /// Live-apply: forwards a new transcription language to the underlying
    /// transcriber. Effective on the next `transcribe_and_deliver` call.
    pub fn set_language(&mut self, language: &str) {
        self.transcriber.set_language(language);
    }

    /// Delivers an already-produced transcript. Used when the orchestrator
    /// holds a transcript independent of the audio pipeline (currently only
    /// the test path uses this; production goes through
    /// [`AppRuntime::transcribe_and_deliver`]).
    pub fn deliver_transcript(&mut self, transcript: &Transcript) -> Result<DeliveryMethod> {
        self.output.deliver_transcript(transcript).map_err(RuntimeError::from)
    }

    /// The full hot path: transcribe normalized audio, then deliver the result.
    /// Errors short-circuit -- a transcription failure never reaches the sink.
    pub fn transcribe_and_deliver(&mut self, audio: &NormalizedAudio) -> Result<DeliveryMethod> {
        let transcript = self.transcriber.transcribe(audio)?;
        self.deliver_transcript(&transcript)
    }
}

/// Concrete runtime for the current build target, used by the daemon thread.
pub type PlatformRuntime = AppRuntime<WhisperTranscriber, crate::output::PlatformOutputSink>;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ptt_output::{DeliveryMethod, DeliveryMode};
    use ptt_transcription::{Transcript, TranscriptionError};

    use super::*;
    use crate::output::AppOutput;
    use crate::test_support::{FakeSink, FakeSinkState, FakeTranscriber, normalized_audio_fixture};

    #[test]
    fn runtime_transcribes_and_delivers() {
        let transcriber_calls = Arc::new(Mutex::new(0));
        let transcriber = FakeTranscriber::success(Arc::clone(&transcriber_calls));
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let output = AppOutput::new(FakeSink::success(Arc::clone(&sink_state)), DeliveryMode::ClipboardOnly);
        let mut runtime = AppRuntime::new(transcriber, output);

        let outcome = runtime
            .transcribe_and_deliver(&normalized_audio_fixture())
            .expect("runtime flow should succeed");

        assert_eq!(outcome, DeliveryMethod::ClipboardOnly);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            1
        );
        assert_eq!(runtime.output.mode(), DeliveryMode::ClipboardOnly);
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState {
                calls: 1,
                last_text: Some("fake transcript".to_owned()),
            }
        );
    }

    #[test]
    fn runtime_propagates_transcription_failure() {
        let transcriber_calls = Arc::new(Mutex::new(0));
        let transcriber = FakeTranscriber::failure(Arc::clone(&transcriber_calls));
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let output = AppOutput::new(FakeSink::success(Arc::clone(&sink_state)), DeliveryMode::ClipboardOnly);
        let mut runtime = AppRuntime::new(transcriber, output);

        let error = runtime
            .transcribe_and_deliver(&normalized_audio_fixture())
            .expect_err("transcription failure should propagate");

        assert!(matches!(
            error,
            RuntimeError::Transcription(TranscriptionError::BackendFailure { .. })
        ));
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
    fn runtime_delivers_existing_transcript() {
        let transcriber_calls = Arc::new(Mutex::new(0));
        let transcriber = FakeTranscriber::success(Arc::clone(&transcriber_calls));
        let sink_state = Arc::new(Mutex::new(FakeSinkState::default()));
        let output = AppOutput::new(FakeSink::success(Arc::clone(&sink_state)), DeliveryMode::ClipboardOnly);
        let mut runtime = AppRuntime::new(transcriber, output);
        let transcript = Transcript::new("delivered directly").expect("transcript should be valid");

        let outcome = runtime.deliver_transcript(&transcript).expect("direct delivery should succeed");

        assert_eq!(outcome, DeliveryMethod::ClipboardOnly);
        assert_eq!(
            *transcriber_calls.lock().expect("fake transcriber mutex should not be poisoned"),
            0
        );
        assert_eq!(
            *sink_state.lock().expect("fake sink mutex should not be poisoned"),
            FakeSinkState {
                calls: 1,
                last_text: Some("delivered directly".to_owned()),
            }
        );
    }
}
