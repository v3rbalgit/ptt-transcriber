use ptt_audio::NormalizedAudio;

use crate::error::Result;
use crate::transcript::Transcript;

/// Narrow transcription boundary used by the daemon and later adapters.
pub trait Transcriber: Send {
    fn transcribe(&mut self, audio: &NormalizedAudio) -> Result<Transcript>;
}

#[cfg(test)]
mod tests {
    use ptt_audio::{normalize, AudioFormat, CapturedAudio};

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
    }

    fn normalized_audio_fixture() -> NormalizedAudio {
        let format = AudioFormat::new(16_000, 1).expect("fixture format should be valid");
        let captured = CapturedAudio::new(format, vec![0.0, 0.25, -0.25, 0.5]);

        normalize(captured).expect("fixture audio should normalize")
    }

    #[test]
    fn fake_transcriber_returns_fixed_transcript() {
        let mut transcriber = FakeTranscriber::succeeds_with("hello from fake backend");
        let audio = normalized_audio_fixture();

        let transcript = transcriber
            .transcribe(&audio)
            .expect("fake transcriber should succeed");

        assert_eq!(transcript.text(), "hello from fake backend");
        assert_eq!(transcriber.call_count(), 1);
    }

    #[test]
    fn fake_transcriber_returns_typed_backend_failure() {
        let mut transcriber = FakeTranscriber::fails_with("engine unavailable");
        let audio = normalized_audio_fixture();

        let error = transcriber
            .transcribe(&audio)
            .expect_err("fake transcriber should fail");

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

        let error = transcriber
            .transcribe(&audio)
            .expect_err("fake transcriber should reject");

        assert_eq!(
            error,
            TranscriptionError::Rejected(TranscriptRejection::LowConfidence)
        );
        assert_eq!(transcriber.call_count(), 1);
    }

    #[test]
    fn fake_transcriber_tracks_call_count() {
        let mut transcriber = FakeTranscriber::succeeds_with("repeatable transcript");
        let audio = normalized_audio_fixture();

        let _ = transcriber
            .transcribe(&audio)
            .expect("first call should succeed");
        let _ = transcriber
            .transcribe(&audio)
            .expect("second call should succeed");

        assert_eq!(transcriber.call_count(), 2);
    }
}
