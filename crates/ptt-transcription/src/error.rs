//! Transcription error types.
//!
//! Variants map to distinct failure modes: model lifecycle (not found,
//! download, integrity, init), inference (invalid audio, warmup, backend),
//! and semantic rejection (empty/low-confidence). The `Rejected` arm wraps
//! `TranscriptRejection` rather than flattening variants so callers can
//! match on rejection reasons without exhausting the full error enum.

use thiserror::Error;

/// Result type shared across the transcription boundary.
pub type Result<T> = std::result::Result<T, TranscriptionError>;

/// Typed rejections for cases where a backend ran successfully but the output
/// should not be treated as a usable transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TranscriptRejection {
    /// The transcribed text was empty or whitespace-only.
    #[error("transcript text must not be empty")]
    Empty,
    /// The backend produced text but confidence fell below the threshold.
    #[error("transcript was rejected due to low confidence")]
    LowConfidence,
}

/// Errors surfaced by the transcription boundary.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TranscriptionError {
    /// The backend ran but its output was semantically rejected.
    #[error(transparent)]
    Rejected(#[from] TranscriptRejection),
    /// The expected model file does not exist at the configured path.
    #[error("transcription model not found at {path}")]
    ModelNotFound {
        /// Filesystem path where the model was expected.
        path: String,
    },
    /// An HTTP error occurred while downloading the model.
    #[error("failed to download transcription model from {url}: {message}")]
    ModelDownloadFailed {
        /// URL that was attempted.
        url: String,
        /// Description of the download failure.
        message: String,
    },
    /// The downloaded file failed SHA-1 or size verification.
    #[error("downloaded model failed integrity verification: {message}")]
    ModelIntegrityFailed {
        /// Description of the integrity check failure.
        message: String,
    },
    /// The Whisper context could not be initialized from the model file.
    #[error("failed to initialize transcription model: {message}")]
    ModelInitFailed {
        /// Description of the initialization failure.
        message: String,
    },
    /// The audio passed to the transcriber was malformed or empty.
    #[error("invalid audio for transcription: {message}")]
    InvalidAudio {
        /// Description of why the audio was invalid.
        message: String,
    },
    /// The backend warmup probe failed before any real transcription.
    #[error("transcription backend warmup failed: {message}")]
    WarmupFailed {
        /// Description of the warmup failure.
        message: String,
    },
    /// The Whisper inference engine returned an error during transcription.
    #[error("transcription backend failed: {message}")]
    BackendFailure {
        /// Description of the backend error.
        message: String,
    },
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "impl ToString is consumed by .to_string(); callers pass errors directly via .map_err(Constructor)"
)]
impl TranscriptionError {
    pub(crate) fn model_not_found(path: impl Into<String>) -> Self {
        Self::ModelNotFound { path: path.into() }
    }

    pub(crate) fn model_download_failed(url: impl Into<String>, error: impl ToString) -> Self {
        Self::ModelDownloadFailed {
            url: url.into(),
            message: error.to_string(),
        }
    }

    pub(crate) fn model_init_failed(error: impl ToString) -> Self {
        Self::ModelInitFailed {
            message: error.to_string(),
        }
    }

    pub(crate) fn warmup_failed(error: impl ToString) -> Self {
        Self::WarmupFailed {
            message: error.to_string(),
        }
    }

    pub(crate) fn backend_failure(error: impl ToString) -> Self {
        Self::BackendFailure {
            message: error.to_string(),
        }
    }

    pub(crate) fn invalid_audio(message: impl Into<String>) -> Self {
        Self::InvalidAudio {
            message: message.into(),
        }
    }
}
