use std::str::FromStr;

use global_hotkey::hotkey::HotKey;
use ptt_config::{
    AccelerationPreference, AppConfig, ConfigLoadError, ConfigSaveError, LoggingConfig, LoggingMode, OutputMode,
    load_or_default, save_to_default,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsViewModel {
    pub hotkey_shortcut: String,
    pub output_mode: OutputMode,
    pub gpu_preference: AccelerationPreference,
    pub logging_mode: LoggingMode,
    pub model: String,
    pub model_auto_select: bool,
    pub language: String,
}

impl From<&AppConfig> for SettingsViewModel {
    fn from(config: &AppConfig) -> Self {
        Self {
            hotkey_shortcut: config.hotkey.shortcut.clone(),
            output_mode: config.output.mode,
            gpu_preference: config.transcription.gpu.preference,
            logging_mode: config.logging.mode,
            model: config.transcription.model.clone(),
            model_auto_select: config.transcription.model_auto_select,
            language: config.transcription.language.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSettingsResult {
    pub message: String,
    pub config_path: String,
}

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error(transparent)]
    Load(#[from] ConfigLoadError),
    #[error(transparent)]
    Save(#[from] ConfigSaveError),
    #[error("invalid hotkey shortcut '{shortcut}': {message}")]
    InvalidHotkey { shortcut: String, message: String },
}

impl Serialize for SettingsError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[tauri::command]
pub fn load_settings() -> Result<SettingsViewModel, SettingsError> {
    let config = load_or_default()?;
    Ok(SettingsViewModel::from(&config))
}

#[tauri::command]
pub fn save_settings(settings: SettingsViewModel) -> Result<SaveSettingsResult, SettingsError> {
    validate_hotkey(&settings.hotkey_shortcut)?;

    let mut config = load_or_default()?;
    config.hotkey.shortcut = settings.hotkey_shortcut;
    config.output.mode = settings.output_mode;
    config.transcription.gpu.preference = settings.gpu_preference;
    config.transcription.model = settings.model;
    config.transcription.model_auto_select = settings.model_auto_select;
    config.transcription.language = settings.language;
    config.logging = LoggingConfig {
        mode: settings.logging_mode,
        level: config.logging.level,
        file_path: config.logging.file_path.clone(),
    };

    let path = save_to_default(&config)?;
    Ok(SaveSettingsResult {
        message: "Settings saved. Restart the app to apply changes.".to_owned(),
        config_path: path.display().to_string(),
    })
}

#[tauri::command]
pub fn hide_window(window: tauri::WebviewWindow) -> Result<(), String> {
    window.hide().map_err(|error| error.to_string())
}

fn validate_hotkey(shortcut: &str) -> Result<(), SettingsError> {
    HotKey::from_str(shortcut)
        .map(|_| ())
        .map_err(|error| SettingsError::InvalidHotkey {
            shortcut: shortcut.to_owned(),
            message: error.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_view_model_copies_current_runtime_fields() {
        let config = AppConfig::default();
        let view = SettingsViewModel::from(&config);

        assert_eq!(view.hotkey_shortcut, config.hotkey.shortcut);
        assert_eq!(view.output_mode, config.output.mode);
        assert_eq!(view.gpu_preference, config.transcription.gpu.preference);
        assert_eq!(view.logging_mode, config.logging.mode);
        assert_eq!(view.model, config.transcription.model);
        assert_eq!(view.model_auto_select, config.transcription.model_auto_select);
        assert_eq!(view.language, config.transcription.language);
    }

    #[test]
    fn validate_hotkey_rejects_invalid_shortcut() {
        let error = validate_hotkey("not-a-shortcut").expect_err("invalid shortcut should fail");

        assert!(matches!(error, SettingsError::InvalidHotkey { .. }));
    }

    #[test]
    fn validate_hotkey_accepts_supported_shortcut() {
        validate_hotkey("Ctrl+Shift+Space").expect("default shortcut should be valid");
    }
}
