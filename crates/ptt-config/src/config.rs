use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::defaults::{
    default_language, default_model, default_model_auto_select, default_model_directory, default_shortcut,
    supported_model_max_bytes, supported_model_sha1,
};
use crate::error::ConfigValidationError;
use crate::logging::LoggingConfig;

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
    /// Logging configuration for runtime output.
    pub logging: LoggingConfig,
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

        if self.transcription.language.trim().is_empty() {
            return Err(ConfigValidationError::EmptyTranscriptionLanguage);
        }

        let model_path = Path::new(&self.transcription.model);
        if model_path.components().count() != 1 || model_path.file_name() != Some(model_path.as_os_str()) {
            return Err(ConfigValidationError::ModelMustBeFilename);
        }

        if supported_model_sha1(&self.transcription.model).is_none() {
            return Err(ConfigValidationError::UnsupportedTranscriptionModel(
                self.transcription.model.clone(),
            ));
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

/// Runtime preference for how the local backend should use available hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccelerationPreference {
    /// Use GPU acceleration when the current build includes it, otherwise fall
    /// back to CPU without failing startup.
    #[default]
    Auto,
    /// Force the backend to stay on CPU even if the build includes GPU support.
    CpuOnly,
}

/// Coarse-grained accelerator policy for the local backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GpuConfig {
    /// Runtime preference for accelerator usage.
    pub preference: AccelerationPreference,
}

/// Transcription settings that are independent of the concrete adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranscriptionConfig {
    /// Model identifier is a simple string for now because model management is
    /// outside the first implementation slice.
    #[serde(default = "default_model")]
    pub model: String,
    /// Language code for transcription (ISO 639-1, e.g. `en`, `es`, `fr`).
    #[serde(default = "default_language")]
    pub language: String,
    /// Automatically choose a stronger model when the machine has enough RAM
    /// and a usable GPU-capable build/runtime path.
    #[serde(default = "default_model_auto_select")]
    pub model_auto_select: bool,
    /// Directory containing local Whisper model files.
    #[serde(default = "default_model_directory")]
    pub model_directory: PathBuf,
    /// Accelerator preference for the local backend.
    pub gpu: GpuConfig,
}

impl Default for TranscriptionConfig {
    fn default() -> Self {
        Self {
            model: default_model(),
            language: default_language(),
            model_auto_select: default_model_auto_select(),
            model_directory: default_model_directory(),
            gpu: GpuConfig::default(),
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

    /// Returns the pinned upstream hash for the configured model artifact.
    pub fn expected_model_sha1(&self) -> Option<&'static str> {
        supported_model_sha1(&self.model)
    }

    /// Returns the maximum acceptable download size for the configured model.
    pub fn max_model_download_bytes(&self) -> Option<u64> {
        supported_model_max_bytes(&self.model)
    }
}

/// Delivery mode for final transcript output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    /// Inject text via native keystroke simulation, with clipboard fallback.
    #[default]
    Inject,
    /// Write to the clipboard only; do not simulate keystrokes.
    ClipboardOnly,
}

/// Output behavior that later adapters will interpret per platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct OutputConfig {
    /// Preferred delivery path for the final transcript.
    pub mode: OutputMode,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::{LogLevel, LoggingMode};

    #[test]
    fn default_config_matches_expected_bootstrap_values() {
        let config = AppConfig::default();

        assert_eq!(config.hotkey.shortcut, "Ctrl+Shift+Space");
        assert_eq!(config.audio.selected_input_device, None);
        assert_eq!(config.transcription.model, "ggml-base.en-q5_1.bin");
        assert_eq!(config.transcription.language, "en");
        assert!(config.transcription.model_auto_select);
        assert_eq!(config.transcription.gpu.preference, AccelerationPreference::Auto);
        assert!(!config.transcription.model_directory.as_os_str().is_empty());
        assert_eq!(config.output.mode, OutputMode::Inject);
        assert_eq!(config.logging.mode, LoggingMode::Console);
        assert_eq!(config.logging.level, LogLevel::Info);
    }

    #[test]
    fn output_mode_deserializes_inject_variant() {
        let parsed: OutputConfig = toml::from_str("mode = \"inject\"").expect("inject variant should deserialize");

        assert_eq!(parsed.mode, OutputMode::Inject);
    }

    #[test]
    fn validation_rejects_empty_hotkey_shortcut() {
        let config = AppConfig {
            hotkey: HotkeyConfig {
                shortcut: "   ".to_owned(),
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Err(ConfigValidationError::EmptyHotkeyShortcut));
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

        assert_eq!(config.validate(), Err(ConfigValidationError::EmptyTranscriptionModel));
    }

    #[test]
    fn validation_rejects_empty_transcription_language() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                language: "  ".to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Err(ConfigValidationError::EmptyTranscriptionLanguage));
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

        assert_eq!(config.validate(), Err(ConfigValidationError::EmptyModelDirectory));
    }

    #[test]
    fn validation_rejects_model_with_path_components() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: "nested/model.bin".to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Err(ConfigValidationError::ModelMustBeFilename));
    }

    #[test]
    fn validation_rejects_unknown_model_name() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: "custom.bin".to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(
            config.validate(),
            Err(ConfigValidationError::UnsupportedTranscriptionModel("custom.bin".to_owned()))
        );
    }

    #[test]
    fn validation_accepts_small_model() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: crate::defaults::SMALL_MODEL.to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Ok(()));
    }

    #[test]
    fn validation_accepts_small_en_model() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: crate::defaults::SMALL_EN_MODEL.to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Ok(()));
    }

    #[test]
    fn validation_accepts_medium_model() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: crate::defaults::MEDIUM_MODEL.to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Ok(()));
    }

    #[test]
    fn validation_accepts_medium_en_model() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: crate::defaults::MEDIUM_EN_MODEL.to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Ok(()));
    }

    #[test]
    fn validation_accepts_large_turbo_model() {
        let config = AppConfig {
            transcription: TranscriptionConfig {
                model: crate::defaults::LARGE_TURBO_MODEL.to_owned(),
                ..TranscriptionConfig::default()
            },
            ..AppConfig::default()
        };

        assert_eq!(config.validate(), Ok(()));
    }

    #[test]
    fn resolved_model_path_joins_directory_and_model_name() {
        let config = TranscriptionConfig {
            model: "custom-model.bin".to_owned(),
            model_directory: PathBuf::from("/tmp/ptt-models"),
            ..TranscriptionConfig::default()
        };

        assert_eq!(config.resolved_model_path(), PathBuf::from("/tmp/ptt-models/custom-model.bin"));
    }

    #[test]
    fn config_deserializes_gpu_preference_override() {
        let config: AppConfig = toml::from_str(
            r#"
                [transcription]
                model = "ggml-base.en-q5_1.bin"
                language = "es"
                model_auto_select = false

                [transcription.gpu]
                preference = "cpu_only"
            "#,
        )
        .expect("gpu preference override should deserialize");

        assert_eq!(config.transcription.language, "es");
        assert!(!config.transcription.model_auto_select);
        assert_eq!(config.transcription.gpu.preference, AccelerationPreference::CpuOnly);
    }

    #[test]
    fn default_config_includes_logging_console_info() {
        let config = AppConfig::default();

        assert_eq!(config.logging.mode, LoggingMode::Console);
        assert_eq!(config.logging.level, LogLevel::Info);
        assert_eq!(config.logging.file_path, None);
    }

    #[test]
    fn config_deserializes_logging_dual_mode() {
        let config: AppConfig = toml::from_str(
            r#"
                [logging]
                mode = "dual"
                level = "debug"
            "#,
        )
        .expect("logging dual mode should deserialize");

        assert_eq!(config.logging.mode, LoggingMode::Dual);
        assert_eq!(config.logging.level, LogLevel::Debug);
        assert_eq!(config.logging.file_path, None);
    }

    #[test]
    fn config_deserializes_logging_off_mode() {
        let config: AppConfig = toml::from_str(
            r#"
                [logging]
                mode = "off"
            "#,
        )
        .expect("logging off mode should deserialize");

        assert_eq!(config.logging.mode, LoggingMode::Off);
        assert_eq!(config.logging.level, LogLevel::Info);
    }

    #[test]
    fn config_deserializes_logging_with_custom_file_path() {
        let config: AppConfig = toml::from_str(
            r#"
                [logging]
                mode = "dual"
                level = "warn"
                file_path = "/var/log/ptt.log"
            "#,
        )
        .expect("logging with custom path should deserialize");

        assert_eq!(config.logging.mode, LoggingMode::Dual);
        assert_eq!(config.logging.level, LogLevel::Warn);
        assert_eq!(config.logging.file_path, Some(PathBuf::from("/var/log/ptt.log")));
    }
}
