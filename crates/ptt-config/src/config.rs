use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::defaults::{
    default_model, default_model_directory, default_restore_clipboard, default_shortcut,
};
use crate::error::ConfigValidationError;

/// Top-level application configuration.
///
/// The first slice keeps this intentionally narrow: enough structure to drive
/// deterministic startup and domain behavior without prematurely encoding any
/// platform-specific implementation details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    /// Global push-to-talk configuration used by future hotkey adapters.
    pub hotkey: HotkeyConfig,
    /// Audio input preferences that can later be mapped to real devices.
    pub audio: AudioConfig,
    /// Transcription backend and model preferences.
    pub transcription: TranscriptionConfig,
    /// Output delivery behavior after transcription completes.
    pub output: OutputConfig,
}

impl AppConfig {
    /// Validates semantic invariants that TOML parsing alone cannot guarantee.
    pub fn validate(&self) -> Result<(), ConfigValidationError> {
        if self.hotkey.shortcut.trim().is_empty() {
            return Err(ConfigValidationError::EmptyHotkeyShortcut);
        }

        if self.transcription.model.trim().is_empty() {
            return Err(ConfigValidationError::EmptyTranscriptionModel);
        }

        if self.transcription.model_directory.as_os_str().is_empty() {
            return Err(ConfigValidationError::EmptyModelDirectory);
        }

        Ok(())
    }
}

/// Configuration for the hold-to-record trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    /// Human-readable shortcut string. Keeping this as plain text in the first
    /// slice avoids locking the config to any single platform backend.
    #[serde(default = "default_shortcut")]
    pub shortcut: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            shortcut: default_shortcut(),
        }
    }
}

/// Audio input preferences used to pick the recording source later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AudioConfig {
    /// Optional device name preference. `None` means follow the system default.
    pub selected_input_device: Option<String>,
}

/// Which transcription family to use. The MVP begins with a single backend,
/// but the enum keeps the boundary explicit from the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptionBackend {
    #[default]
    Local,
}

/// Transcription settings that are independent of the concrete adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranscriptionConfig {
    /// Backend selection stays typed so later expansion does not require a
    /// breaking config migration.
    pub backend: TranscriptionBackend,
    /// Model identifier is a simple string for now because model management is
    /// outside the first implementation slice.
    #[serde(default = "default_model")]
    pub model: String,
    /// Directory containing local Whisper model files.
    #[serde(default = "default_model_directory")]
    pub model_directory: PathBuf,
}

impl Default for TranscriptionConfig {
    fn default() -> Self {
        Self {
            backend: TranscriptionBackend::Local,
            model: default_model(),
            model_directory: default_model_directory(),
        }
    }
}

impl TranscriptionConfig {
    /// Resolves the expected local model path from the current configuration.
    pub fn resolved_model_path(&self) -> PathBuf {
        self.model_directory.join(&self.model)
    }

    /// Exposes the configured model directory as a path reference.
    pub fn model_directory(&self) -> &Path {
        &self.model_directory
    }
}

/// Delivery mode for final transcript output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    #[default]
    Paste,
    ClipboardOnly,
}

/// Output behavior that later adapters will interpret per platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    /// Preferred delivery path for the final transcript.
    pub mode: OutputMode,
    /// Whether later output implementations should attempt to restore the prior
    /// clipboard content after a paste-style delivery.
    #[serde(default = "default_restore_clipboard")]
    pub restore_clipboard: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            mode: OutputMode::Paste,
            restore_clipboard: default_restore_clipboard(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_expected_bootstrap_values() {
        let config = AppConfig::default();

        assert_eq!(config.hotkey.shortcut, "Ctrl+Shift+Space");
        assert_eq!(config.audio.selected_input_device, None);
        assert_eq!(config.transcription.backend, TranscriptionBackend::Local);
        assert_eq!(config.transcription.model, "ggml-base.en-q5_0.bin");
        assert!(!config.transcription.model_directory.as_os_str().is_empty());
        assert_eq!(config.output.mode, OutputMode::Paste);
        assert!(config.output.restore_clipboard);
    }

    #[test]
    fn validation_rejects_empty_hotkey_shortcut() {
        let config = AppConfig {
            hotkey: HotkeyConfig {
                shortcut: "   ".to_owned(),
            },
            ..AppConfig::default()
        };

        assert_eq!(
            config.validate(),
            Err(ConfigValidationError::EmptyHotkeyShortcut)
        );
    }

    #[test]
    fn validation_rejects_empty_transcription_model() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: "".to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(
            config.validate(),
            Err(ConfigValidationError::EmptyTranscriptionModel)
        );
    }

    #[test]
    fn validation_rejects_empty_model_directory() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model_directory: PathBuf::new(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(
            config.validate(),
            Err(ConfigValidationError::EmptyModelDirectory)
        );
    }

    #[test]
    fn resolved_model_path_joins_directory_and_model_name() {
        let config = TranscriptionConfig {
            model: "custom-model.bin".to_owned(),
            model_directory: PathBuf::from("/tmp/ptt-models"),
            ..TranscriptionConfig::default()
        };

        assert_eq!(
            config.resolved_model_path(),
            PathBuf::from("/tmp/ptt-models/custom-model.bin")
        );
    }
}
