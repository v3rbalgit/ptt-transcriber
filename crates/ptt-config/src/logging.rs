use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::defaults::default_log_directory;

/// Severity level for logging output.
///
/// Controls which log messages are recorded. Defaults to `Info` for production use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    /// Only log errors (most restrictive).
    Error,
    /// Log errors and warnings.
    Warn,
    /// Log errors, warnings, and general information (default).
    #[default]
    #[serde(alias = "info")]
    Info,
    /// Log diagnostic information for development.
    Debug,
    /// Log all possible detail for troubleshooting (most verbose).
    Trace,
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogLevel::Error => write!(f, "error"),
            LogLevel::Warn => write!(f, "warn"),
            LogLevel::Info => write!(f, "info"),
            LogLevel::Debug => write!(f, "debug"),
            LogLevel::Trace => write!(f, "trace"),
        }
    }
}

/// Output destination(s) for logging.
///
/// Determines where log messages are sent. Console-only is the default to avoid
/// cluttering the filesystem during development.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LoggingMode {
    /// Write logs to standard output/error only (default).
    #[default]
    Console,
    /// Write logs to both console and a file.
    Dual,
    /// Disable all logging.
    Off,
}

/// Configuration for runtime logging behavior.
///
/// Allows callers to choose between console, file, or dual output with a
/// configurable severity level. Paths are resolved lazily to support
/// platform-specific defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoggingConfig {
    /// Where logs are written.
    pub mode: LoggingMode,
    /// Minimum severity to log.
    pub level: LogLevel,
    /// Optional file path for file-based logging. If unset, `mode = Dual` uses
    /// the platform default. Other modes ignore this field.
    pub file_path: Option<PathBuf>,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            mode: LoggingMode::Console,
            level: LogLevel::Info,
            file_path: None,
        }
    }
}

impl LoggingConfig {
    /// Resolves the effective log file path.
    ///
    /// Returns `Some(path)` if `mode = Dual`, using `file_path` if set or the
    /// platform default otherwise. Returns `None` for other modes.
    pub fn resolved_log_path(&self) -> Option<PathBuf> {
        match self.mode {
            LoggingMode::Dual => Some(
                self.file_path
                    .clone()
                    .unwrap_or_else(|| default_log_directory().join("ptt-transcriber.log")),
            ),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_logging_is_console_info() {
        let config = LoggingConfig::default();

        assert_eq!(config.mode, LoggingMode::Console);
        assert_eq!(config.level, LogLevel::Info);
        assert_eq!(config.file_path, None);
    }

    #[test]
    fn log_level_displays_correctly() {
        assert_eq!(LogLevel::Error.to_string(), "error");
        assert_eq!(LogLevel::Warn.to_string(), "warn");
        assert_eq!(LogLevel::Info.to_string(), "info");
        assert_eq!(LogLevel::Debug.to_string(), "debug");
        assert_eq!(LogLevel::Trace.to_string(), "trace");
    }

    #[test]
    fn console_mode_resolved_log_path_is_none() {
        let config = LoggingConfig {
            mode: LoggingMode::Console,
            level: LogLevel::Info,
            file_path: Some(PathBuf::from("/tmp/custom.log")),
        };

        assert_eq!(config.resolved_log_path(), None);
    }

    #[test]
    fn dual_mode_with_custom_path() {
        let custom = PathBuf::from("/tmp/custom.log");
        let config = LoggingConfig {
            mode: LoggingMode::Dual,
            level: LogLevel::Debug,
            file_path: Some(custom.clone()),
        };

        assert_eq!(config.resolved_log_path(), Some(custom));
    }

    #[test]
    fn dual_mode_without_path_uses_default() {
        let config = LoggingConfig {
            mode: LoggingMode::Dual,
            level: LogLevel::Info,
            file_path: None,
        };

        let resolved = config.resolved_log_path();
        assert!(resolved.is_some());
        assert!(resolved.unwrap().ends_with("ptt-transcriber.log"));
    }

    #[test]
    fn off_mode_resolved_log_path_is_none() {
        let config = LoggingConfig {
            mode: LoggingMode::Off,
            level: LogLevel::Trace,
            file_path: Some(PathBuf::from("/tmp/should-be-ignored.log")),
        };

        assert_eq!(config.resolved_log_path(), None);
    }

    #[test]
    fn logging_config_deserializes_console_mode() {
        let parsed: LoggingConfig = toml::from_str(
            r#"
                mode = "console"
                level = "warn"
            "#,
        )
        .expect("console mode should deserialize");

        assert_eq!(parsed.mode, LoggingMode::Console);
        assert_eq!(parsed.level, LogLevel::Warn);
    }

    #[test]
    fn logging_config_deserializes_dual_mode() {
        let parsed: LoggingConfig = toml::from_str(
            r#"
                mode = "dual"
                level = "debug"
                file_path = "/var/log/ptt.log"
            "#,
        )
        .expect("dual mode should deserialize");

        assert_eq!(parsed.mode, LoggingMode::Dual);
        assert_eq!(parsed.level, LogLevel::Debug);
        assert_eq!(parsed.file_path, Some(PathBuf::from("/var/log/ptt.log")));
    }

    #[test]
    fn logging_config_deserializes_off_mode() {
        let parsed: LoggingConfig = toml::from_str("mode = \"off\"").expect("off mode should deserialize");

        assert_eq!(parsed.mode, LoggingMode::Off);
        assert_eq!(parsed.level, LogLevel::Info); // default
    }
}
