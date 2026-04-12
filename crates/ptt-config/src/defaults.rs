use std::path::PathBuf;

/// Default hotkey used in docs and early local testing.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Shift+Space";

/// The first slice stays local-first so later backends can be added behind the
/// same typed boundary.
pub const DEFAULT_MODEL: &str = "ggml-base.en-q5_0.bin";
pub const DEFAULT_MODEL_SHA1: &str = "a3733eda680ef76256db5fc5dd9de8629e62c5e7";
pub const DEFAULT_MODEL_MAX_BYTES: u64 = 96 * 1024 * 1024;

pub fn default_shortcut() -> String {
    DEFAULT_SHORTCUT.to_owned()
}

pub fn default_model() -> String {
    DEFAULT_MODEL.to_owned()
}

/// Platform-specific directory for durable rotating log files.
///
/// Logs are written outside the config directory so operational diagnostics do
/// not get mixed into user-edited TOML state.
pub fn default_log_directory() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ptt-transcriber")
            .join("logs")
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("Logs")
            .join("ptt-transcriber")
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|home| home.join(".local").join("state"))
            })
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ptt-transcriber")
            .join("logs")
    }
}

pub fn supported_model_sha1(model: &str) -> Option<&'static str> {
    match model {
        DEFAULT_MODEL => Some(DEFAULT_MODEL_SHA1),
        _ => None,
    }
}

pub fn supported_model_max_bytes(model: &str) -> Option<u64> {
    match model {
        DEFAULT_MODEL => Some(DEFAULT_MODEL_MAX_BYTES),
        _ => None,
    }
}

/// Platform-specific path for the user config file.
/// On all platforms the file is named `ptt-transcriber.toml` and lives in the
/// standard per-user config directory for the OS.
pub fn default_config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ptt-transcriber")
            .join("ptt-transcriber.toml")
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("Application Support")
            .join("ptt-transcriber")
            .join("ptt-transcriber.toml")
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config")
            .join("ptt-transcriber")
            .join("ptt-transcriber.toml")
    }
}

pub fn default_model_directory() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ptt-transcriber")
            .join("models")
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("Application Support")
            .join("ptt-transcriber")
            .join("models")
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config")
            .join("ptt-transcriber")
            .join("models")
    }
}
