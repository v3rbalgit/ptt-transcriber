//! Single-recording session accumulator.

use crate::capture::{CapturedAudio, CapturedChunk, validate_sample_layout};
use crate::error::RecordingSessionError;
use crate::format::AudioFormat;

/// Accumulates audio chunks for one press-and-hold cycle. Enforces that
/// all chunks share the same format and produces a `CapturedAudio` on
/// `finish()`. Consuming `finish` prevents reuse -- one session per recording.
#[derive(Debug, Clone)]
pub struct RecordingSession {
    format: AudioFormat,
    samples: Vec<f32>,
}

impl RecordingSession {
    /// Starts a new empty recording session for a single expected audio format.
    pub const fn new(format: AudioFormat) -> Self {
        Self {
            format,
            samples: Vec::new(),
        }
    }

    /// The audio format all chunks must match.
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// Whether any samples have been pushed yet.
    pub const fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Total number of samples accumulated so far.
    pub const fn sample_count(&self) -> usize {
        self.samples.len()
    }

    /// Appends one chunk of device output to the session after validating that
    /// the chunk belongs to the same recording contract.
    pub fn push_chunk(&mut self, chunk: &CapturedChunk) -> Result<(), RecordingSessionError> {
        if chunk.format() != self.format {
            return Err(RecordingSessionError::ChunkFormatMismatch {
                expected: self.format,
                actual: chunk.format(),
            });
        }

        validate_sample_layout(chunk.format(), chunk.samples())?;
        self.samples.extend_from_slice(chunk.samples());
        Ok(())
    }

    /// Finishes the session and returns the accumulated raw audio buffer.
    pub fn finish(self) -> Result<CapturedAudio, RecordingSessionError> {
        if self.samples.is_empty() {
            return Err(RecordingSessionError::EmptyCapture);
        }

        Ok(CapturedAudio::new_unchecked(self.format, self.samples))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{AudioDataError, RecordingSessionError};

    #[test]
    fn new_session_starts_empty() {
        let format = AudioFormat::new(48_000, 2).expect("format should be valid");
        let session = RecordingSession::new(format);

        assert_eq!(session.format(), format);
        assert!(session.is_empty());
        assert_eq!(session.sample_count(), 0);
    }

    #[test]
    fn push_chunk_appends_samples_in_order() {
        let format = AudioFormat::new(48_000, 1).expect("format should be valid");
        let mut session = RecordingSession::new(format);

        session
            .push_chunk(&CapturedChunk::try_new(format, vec![0.1, 0.2]).expect("chunk should be valid"))
            .expect("first chunk should append");
        session
            .push_chunk(&CapturedChunk::try_new(format, vec![0.3, 0.4]).expect("chunk should be valid"))
            .expect("second chunk should append");

        let captured = session.finish().expect("session should finish");
        assert_eq!(captured.samples(), &[0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn push_chunk_rejects_mismatched_format() {
        let session_format = AudioFormat::new(48_000, 1).expect("session format should be valid");
        let chunk_format = AudioFormat::new(16_000, 1).expect("chunk format should be valid");
        let mut session = RecordingSession::new(session_format);

        let error = session
            .push_chunk(&CapturedChunk::try_new(chunk_format, vec![0.1]).expect("chunk should be valid"))
            .expect_err("mismatched chunk should be rejected");

        assert_eq!(
            error,
            RecordingSessionError::ChunkFormatMismatch {
                expected: session_format,
                actual: chunk_format,
            }
        );
    }

    #[test]
    fn push_chunk_rejects_empty_sample_buffers() {
        let format = AudioFormat::new(48_000, 1).expect("format should be valid");
        let mut session = RecordingSession::new(format);

        let error = session
            .push_chunk(&CapturedChunk::new_unchecked(format, Vec::new()))
            .expect_err("empty chunk should be rejected");

        assert_eq!(error, RecordingSessionError::InvalidData(AudioDataError::EmptySamples));
    }

    #[test]
    fn push_chunk_rejects_misaligned_sample_buffers() {
        let format = AudioFormat::new(48_000, 2).expect("format should be valid");
        let mut session = RecordingSession::new(format);

        let error = session
            .push_chunk(&CapturedChunk::new_unchecked(format, vec![0.1, 0.2, 0.3]))
            .expect_err("misaligned sample buffer should fail");

        assert_eq!(
            error,
            RecordingSessionError::InvalidData(AudioDataError::MisalignedSampleCount {
                sample_count: 3,
                channels: 2,
            })
        );
    }

    #[test]
    fn finish_returns_captured_audio() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let mut session = RecordingSession::new(format);
        session
            .push_chunk(&CapturedChunk::try_new(format, vec![0.0, -0.5, 0.5]).expect("chunk should be valid"))
            .expect("chunk should append");

        let captured = session.finish().expect("session should finish");

        assert_eq!(captured.format(), format);
        assert_eq!(captured.samples(), &[0.0, -0.5, 0.5]);
    }

    #[test]
    fn finish_empty_session_fails() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let session = RecordingSession::new(format);

        assert_eq!(session.finish(), Err(RecordingSessionError::EmptyCapture));
    }
}
