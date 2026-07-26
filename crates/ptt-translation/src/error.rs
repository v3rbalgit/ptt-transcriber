//! Typed failures for local text translation and its model lifecycle.

use thiserror::Error;

/// Result type shared across the translation boundary.
pub type Result<T> = std::result::Result<T, TranslationError>;

/// Errors surfaced by the local translation stage.
#[derive(Debug, Error)]
pub enum TranslationError {
    /// The transcript did not include Whisper's selected or detected language.
    #[error("translation requires a detected source language")]
    SourceLanguageMissing,
    /// A language is outside the set exposed by the application.
    #[error("unsupported translation language: {language}")]
    UnsupportedLanguage {
        /// ISO 639-1 language code.
        language: String,
    },
    /// One or more required model artifacts are not available.
    #[error("translation model is not ready at {path}")]
    ModelNotReady {
        /// Model directory that was checked.
        path: String,
    },
    /// An HTTP or filesystem error occurred while downloading an artifact.
    #[error("failed to download translation model from {url}: {message}")]
    ModelDownloadFailed {
        /// Immutable URL that was attempted.
        url: String,
        /// Underlying failure description.
        message: String,
    },
    /// A downloaded or cached artifact failed size or SHA-256 verification.
    #[error("translation model failed integrity verification: {message}")]
    ModelIntegrityFailed {
        /// Integrity failure details.
        message: String,
    },
    /// CTranslate2 or SentencePiece could not initialize the model.
    #[error("failed to initialize translation model: {message}")]
    ModelInitFailed {
        /// Backend initialization failure details.
        message: String,
    },
    /// SentencePiece could not encode or decode text.
    #[error("translation tokenization failed: {message}")]
    TokenizationFailed {
        /// Tokenizer failure details.
        message: String,
    },
    /// CTranslate2 inference failed.
    #[error("translation backend failed: {message}")]
    BackendFailure {
        /// Backend failure details.
        message: String,
    },
    /// The backend completed without a usable hypothesis.
    #[error("translation backend returned no usable text")]
    EmptyOutput,
}

impl TranslationError {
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

    pub(crate) fn tokenization_failed(error: impl ToString) -> Self {
        Self::TokenizationFailed {
            message: error.to_string(),
        }
    }

    pub(crate) fn backend_failure(error: impl ToString) -> Self {
        Self::BackendFailure {
            message: error.to_string(),
        }
    }
}
