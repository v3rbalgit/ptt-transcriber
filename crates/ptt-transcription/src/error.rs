use thiserror::Error;

/// Result type shared across the transcription boundary.
pub type Result<T> = std::result::Result<T, TranscriptionError>;

/// Typed rejections for cases where a backend ran successfully but the output
/// should not be treated as a usable transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TranscriptRejection {
    #[error("transcript text must not be empty")]
    Empty,
    #[error("transcript was rejected due to low confidence")]
    LowConfidence,
}

/// Errors surfaced by the transcription boundary.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TranscriptionError {
    #[error(transparent)]
    Rejected(#[from] TranscriptRejection),
    #[error("transcription model not found at {path}")]
    ModelNotFound { path: String },
    #[error("failed to download transcription model from {url}: {message}")]
    ModelDownloadFailed { url: String, message: String },
    #[error("downloaded model failed integrity verification: {message}")]
    ModelIntegrityFailed { message: String },
    #[error("failed to initialize transcription model: {message}")]
    ModelInitFailed { message: String },
    #[error("invalid audio for transcription: {message}")]
    InvalidAudio { message: String },
    #[error("transcription backend warmup failed: {message}")]
    WarmupFailed { message: String },
    #[error("transcription backend failed: {message}")]
    BackendFailure { message: String },
}
