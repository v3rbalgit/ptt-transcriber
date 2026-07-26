//! Tauri IPC commands for the settings window.
//!
//! The settings UI loads and saves the TOML config via these commands.
//! Field changes are classified into "live-applicable" (sent over the
//! `DaemonControl` channel and effective immediately) and "restart-required"
//! (the daemon captured those at startup; the UI surfaces a Restart banner).

use std::str::FromStr;

use crossbeam_channel::Sender;
use global_hotkey::hotkey::HotKey;
use ptt_config::{
    AccelerationPreference, AppConfig, ConfigLoadError, ConfigSaveError, LoggingConfig, LoggingMode, OutputMode,
    load_or_default, save_to_default,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::control::DaemonControl;
use crate::output::delivery_mode_from_config;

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
    pub translation_enabled: bool,
    pub translation_target_language: String,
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
            translation_enabled: config.transcription.translation.enabled,
            translation_target_language: config.transcription.translation.target_language.clone(),
        }
    }
}

/// Response sent back to the settings UI after a successful save.
///
/// `needs_restart` is true only when at least one *restart-required* field
/// changed. Live-applicable changes (output mode, language) are forwarded to
/// the daemon over the control channel and don't trigger the restart banner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSettingsResult {
    pub message: String,
    pub config_path: String,
    pub needs_restart: bool,
}

/// Classification of changes between two `AppConfig` snapshots.
///
/// The daemon can apply two fields without restarting:
///   * `output.mode` -- pure flag flip on `AppOutput`
///   * `transcription.language` -- next transcribe call reads the new value
///
/// Everything else still requires a restart because the daemon captured it at
/// startup (hotkey registration, model load, translation task, GPU preference,
/// logging mode).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChangeSet {
    /// New delivery mode if `output.mode` changed.
    pub output_mode: Option<ptt_output::DeliveryMode>,
    /// New language string if `transcription.language` changed.
    pub language: Option<String>,
    /// At least one restart-required field changed.
    pub restart_required: bool,
}

impl ConfigChangeSet {
    /// Compares two configs and produces the change classification.
    pub fn between(old: &AppConfig, new: &AppConfig) -> Self {
        let output_mode = (old.output.mode != new.output.mode).then(|| delivery_mode_from_config(&new.output));
        let language =
            (old.transcription.language != new.transcription.language).then(|| new.transcription.language.clone());
        let restart_required = old.hotkey.shortcut != new.hotkey.shortcut
            || old.transcription.model != new.transcription.model
            || old.transcription.model_auto_select != new.transcription.model_auto_select
            || old.transcription.gpu.preference != new.transcription.gpu.preference
            || old.transcription.translation != new.transcription.translation
            || old.logging.mode != new.logging.mode;
        Self {
            output_mode,
            language,
            restart_required,
        }
    }

    /// Produces the `DaemonControl` messages that realize the live updates.
    pub fn live_messages(&self) -> Vec<DaemonControl> {
        let mut messages = Vec::new();
        if let Some(mode) = self.output_mode {
            messages.push(DaemonControl::UpdateOutputMode(mode));
        }
        if let Some(language) = &self.language {
            messages.push(DaemonControl::UpdateLanguage(language.clone()));
        }
        messages
    }

    /// Whether the user must restart for some changes to take effect.
    pub const fn requires_restart(&self) -> bool {
        self.restart_required
    }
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

/// Reads the on-disk config and returns the editable subset for the UI.
/// If the config file is missing, defaults are returned (the file is created
/// lazily on the first save).
#[tauri::command]
pub fn load_settings() -> Result<SettingsViewModel, SettingsError> {
    let config = load_or_default()?;
    Ok(SettingsViewModel::from(&config))
}

/// Persists the edited settings and dispatches live updates.
///
/// Flow:
/// 1. Validate the hotkey shortcut (cheap parse) so an invalid combo can't
///    leak into the saved file.
/// 2. Load the current on-disk config, clone it, and overlay the editable
///    `SettingsViewModel` fields. Non-editable fields (audio device,
///    `model_directory`, log level/path) are preserved verbatim.
/// 3. Classify the diff via [`ConfigChangeSet`].
/// 4. Save the new config to disk -- the file is the source of truth.
/// 5. Best-effort send each live update to the daemon. A failed send only
///    logs (the daemon may have exited); a restart would still pick up the
///    new file.
/// 6. Return `needs_restart` so the UI knows whether to surface the banner.
#[tauri::command]
pub fn save_settings(
    settings: SettingsViewModel,
    control: tauri::State<'_, Sender<DaemonControl>>,
) -> Result<SaveSettingsResult, SettingsError> {
    validate_hotkey(&settings.hotkey_shortcut)?;

    let old_config = load_or_default()?;
    let mut new_config = old_config.clone();
    new_config.hotkey.shortcut = settings.hotkey_shortcut;
    new_config.output.mode = settings.output_mode;
    new_config.transcription.gpu.preference = settings.gpu_preference;
    new_config.transcription.model = settings.model;
    new_config.transcription.model_auto_select = settings.model_auto_select;
    new_config.transcription.language = settings.language;
    new_config.transcription.translation.enabled = settings.translation_enabled;
    new_config.transcription.translation.target_language = settings.translation_target_language;
    new_config.logging = LoggingConfig {
        mode: settings.logging_mode,
        level: new_config.logging.level,
        file_path: new_config.logging.file_path.clone(),
    };

    let changes = ConfigChangeSet::between(&old_config, &new_config);
    let path = save_to_default(&new_config)?;

    // Forward live updates after the file is persisted. The file is the
    // source of truth; the channel is best-effort delivery to a daemon that
    // may not be alive. A `SendError` here means the daemon thread exited
    // (e.g., text-injector init failed at startup) -- we still saved the
    // file but the user must restart to pick the change up. We surface that
    // by promoting the response to needs_restart with a different message.
    let mut daemon_unreachable = false;
    for message in changes.live_messages() {
        if let Err(error) = control.send(message) {
            tracing::warn!(%error, "failed to deliver live config update; daemon thread is not running");
            daemon_unreachable = true;
        }
    }

    let needs_restart = changes.requires_restart() || daemon_unreachable;
    let message = if daemon_unreachable {
        "Settings saved, but the background daemon isn't responding. Restart to apply.".to_owned()
    } else if needs_restart {
        "Settings saved. Restart to apply changes.".to_owned()
    } else {
        "Settings applied.".to_owned()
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
pub fn restart_app(app: tauri::AppHandle) {
    app.request_restart();
}

/// Hides (without destroying) the window that issued the call. Used by the
/// settings and about windows so their Close button doesn't terminate the
/// webview -- the tray menu is the only quit affordance.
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
    use ptt_output::DeliveryMode;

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
        assert_eq!(view.translation_enabled, config.transcription.translation.enabled);
        assert_eq!(
            view.translation_target_language,
            config.transcription.translation.target_language
        );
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

    #[test]
    fn change_set_is_empty_when_configs_match() {
        let config = AppConfig::default();

        let changes = ConfigChangeSet::between(&config, &config);

        assert_eq!(changes.output_mode, None);
        assert_eq!(changes.language, None);
        assert!(!changes.requires_restart());
        assert!(changes.live_messages().is_empty());
    }

    #[test]
    fn change_set_classifies_output_mode_as_live() {
        let mut new = AppConfig::default();
        new.output.mode = OutputMode::ClipboardOnly;

        let changes = ConfigChangeSet::between(&AppConfig::default(), &new);

        assert_eq!(changes.output_mode, Some(DeliveryMode::ClipboardOnly));
        assert!(!changes.requires_restart());
        assert_eq!(
            changes.live_messages(),
            vec![DaemonControl::UpdateOutputMode(DeliveryMode::ClipboardOnly)]
        );
    }

    #[test]
    fn change_set_classifies_language_as_live() {
        let mut new = AppConfig::default();
        new.transcription.language = "es".to_owned();

        let changes = ConfigChangeSet::between(&AppConfig::default(), &new);

        assert_eq!(changes.language.as_deref(), Some("es"));
        assert!(!changes.requires_restart());
        assert_eq!(changes.live_messages(), vec![DaemonControl::UpdateLanguage("es".to_owned())]);
    }

    #[test]
    fn change_set_classifies_hotkey_as_restart_required() {
        let mut new = AppConfig::default();
        new.hotkey.shortcut = "Alt+F1".to_owned();

        let changes = ConfigChangeSet::between(&AppConfig::default(), &new);

        assert!(changes.requires_restart());
        assert!(changes.live_messages().is_empty());
    }

    #[test]
    fn change_set_classifies_model_as_restart_required() {
        let mut new = AppConfig::default();
        new.transcription.model = "ggml-small.en-q5_1.bin".to_owned();

        let changes = ConfigChangeSet::between(&AppConfig::default(), &new);

        assert!(changes.requires_restart());
        assert!(changes.live_messages().is_empty());
    }

    #[test]
    fn change_set_classifies_translation_as_restart_required() {
        let mut new = AppConfig::default();
        new.transcription.translation.enabled = true;

        let changes = ConfigChangeSet::between(&AppConfig::default(), &new);

        assert!(changes.requires_restart());
        assert!(changes.live_messages().is_empty());
    }

    #[test]
    fn change_set_classifies_logging_mode_as_restart_required() {
        let mut new = AppConfig::default();
        new.logging.mode = LoggingMode::Off;

        let changes = ConfigChangeSet::between(&AppConfig::default(), &new);

        assert!(changes.requires_restart());
        assert!(changes.live_messages().is_empty());
    }

    #[test]
    fn change_set_combines_live_and_restart_changes() {
        let mut new = AppConfig::default();
        new.output.mode = OutputMode::ClipboardOnly;
        new.transcription.language = "fr".to_owned();
        new.hotkey.shortcut = "Alt+F1".to_owned();

        let changes = ConfigChangeSet::between(&AppConfig::default(), &new);

        assert!(changes.requires_restart());
        assert_eq!(changes.live_messages().len(), 2);
    }
}
