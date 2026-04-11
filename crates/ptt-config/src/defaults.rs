use std::path::PathBuf;

/// Default hotkey used in docs and early local testing.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Shift+Space";

/// The first slice stays local-first so later backends can be added behind the
/// same typed boundary.
pub const DEFAULT_MODEL: &str = "ggml-base.en-q5_0.bin";

pub fn default_shortcut() -> String {
    DEFAULT_SHORTCUT.to_owned()
}

pub fn default_model() -> String {
    DEFAULT_MODEL.to_owned()
}

pub fn default_restore_clipboard() -> bool {
    true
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
