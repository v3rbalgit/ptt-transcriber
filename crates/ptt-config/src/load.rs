use std::fs;
use std::path::Path;

use crate::config::AppConfig;
use crate::defaults::default_config_path;
use crate::error::ConfigLoadError;

/// Loads configuration from TOML text, applies serde defaults, and validates
/// the resulting semantic shape.
pub fn load_from_str(contents: &str) -> Result<AppConfig, ConfigLoadError> {
    let config: AppConfig = toml::from_str(contents)?;
    config.validate()?;
    Ok(config)
}

/// Loads configuration from a specific path. Path discovery is intentionally
/// left out of the first slice so callers stay explicit about where config came
/// from.
pub fn load_from_path(path: impl AsRef<Path>) -> Result<AppConfig, ConfigLoadError> {
    let path = path.as_ref();
    let contents = fs::read_to_string(path).map_err(|source| ConfigLoadError::Read {
        path: path.to_path_buf(),
        source,
    })?;

    load_from_str(&contents)
}

/// Tries to load configuration from the platform default path.
///
/// Returns `AppConfig::default()` when the config file does not exist yet so
/// new installs work out of the box.  Parse and validation errors are
/// propagated unchanged — a file that exists but is broken should be reported
/// loudly, not silently replaced with defaults.
pub fn load_or_default() -> Result<AppConfig, ConfigLoadError> {
    let path = default_config_path();

    match load_from_path(&path) {
        Ok(config) => Ok(config),
        Err(ConfigLoadError::Read { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            // Missing config is expected on first run.
            Ok(AppConfig::default())
        }
        Err(other) => Err(other),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::config::{AccelerationPreference, OutputMode};
    use crate::error::ConfigValidationError;
    use crate::{LogLevel, LoggingMode};

    #[test]
    fn empty_toml_uses_defaults() {
        let config = load_from_str("").expect("empty config should deserialize");

        assert_eq!(config.hotkey.shortcut, "Ctrl+Shift+Space");
        assert_eq!(config.transcription.model, "ggml-base.en-q5_1.bin");
        assert_eq!(config.transcription.language, "en");
        assert!(!config.transcription.translation.enabled);
        assert_eq!(config.transcription.translation.target_language, "en");
        assert!(config.transcription.model_auto_select);
        assert_eq!(config.transcription.gpu.preference, AccelerationPreference::Auto);
        assert_eq!(config.output.mode, OutputMode::Inject);
        assert_eq!(config.logging.mode, LoggingMode::Console);
        assert_eq!(config.logging.level, LogLevel::Info);
    }

    #[test]
    fn toml_overrides_selected_values() {
        let config = load_from_str(
            r#"
                [hotkey]
                shortcut = "F9"

                [audio]
                selected_input_device = "Podcast Mic"

                [transcription]
                model = "ggml-base-q5_1.bin"
                language = "de"
                model_auto_select = false

                [transcription.gpu]
                preference = "cpu_only"

                [transcription.translation]
                enabled = true
                target_language = "en"

                [output]
                mode = "clipboard_only"

                [logging]
                mode = "dual"
                level = "warn"
            "#,
        )
        .expect("valid config should load");

        assert_eq!(config.hotkey.shortcut, "F9");
        assert_eq!(config.audio.selected_input_device.as_deref(), Some("Podcast Mic"));
        assert_eq!(config.transcription.model, "ggml-base-q5_1.bin");
        assert_eq!(config.transcription.language, "de");
        assert!(!config.transcription.model_auto_select);
        assert_eq!(config.transcription.gpu.preference, AccelerationPreference::CpuOnly);
        assert!(config.transcription.translation.enabled);
        assert_eq!(config.transcription.translation.target_language, "en");
        assert_eq!(config.output.mode, OutputMode::ClipboardOnly);
        assert_eq!(config.logging.mode, LoggingMode::Dual);
        assert_eq!(config.logging.level, LogLevel::Warn);
    }

    #[test]
    fn invalid_toml_returns_parse_error() {
        let error = load_from_str("[hotkey").expect_err("invalid TOML should fail");

        assert!(matches!(error, ConfigLoadError::Parse(_)));
    }

    #[test]
    fn semantic_validation_errors_are_preserved() {
        let error = load_from_str(
            r#"
                [hotkey]
                shortcut = ""
            "#,
        )
        .expect_err("empty hotkey should fail validation");

        assert!(matches!(
            error,
            ConfigLoadError::Validation(ConfigValidationError::EmptyHotkeyShortcut)
        ));
    }

    #[test]
    fn path_loading_reads_explicit_file() {
        let path = unique_test_path("ptt-config-load");
        fs::write(
            &path,
            r#"
                [hotkey]
                shortcut = "F10"
            "#,
        )
        .expect("test should write config file");

        let result = load_from_path(&path);
        let _ = fs::remove_file(&path);

        let config = result.expect("config file should load");
        assert_eq!(config.hotkey.shortcut, "F10");
    }

    fn unique_test_path(prefix: &str) -> PathBuf {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();

        std::env::temp_dir().join(format!("{prefix}-{timestamp}.toml"))
    }
}
