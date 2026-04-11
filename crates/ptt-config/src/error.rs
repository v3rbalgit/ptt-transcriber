use std::path::PathBuf;

use thiserror::Error;

/// Errors raised while loading configuration from text or disk.
#[derive(Debug, Error)]
pub enum ConfigLoadError {
    #[error("failed to read config file at {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse config TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error(transparent)]
    Validation(#[from] ConfigValidationError),
}

/// Validation errors stay explicit so later CLI or UI layers can show useful
/// recovery messages instead of collapsing everything into a generic failure.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigValidationError {
    #[error("hotkey shortcut must not be empty")]
    EmptyHotkeyShortcut,
    #[error("transcription model must not be empty")]
    EmptyTranscriptionModel,
    #[error("transcription model must be a filename without path components")]
    ModelMustBeFilename,
    #[error("unsupported transcription model: {0}")]
    UnsupportedTranscriptionModel(String),
    #[error("transcription model directory must not be empty")]
    EmptyModelDirectory,
}
