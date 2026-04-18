//! Core transcription trait and its test-support fake.

use ptt_audio::NormalizedAudio;

use crate::error::Result;
use crate::transcript::Transcript;

/// The single synchronous boundary between audio capture and produced text.
///
/// Keeping the trait `&mut self` (rather than `&self`) gives implementations
/// the freedom to update internal state between calls — e.g. tracking warmup
/// status or accumulating per-call timing — without requiring interior
/// mutability. Callers must therefore hold an exclusive reference during
/// transcription, which aligns with the daemon's single-threaded dispatch loop.
///
/// The trait is intentionally narrow: model lifecycle (download, initialisation,
/// warmup) and accelerator selection stay on the concrete type. Only two
/// methods are exposed:
///
/// - [`Transcriber::transcribe`] -- the inference call.
/// - [`Transcriber::set_language`] -- a state mutation cheap enough to apply
///   live (no model rebuild). Heavier reconfiguration (model swap, GPU
///   preference) is deliberately *not* on the trait; those still require
///   constructing a new instance.
pub trait Transcriber: Send {
    /// Runs the backend on normalized audio and returns a validated transcript.
    fn transcribe(&mut self, audio: &NormalizedAudio) -> Result<Transcript>;

    /// Updates the active language without rebuilding the backend.
    ///
    /// Implementations should accept any value the config layer has already
    /// validated (ISO 639-1 code or `auto`). The change applies to subsequent
    /// `transcribe` calls; in-flight transcriptions are not affected.
    fn set_language(&mut self, language: &str);
}

#[cfg(test)]
mod tests {
    use ptt_audio::{AudioFormat, CapturedAudio, normalize};

    use super::*;
    use crate::error::{TranscriptRejection, TranscriptionError};

    #[derive(Debug, Clone)]
    enum FakeBehavior {
        Success(Transcript),
        BackendFailure(String),
        Rejection(TranscriptRejection),
    }

    #[derive(Debug, Clone)]
    struct FakeTranscriber {
        behavior: FakeBehavior,
        call_count: usize,
    }

    impl FakeTranscriber {
        fn succeeds_with(text: &str) -> Self {
            Self {
                behavior: FakeBehavior::Success(
                    Transcript::new(text).expect("fake success transcript should be valid"),
                ),
                call_count: 0,
            }
        }

        fn fails_with(message: &str) -> Self {
            Self {
                behavior: FakeBehavior::BackendFailure(message.to_owned()),
                call_count: 0,
            }
        }

        fn rejects_with(rejection: TranscriptRejection) -> Self {
            Self {
                behavior: FakeBehavior::Rejection(rejection),
                call_count: 0,
            }
        }

        fn call_count(&self) -> usize {
            self.call_count
        }
    }

    impl Transcriber for FakeTranscriber {
        fn transcribe(&mut self, _audio: &NormalizedAudio) -> Result<Transcript> {
            self.call_count += 1;

            match &self.behavior {
                FakeBehavior::Success(transcript) => Ok(transcript.clone()),
                FakeBehavior::BackendFailure(message) => Err(TranscriptionError::BackendFailure {
                    message: message.clone(),
                }),
                FakeBehavior::Rejection(rejection) => Err((*rejection).into()),
            }
        }

        fn set_language(&mut self, _language: &str) {
            // Fake doesn't act on language; presence satisfies the trait.
        }
    }

    fn normalized_audio_fixture() -> NormalizedAudio {
        let format = AudioFormat::new(16_000, 1).expect("fixture format should be valid");
        let captured =
            CapturedAudio::try_new(format, vec![0.0, 0.25, -0.25, 0.5]).expect("audio fixture should be valid");

        normalize(&captured).expect("fixture audio should normalize")
    }

    #[test]
    fn fake_transcriber_returns_fixed_transcript() {
        let mut transcriber = FakeTranscriber::succeeds_with("hello from fake backend");
        let audio = normalized_audio_fixture();

        let transcript = transcriber.transcribe(&audio).expect("fake transcriber should succeed");

        assert_eq!(transcript.text(), "hello from fake backend");
        assert_eq!(transcriber.call_count(), 1);
    }

    #[test]
    fn fake_transcriber_returns_typed_backend_failure() {
        let mut transcriber = FakeTranscriber::fails_with("engine unavailable");
        let audio = normalized_audio_fixture();

        let error = transcriber.transcribe(&audio).expect_err("fake transcriber should fail");

        assert_eq!(
            error,
            TranscriptionError::BackendFailure {
                message: "engine unavailable".to_owned(),
            }
        );
        assert_eq!(transcriber.call_count(), 1);
    }

    #[test]
    fn fake_transcriber_returns_low_confidence_rejection() {
        let mut transcriber = FakeTranscriber::rejects_with(TranscriptRejection::LowConfidence);
        let audio = normalized_audio_fixture();

        let error = transcriber.transcribe(&audio).expect_err("fake transcriber should reject");

        assert_eq!(error, TranscriptionError::Rejected(TranscriptRejection::LowConfidence));
        assert_eq!(transcriber.call_count(), 1);
    }

    #[test]
    fn fake_transcriber_tracks_call_count() {
        let mut transcriber = FakeTranscriber::succeeds_with("repeatable transcript");
        let audio = normalized_audio_fixture();

        let _ = transcriber.transcribe(&audio).expect("first call should succeed");
        let _ = transcriber.transcribe(&audio).expect("second call should succeed");

        assert_eq!(transcriber.call_count(), 2);
    }
}
