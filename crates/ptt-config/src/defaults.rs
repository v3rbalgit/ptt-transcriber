use std::path::PathBuf;

/// Default hotkey used in docs and early local testing.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Shift+Space";

/// The first slice stays local-first so later backends can be added behind the
/// same typed boundary.
pub const DEFAULT_MODEL: &str = "ggml-base.en-q5_1.bin";
pub const DEFAULT_MODEL_SHA1: &str = "d26d7ce5a1b6e57bea5d0431b9c20ae49423c94a";
pub const DEFAULT_MODEL_MAX_BYTES: u64 = 96 * 1024 * 1024;

// Multilingual base model (~57 MiB on disk). This is the low-memory fallback
// for language auto-detection and non-English transcription.
pub const BASE_MODEL: &str = "ggml-base-q5_1.bin";
pub const BASE_MODEL_SHA1: &str = "a3733eda680ef76256db5fc5dd9de8629e62c5e7";
pub const BASE_MODEL_MAX_BYTES: u64 = 96 * 1024 * 1024;

// Small models (~181 MiB on disk, ~500 MB RAM).
// Use the .en variant for English-only workloads (same size, higher accuracy).
pub const SMALL_MODEL: &str = "ggml-small-q5_1.bin";
pub const SMALL_MODEL_SHA1: &str = "6fe57ddcfdd1c6b07cdcc73aaf620810ce5fc771";
pub const SMALL_MODEL_MAX_BYTES: u64 = 200 * 1024 * 1024;

pub const SMALL_EN_MODEL: &str = "ggml-small.en-q5_1.bin";
pub const SMALL_EN_MODEL_SHA1: &str = "20f54878d608f94e4a8ee3ae56016571d47cba34";
pub const SMALL_EN_MODEL_MAX_BYTES: u64 = 200 * 1024 * 1024;

// Medium models (~514 MiB on disk, ~1.2 GB RAM). Recommended for GPU builds.
pub const MEDIUM_MODEL: &str = "ggml-medium-q5_0.bin";
pub const MEDIUM_MODEL_SHA1: &str = "7718d4c1ec62ca96998f058114db98236937490e";
pub const MEDIUM_MODEL_MAX_BYTES: u64 = 560 * 1024 * 1024;

pub const MEDIUM_EN_MODEL: &str = "ggml-medium.en-q5_0.bin";
pub const MEDIUM_EN_MODEL_SHA1: &str = "bb3b5281bddd61605d6fc76bc5b92d8f20284c3b";
pub const MEDIUM_EN_MODEL_MAX_BYTES: u64 = 560 * 1024 * 1024;

// Large-v3-turbo (~547 MiB on disk, ~2.3 GB RAM). No English-only variant exists.
// Requires a GPU build for acceptable push-to-talk latency.
pub const LARGE_TURBO_MODEL: &str = "ggml-large-v3-turbo-q5_0.bin";
pub const LARGE_TURBO_MODEL_SHA1: &str = "e050f7970618a659205450ad97eb95a18d69c9ee";
pub const LARGE_TURBO_MODEL_MAX_BYTES: u64 = 600 * 1024 * 1024;

pub fn default_language() -> String {
    "en".to_owned()
}

pub fn default_translation_target_language() -> String {
    "en".to_owned()
}

/// Languages exposed by the local M2M100 translation UI.
pub const SUPPORTED_TRANSLATION_LANGUAGES: &[&str] = &["en", "cs", "sk", "de", "es", "fr", "it", "pt"];

/// Returns whether a language is available in the settings-backed local
/// translation contract.
pub fn is_supported_translation_language(language: &str) -> bool {
    let normalized = language.trim();
    SUPPORTED_TRANSLATION_LANGUAGES
        .iter()
        .any(|candidate| normalized.eq_ignore_ascii_case(candidate))
}

pub const DEFAULT_MODEL_AUTO_SELECT: bool = true;

pub const fn default_model_auto_select() -> bool {
    DEFAULT_MODEL_AUTO_SELECT
}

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
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("ptt-transcriber")
            .join("logs")
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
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
        BASE_MODEL => Some(BASE_MODEL_SHA1),
        SMALL_MODEL => Some(SMALL_MODEL_SHA1),
        SMALL_EN_MODEL => Some(SMALL_EN_MODEL_SHA1),
        MEDIUM_MODEL => Some(MEDIUM_MODEL_SHA1),
        MEDIUM_EN_MODEL => Some(MEDIUM_EN_MODEL_SHA1),
        LARGE_TURBO_MODEL => Some(LARGE_TURBO_MODEL_SHA1),
        _ => None,
    }
}

pub fn supported_model_max_bytes(model: &str) -> Option<u64> {
    match model {
        DEFAULT_MODEL => Some(DEFAULT_MODEL_MAX_BYTES),
        BASE_MODEL => Some(BASE_MODEL_MAX_BYTES),
        SMALL_MODEL => Some(SMALL_MODEL_MAX_BYTES),
        SMALL_EN_MODEL => Some(SMALL_EN_MODEL_MAX_BYTES),
        MEDIUM_MODEL => Some(MEDIUM_MODEL_MAX_BYTES),
        MEDIUM_EN_MODEL => Some(MEDIUM_EN_MODEL_MAX_BYTES),
        LARGE_TURBO_MODEL => Some(LARGE_TURBO_MODEL_MAX_BYTES),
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
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("ptt-transcriber")
            .join("ptt-transcriber.toml")
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("Library")
            .join("Application Support")
            .join("ptt-transcriber")
            .join("ptt-transcriber.toml")
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::env::var_os("HOME")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join(".config")
            .join("ptt-transcriber")
            .join("ptt-transcriber.toml")
    }
}

pub fn default_model_directory() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("ptt-transcriber")
            .join("models")
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join("Library")
            .join("Application Support")
            .join("ptt-transcriber")
            .join("models")
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::env::var_os("HOME")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join(".config")
            .join("ptt-transcriber")
            .join("models")
    }
}

/// Platform-specific cache directory for the local text-translation model.
pub fn default_translation_model_directory() -> PathBuf {
    default_model_directory().join("m2m100-418m-ct2-int8")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every registered model must return Some from both lookup functions.
    // This acts as a registry completeness guard: adding a constant without
    // wiring it into the match arms will make these tests fail.
    #[test]
    fn supported_model_sha1_returns_some_for_all_registered_models() {
        assert!(
            supported_model_sha1(DEFAULT_MODEL).is_some(),
            "DEFAULT_MODEL missing from sha1 registry"
        );
        assert!(
            supported_model_sha1(BASE_MODEL).is_some(),
            "BASE_MODEL missing from sha1 registry"
        );
        assert!(
            supported_model_sha1(SMALL_MODEL).is_some(),
            "SMALL_MODEL missing from sha1 registry"
        );
        assert!(
            supported_model_sha1(SMALL_EN_MODEL).is_some(),
            "SMALL_EN_MODEL missing from sha1 registry"
        );
        assert!(
            supported_model_sha1(MEDIUM_MODEL).is_some(),
            "MEDIUM_MODEL missing from sha1 registry"
        );
        assert!(
            supported_model_sha1(MEDIUM_EN_MODEL).is_some(),
            "MEDIUM_EN_MODEL missing from sha1 registry"
        );
        assert!(
            supported_model_sha1(LARGE_TURBO_MODEL).is_some(),
            "LARGE_TURBO_MODEL missing from sha1 registry"
        );
    }

    #[test]
    fn supported_model_max_bytes_returns_some_for_all_registered_models() {
        assert!(
            supported_model_max_bytes(DEFAULT_MODEL).is_some(),
            "DEFAULT_MODEL missing from max_bytes registry"
        );
        assert!(
            supported_model_max_bytes(BASE_MODEL).is_some(),
            "BASE_MODEL missing from max_bytes registry"
        );
        assert!(
            supported_model_max_bytes(SMALL_MODEL).is_some(),
            "SMALL_MODEL missing from max_bytes registry"
        );
        assert!(
            supported_model_max_bytes(SMALL_EN_MODEL).is_some(),
            "SMALL_EN_MODEL missing from max_bytes registry"
        );
        assert!(
            supported_model_max_bytes(MEDIUM_MODEL).is_some(),
            "MEDIUM_MODEL missing from max_bytes registry"
        );
        assert!(
            supported_model_max_bytes(MEDIUM_EN_MODEL).is_some(),
            "MEDIUM_EN_MODEL missing from max_bytes registry"
        );
        assert!(
            supported_model_max_bytes(LARGE_TURBO_MODEL).is_some(),
            "LARGE_TURBO_MODEL missing from max_bytes registry"
        );
    }

    // Unknown names must return None so the validator can reject them.
    #[test]
    fn supported_model_sha1_returns_none_for_unknown_model() {
        assert!(supported_model_sha1("unknown.bin").is_none());
        assert!(supported_model_sha1("").is_none());
    }

    #[test]
    fn supported_model_max_bytes_returns_none_for_unknown_model() {
        assert!(supported_model_max_bytes("unknown.bin").is_none());
        assert!(supported_model_max_bytes("").is_none());
    }

    #[test]
    fn supported_translation_languages_cover_settings_choices() {
        for language in ["en", "cs", "sk", "de", "es", "fr", "it", "pt"] {
            assert!(is_supported_translation_language(language));
        }

        assert!(is_supported_translation_language("EN"));
        assert!(!is_supported_translation_language("auto"));
        assert!(!is_supported_translation_language("xx"));
    }

    // Pin the exact upstream hashes so any accidental constant change is caught.
    #[test]
    fn sha1_constants_match_upstream_values() {
        assert_eq!(
            supported_model_sha1(DEFAULT_MODEL),
            Some("d26d7ce5a1b6e57bea5d0431b9c20ae49423c94a")
        );
        assert_eq!(
            supported_model_sha1(BASE_MODEL),
            Some("a3733eda680ef76256db5fc5dd9de8629e62c5e7")
        );
        assert_eq!(
            supported_model_sha1(SMALL_MODEL),
            Some("6fe57ddcfdd1c6b07cdcc73aaf620810ce5fc771")
        );
        assert_eq!(
            supported_model_sha1(SMALL_EN_MODEL),
            Some("20f54878d608f94e4a8ee3ae56016571d47cba34")
        );
        assert_eq!(
            supported_model_sha1(MEDIUM_MODEL),
            Some("7718d4c1ec62ca96998f058114db98236937490e")
        );
        assert_eq!(
            supported_model_sha1(MEDIUM_EN_MODEL),
            Some("bb3b5281bddd61605d6fc76bc5b92d8f20284c3b")
        );
        assert_eq!(
            supported_model_sha1(LARGE_TURBO_MODEL),
            Some("e050f7970618a659205450ad97eb95a18d69c9ee")
        );
    }

    // Sanity-check that size caps are ordered consistently with model tier.
    #[test]
    fn max_bytes_are_ordered_by_model_tier() {
        let default_max = supported_model_max_bytes(DEFAULT_MODEL).unwrap();
        let base_max = supported_model_max_bytes(BASE_MODEL).unwrap();
        let small_max = supported_model_max_bytes(SMALL_MODEL).unwrap();
        let medium_max = supported_model_max_bytes(MEDIUM_MODEL).unwrap();
        let large_max = supported_model_max_bytes(LARGE_TURBO_MODEL).unwrap();

        assert_eq!(default_max, base_max, "base variants should share the same cap");
        assert!(base_max < small_max, "base cap should be smaller than small cap");
        assert!(small_max <= medium_max, "small cap should be <= medium cap");
        assert!(medium_max <= large_max, "medium cap should be <= large cap");
    }
}
