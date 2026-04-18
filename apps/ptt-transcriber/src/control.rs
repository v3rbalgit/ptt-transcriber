//! Control messages sent from the settings command to the daemon thread.
//!
//! A `crossbeam_channel` carries `DaemonControl` values from the Tauri IPC
//! handler (off-main thread) to the daemon (also off-main, blocking). The
//! daemon drains the channel between hotkey cycles and applies each message
//! to the orchestrator -- this is the "live-apply" path that lets a subset
//! of config changes take effect without restarting the process.

use ptt_output::DeliveryMode;

/// One live-applicable config update.
///
/// Variants are intentionally narrow: each one corresponds to a single field
/// in `SettingsViewModel` that the orchestrator can mutate without rebuilding
/// any heavy resource (model, hotkey registration, audio device).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaemonControl {
    /// Switch the active output delivery mode (Inject vs ClipboardOnly).
    UpdateOutputMode(DeliveryMode),
    /// Switch the language passed to the transcriber on subsequent calls.
    UpdateLanguage(String),
}
