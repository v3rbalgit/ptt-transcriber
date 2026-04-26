//! Platform-specific output adapters.
//!
//! Shared abstractions (`EnigoTextInjector`, `LazyEnigoTextInjector`,
//! `LazyClipboardAdapter`) live in the private `shared` module. Each platform
//! module provides only the genuinely OS-specific pieces: clipboard write
//! behavior and enigo settings.

mod shared;

pub use shared::{EnigoTextInjector, LazyEnigoTextInjector};

/// Linux X11 clipboard and text injection adapters.
#[cfg(target_os = "linux")]
pub mod linux;

/// macOS clipboard and text injection adapters.
#[cfg(target_os = "macos")]
pub mod macos;

/// Windows clipboard and text injection adapters.
#[cfg(target_os = "windows")]
pub mod windows;
