//! Configuration schema and loading helpers for `ptt-transcriber`.
//!
//! This crate stays deliberately small in the first slice so the rest of the
//! daemon can depend on a stable config shape before any platform integration
//! exists.

mod config;
mod defaults;
mod error;
mod load;
mod logging;
mod save;

pub use crate::config::{
    AccelerationPreference, AppConfig, AudioConfig, GpuConfig, HotkeyConfig, OutputConfig, OutputMode,
    TranscriptionConfig,
};
pub use crate::defaults::{default_config_path, default_log_directory};
pub use crate::error::{ConfigLoadError, ConfigSaveError, ConfigValidationError};
pub use crate::load::{load_from_path, load_from_str, load_or_default};
pub use crate::logging::{LogLevel, LoggingConfig, LoggingMode};
pub use crate::save::{save_to_default, save_to_path};
