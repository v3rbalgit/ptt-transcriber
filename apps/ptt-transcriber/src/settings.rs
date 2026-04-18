//! Tauri IPC commands for the settings window.
//!
//! The settings UI loads and saves the TOML config via these commands.
//! Changes require an app restart because the daemon thread captures its
//! config at startup and does not watch for live changes.

use std::str::FromStr;

use global_hotkey::hotkey::HotKey;
use ptt_config::{
    AccelerationPreference, AppConfig, ConfigLoadError, ConfigSaveError, LoggingConfig, LoggingMode, OutputMode,
    load_or_default, save_to_default,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Flat projection of `AppConfig` fields exposed to the settings UI.
///
/// Only includes fields the user can edit through the GUI. Intentionally
/// omits derived/internal values (file paths, log level) that are either
/// computed or too advanced for the settings panel.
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

/// Response sent back to the settings UI after a successful save.
///
/// `needs_restart` is `true` when the persisted config differs from the one
/// already on disk -- in Phase 1 every applicable change requires restarting
/// the daemon thread to take effect, since the daemon captures its config
/// once at startup. The UI uses this flag to surface the restart banner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSettingsResult {
    pub message: String,
    pub config_path: String,
    pub needs_restart: bool,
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

/// Serializes as a plain string for Tauri IPC -- the frontend displays
/// the error message directly, not structured error data.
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

    let old_config = load_or_default()?;
    let mut new_config = old_config.clone();
    new_config.hotkey.shortcut = settings.hotkey_shortcut;
    new_config.output.mode = settings.output_mode;
    new_config.transcription.gpu.preference = settings.gpu_preference;
    new_config.transcription.model = settings.model;
    new_config.transcription.model_auto_select = settings.model_auto_select;
    new_config.transcription.language = settings.language;
    new_config.logging = LoggingConfig {
        mode: settings.logging_mode,
        level: new_config.logging.level,
        file_path: new_config.logging.file_path.clone(),
    };

    let needs_restart = new_config != old_config;
    let path = save_to_default(&new_config)?;
    let message = if needs_restart {
        "Settings saved. Restart to apply changes.".to_owned()
    } else {
        "Settings saved.".to_owned()
    };
    Ok(SaveSettingsResult {
        message,
        config_path: path.display().to_string(),
        needs_restart,
    })
}

/// Restarts the entire process. Triggered from the settings window when the
/// user accepts the restart banner. Uses `request_restart` (not `restart`)
/// because Tauri command handlers run off the main thread, and the docs of
/// `AppHandle::restart` warn it cannot reliably deliver `RunEvent::Exit`
/// from a non-main thread.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "tauri command handler requires owned AppHandle"
)]
pub fn restart_app(app: tauri::AppHandle) {
    app.request_restart();
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "tauri command handler requires owned WebviewWindow"
)]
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
