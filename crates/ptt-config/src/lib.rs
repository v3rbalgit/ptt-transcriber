//! Configuration schema and loading helpers for `ptt-transcriber`.
//!
//! This crate stays deliberately small in the first slice so the rest of the
//! daemon can depend on a stable config shape before any platform integration
//! exists.

mod config;
mod defaults;
mod error;
mod load;

pub use crate::config::{
    AccelerationPreference, AppConfig, AudioConfig, GpuConfig, HotkeyConfig, OutputConfig,
    OutputMode, TranscriptionBackend, TranscriptionConfig,
};
pub use crate::error::{ConfigLoadError, ConfigValidationError};
pub use crate::load::{load_from_path, load_from_str};
