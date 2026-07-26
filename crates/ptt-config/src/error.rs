use std::path::PathBuf;

use thiserror::Error;

/// Errors raised while loading configuration from text or disk.
#[derive(Debug, Error)]
pub enum ConfigLoadError {
    /// The config file could not be read from disk.
    #[error("failed to read config file at {path}: {source}")]
    Read {
        /// Path that was attempted.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The file contents are not valid TOML.
    #[error("failed to parse config TOML: {0}")]
    Parse(#[from] toml::de::Error),
    /// The parsed config failed semantic validation.
    #[error(transparent)]
    Validation(#[from] ConfigValidationError),
}

/// Errors raised while persisting configuration to disk.
#[derive(Debug, Error)]
pub enum ConfigSaveError {
    /// The parent directory for the config file could not be created.
    #[error("failed to create config directory at {path}: {source}")]
    CreateDirectory {
        /// Directory path that was attempted.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The config struct could not be serialized to TOML.
    #[error("failed to serialize config TOML: {0}")]
    Serialize(#[from] toml::ser::Error),
    /// The temporary config file could not be written.
    #[error("failed to write config file at {path}: {source}")]
    Write {
        /// Path of the temp file.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The temp file could not be fsynced before rename.
    #[error("failed to persist temp config file at {path}: {source}")]
    SyncFile {
        /// Path of the temp file.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The atomic rename from temp to final path failed.
    #[error("failed to replace config file at {from} -> {to}: {source}")]
    Rename {
        /// Temp file path.
        from: PathBuf,
        /// Final config file path.
        to: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The parent directory could not be fsynced after rename. Not defined on
    /// Windows: `FlushFileBuffers` has no directory-handle support, so the
    /// save path skips this step entirely on that platform.
    #[cfg(not(target_os = "windows"))]
    #[error("failed to persist config directory at {path}: {source}")]
    SyncDirectory {
        /// Directory path.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The config failed semantic validation before writing.
    #[error(transparent)]
    Validation(#[from] ConfigValidationError),
}

/// Validation errors stay explicit so later CLI or UI layers can show useful
/// recovery messages instead of collapsing everything into a generic failure.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigValidationError {
    /// The hotkey shortcut string is empty.
    #[error("hotkey shortcut must not be empty")]
    EmptyHotkeyShortcut,
    /// The transcription model filename is empty.
    #[error("transcription model must not be empty")]
    EmptyTranscriptionModel,
    /// The transcription language string is empty.
    #[error("transcription language must not be empty")]
    EmptyTranscriptionLanguage,
    /// The translation target language string is empty.
    #[error("translation target language must not be empty")]
    EmptyTranslationTargetLanguage,
    /// The target language is not exposed by the local M2M100 backend.
    #[error("unsupported translation target language: {0}")]
    UnsupportedTranslationTargetLanguage(String),
    /// The configured fixed source language is not exposed by the translator.
    #[error("unsupported translation source language: {0}")]
    UnsupportedTranslationSourceLanguage(String),
    /// The local translation model directory is empty.
    #[error("translation model directory must not be empty")]
    EmptyTranslationModelDirectory,
    /// The model string contains path separators instead of a bare filename.
    #[error("transcription model must be a filename without path components")]
    ModelMustBeFilename,
    /// The model filename is not in the supported set.
    #[error("unsupported transcription model: {0}")]
    UnsupportedTranscriptionModel(String),
    /// The model directory path is empty.
    #[error("transcription model directory must not be empty")]
    EmptyModelDirectory,
}
