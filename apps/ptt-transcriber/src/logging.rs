//! Structured logging initialization.
//!
//! Supports three modes: console-only (stderr), dual (stderr + daily-rotating
//! file), and off. The file appender uses `tracing-appender` with non-blocking
//! writes; the returned `LoggingGuard` must be held for the process lifetime
//! to ensure buffered log lines are flushed on shutdown.

use std::fs;
use std::path::{Path, PathBuf};

use ptt_config::{LoggingConfig, LoggingMode};
use thiserror::Error;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, InitError as RollingInitError, Rotation};
use tracing_subscriber::fmt;
use tracing_subscriber::util::TryInitError;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

const MAX_LOG_FILES: usize = 7;

#[derive(Debug, Error)]
pub enum LoggingInitError {
    #[error("dual logging mode requires a resolvable file target")]
    NoFileTarget,
    #[error("log file path must include a filename: {path}")]
    MissingFileName { path: PathBuf },
    #[error("failed to create log directory at {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to build rolling log appender in {path}: {source}")]
    BuildFileAppender {
        path: PathBuf,
        #[source]
        source: RollingInitError,
    },
    #[error("failed to install global tracing subscriber: {source}")]
    InstallSubscriber {
        #[source]
        source: TryInitError,
    },
}

/// Keeps the non-blocking file writer alive for the full process lifetime.
/// Dropping this guard flushes and closes the log file. Stored in Tauri's
/// managed state so it lives as long as the app.
#[derive(Default)]
pub struct LoggingGuard {
    _file_guard: Option<WorkerGuard>,
}

impl LoggingGuard {
    const fn file(file_guard: WorkerGuard) -> Self {
        Self {
            _file_guard: Some(file_guard),
        }
    }
}

#[derive(Debug)]
struct FileLogTarget {
    directory: PathBuf,
    prefix: String,
    suffix: String,
}

pub fn init_logging(config: &LoggingConfig) -> Result<LoggingGuard, LoggingInitError> {
    match config.mode {
        LoggingMode::Off => Ok(LoggingGuard::default()),
        LoggingMode::Console => init_console_logging(config),
        LoggingMode::Dual => init_dual_logging(config),
    }
}

fn init_console_logging(config: &LoggingConfig) -> Result<LoggingGuard, LoggingInitError> {
    tracing_subscriber::registry()
        .with(env_filter(config))
        .with(fmt::layer().with_writer(std::io::stderr).with_target(false))
        .try_init()
        .map_err(|source| LoggingInitError::InstallSubscriber { source })?;

    Ok(LoggingGuard::default())
}

fn init_dual_logging(config: &LoggingConfig) -> Result<LoggingGuard, LoggingInitError> {
    let target = resolve_file_target(config)?;
    fs::create_dir_all(&target.directory).map_err(|source| LoggingInitError::CreateDirectory {
        path: target.directory.clone(),
        source,
    })?;

    let file_appender = Builder::new()
        .rotation(Rotation::DAILY)
        .max_log_files(MAX_LOG_FILES)
        .filename_prefix(&target.prefix)
        .filename_suffix(&target.suffix)
        .build(&target.directory)
        .map_err(|source| LoggingInitError::BuildFileAppender {
            path: target.directory.clone(),
            source,
        })?;
    let (file_writer, file_guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(env_filter(config))
        .with(fmt::layer().with_writer(std::io::stderr).with_target(false))
        .with(fmt::layer().with_writer(file_writer).with_ansi(false).with_target(true))
        .try_init()
        .map_err(|source| LoggingInitError::InstallSubscriber { source })?;

    Ok(LoggingGuard::file(file_guard))
}

fn env_filter(config: &LoggingConfig) -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(config.level.to_string()))
}

fn resolve_file_target(config: &LoggingConfig) -> Result<FileLogTarget, LoggingInitError> {
    let Some(path) = config.resolved_log_path() else {
        return Err(LoggingInitError::NoFileTarget);
    };
    file_target_from_path(&path)
}

fn file_target_from_path(path: &Path) -> Result<FileLogTarget, LoggingInitError> {
    let file_name = path.file_name().ok_or_else(|| LoggingInitError::MissingFileName {
        path: path.to_path_buf(),
    })?;
    let directory = path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
    let prefix = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .ok_or_else(|| LoggingInitError::MissingFileName {
            path: path.to_path_buf(),
        })?
        .to_owned();
    let suffix = Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| !extension.is_empty())
        .unwrap_or("log")
        .to_owned();

    Ok(FileLogTarget {
        directory,
        prefix,
        suffix,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ptt_config::LogLevel;

    #[test]
    fn file_target_uses_file_stem_and_extension() {
        let target =
            file_target_from_path(Path::new("/tmp/ptt-transcriber.log")).expect("log file path should resolve");

        assert_eq!(target.directory, PathBuf::from("/tmp"));
        assert_eq!(target.prefix, "ptt-transcriber");
        assert_eq!(target.suffix, "log");
    }

    #[test]
    fn file_target_defaults_extension_when_missing() {
        let target =
            file_target_from_path(Path::new("/tmp/ptt-transcriber")).expect("extensionless path should resolve");

        assert_eq!(target.directory, PathBuf::from("/tmp"));
        assert_eq!(target.prefix, "ptt-transcriber");
        assert_eq!(target.suffix, "log");
    }

    #[test]
    fn file_target_rejects_missing_filename() {
        let error = file_target_from_path(Path::new("/")).expect_err("root path should not resolve to a log filename");

        assert!(matches!(error, LoggingInitError::MissingFileName { .. }));
    }

    #[test]
    fn dual_mode_uses_resolved_config_path() {
        let config = LoggingConfig {
            mode: LoggingMode::Dual,
            level: LogLevel::Info,
            file_path: Some(PathBuf::from("/var/tmp/ptt.log")),
        };

        let target = resolve_file_target(&config).expect("dual mode should resolve target");
        assert_eq!(target.directory, PathBuf::from("/var/tmp"));
        assert_eq!(target.prefix, "ptt");
        assert_eq!(target.suffix, "log");
    }
}
