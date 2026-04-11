use std::path::{Path, PathBuf};

use ptt_audio::NormalizedAudio;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::error::{Result, TranscriptionError};
use crate::transcriber::Transcriber;
use crate::transcript::Transcript;

/// `whisper-rs`-backed transcriber for local on-device transcription.
///
/// This implementation owns local model initialization, explicit model
/// availability checks, and a lightweight warmup hook.
/// Model download, accelerator selection, and richer runtime configuration are
/// intentionally deferred to later Milestone 4 steps.
#[derive(Debug)]
pub struct WhisperTranscriber {
    context: WhisperContext,
    model_path: PathBuf,
    warmed_up: bool,
}

impl WhisperTranscriber {
    /// Loads a Whisper model from a local path.
    pub fn new(model_path: impl AsRef<Path>) -> Result<Self> {
        let model_path = model_path.as_ref();
        if !model_path.is_file() {
            return Err(TranscriptionError::ModelNotFound {
                path: model_path.display().to_string(),
            });
        }

        let model_path =
            model_path
                .to_str()
                .ok_or_else(|| TranscriptionError::ModelInitFailed {
                    message: format!(
                        "model path contains non-UTF-8 data: {}",
                        model_path.display()
                    ),
                })?;

        let context =
            WhisperContext::new_with_params(model_path, WhisperContextParameters::default())
                .map_err(|error| TranscriptionError::ModelInitFailed {
                    message: error.to_string(),
                })?;

        Ok(Self {
            context,
            model_path: model_path.into(),
            warmed_up: false,
        })
    }

    /// Returns the local model file backing this transcriber.
    pub fn model_path(&self) -> &Path {
        &self.model_path
    }

    /// Returns whether the backend has already paid its one-time setup cost via
    /// an explicit warmup call or a first successful transcription path.
    pub fn is_warmed_up(&self) -> bool {
        self.warmed_up
    }

    /// Prepares the backend for future transcriptions without running a fake
    /// inference request. This validates that a state can be created and moves
    /// one-time setup off the first user-triggered transcription path.
    pub fn warmup(&mut self) -> Result<()> {
        self.context
            .create_state()
            .map_err(|error| TranscriptionError::WarmupFailed {
                message: error.to_string(),
            })?;

        self.warmed_up = true;
        Ok(())
    }

    fn default_params() -> FullParams<'static, 'static> {
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&mut self, audio: &NormalizedAudio) -> Result<Transcript> {
        if audio.samples().is_empty() {
            return Err(TranscriptionError::InvalidAudio {
                message: "audio buffer is empty".to_owned(),
            });
        }

        let mut state =
            self.context
                .create_state()
                .map_err(|error| TranscriptionError::BackendFailure {
                    message: error.to_string(),
                })?;

        state
            .full(Self::default_params(), audio.samples())
            .map_err(|error| match error {
                whisper_rs::WhisperError::NoSamples => TranscriptionError::InvalidAudio {
                    message: "audio buffer is empty".to_owned(),
                },
                other => TranscriptionError::BackendFailure {
                    message: other.to_string(),
                },
            })?;

        let segment_count = state.full_n_segments();

        let mut transcript = String::new();
        for index in 0..segment_count {
            let segment =
                state
                    .get_segment(index)
                    .ok_or_else(|| TranscriptionError::BackendFailure {
                        message: format!("segment index {index} was out of bounds"),
                    })?;

            let segment =
                segment
                    .to_str_lossy()
                    .map_err(|error| TranscriptionError::BackendFailure {
                        message: error.to_string(),
                    })?;

            if !transcript.is_empty() {
                transcript.push(' ');
            }
            transcript.push_str(segment.trim());
        }

        self.warmed_up = true;
        Transcript::new(transcript)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_returns_model_not_found_for_missing_path() {
        let error = WhisperTranscriber::new("/definitely/missing/model.bin")
            .expect_err("missing model path should fail");

        assert!(matches!(error, TranscriptionError::ModelNotFound { .. }));
    }
}
