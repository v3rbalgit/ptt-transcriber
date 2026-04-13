use std::str::FromStr;
use std::time::Duration;

use crossbeam_channel::RecvTimeoutError;
use global_hotkey::hotkey::{HotKey, HotKeyParseError};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use ptt_core::PttEvent;
use thiserror::Error;

/// Hotkey boundary used by the app bootstrap before the daemon loop exists.
pub trait HotkeyAdapter {
    fn next_event_timeout(&mut self, timeout: Duration) -> Result<Option<PttEvent>, HotkeyError>;
}

/// Startup and event-listening failures from the real hotkey layer.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HotkeyError {
    #[error("invalid hotkey shortcut '{shortcut}': {message}")]
    InvalidShortcut { shortcut: String, message: String },
    #[error("hotkey session unavailable: {message}")]
    #[cfg(any(test, target_os = "linux"))]
    SessionUnavailable { message: String },
    #[error("failed to register hotkey '{shortcut}': {message}")]
    RegistrationFailed { shortcut: String, message: String },
    #[error("failed to listen for hotkey events: {message}")]
    ListenFailed { message: String },
}

/// Linux X11 global hotkey adapter backed by the `global-hotkey` crate.
#[cfg(target_os = "linux")]
pub struct LinuxGlobalHotkeyAdapter {
    manager: GlobalHotKeyManager,
    hotkey: HotKey,
    hotkey_id: u32,
}

#[cfg(target_os = "linux")]
impl LinuxGlobalHotkeyAdapter {
    pub fn new(shortcut: &str) -> Result<Self, HotkeyError> {
        ensure_x11_session()?;
        let hotkey = parse_hotkey(shortcut)?;
        let manager = GlobalHotKeyManager::new().map_err(|error| HotkeyError::registration(shortcut, error))?;

        manager
            .register(hotkey)
            .map_err(|error| HotkeyError::registration(shortcut, error))?;

        Ok(Self {
            manager,
            hotkey,
            hotkey_id: hotkey.id(),
        })
    }
}

#[cfg(target_os = "linux")]
impl HotkeyAdapter for LinuxGlobalHotkeyAdapter {
    fn next_event_timeout(&mut self, timeout: Duration) -> Result<Option<PttEvent>, HotkeyError> {
        loop {
            match GlobalHotKeyEvent::receiver().recv_timeout(timeout) {
                Ok(event) => {
                    if let Some(ptt_event) = map_hotkey_event(self.hotkey_id, event.id, event.state) {
                        return Ok(Some(ptt_event));
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(error) => return Err(HotkeyError::listen(error)),
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for LinuxGlobalHotkeyAdapter {
    fn drop(&mut self) {
        let _ = self.manager.unregister(self.hotkey);
    }
}

/// macOS global hotkey adapter backed by the `global-hotkey` crate.
///
/// `GlobalHotKeyManager::new()` must be called on the main thread on macOS
/// because the underlying Carbon Events API is not thread-safe.
#[cfg(target_os = "macos")]
pub struct MacosGlobalHotkeyAdapter {
    manager: GlobalHotKeyManager,
    hotkey: HotKey,
    hotkey_id: u32,
}

#[cfg(target_os = "macos")]
impl MacosGlobalHotkeyAdapter {
    pub fn new(shortcut: &str) -> Result<Self, HotkeyError> {
        let hotkey = parse_hotkey(shortcut)?;
        let manager = GlobalHotKeyManager::new().map_err(|error| HotkeyError::registration(shortcut, error))?;

        manager
            .register(hotkey)
            .map_err(|error| HotkeyError::registration(shortcut, error))?;

        Ok(Self {
            manager,
            hotkey,
            hotkey_id: hotkey.id(),
        })
    }
}

#[cfg(target_os = "macos")]
impl HotkeyAdapter for MacosGlobalHotkeyAdapter {
    fn next_event_timeout(&mut self, timeout: Duration) -> Result<Option<PttEvent>, HotkeyError> {
        loop {
            match GlobalHotKeyEvent::receiver().recv_timeout(timeout) {
                Ok(event) => {
                    if let Some(ptt_event) = map_hotkey_event(self.hotkey_id, event.id, event.state) {
                        return Ok(Some(ptt_event));
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(error) => return Err(HotkeyError::listen(error)),
            }
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for MacosGlobalHotkeyAdapter {
    fn drop(&mut self) {
        let _ = self.manager.unregister(self.hotkey);
    }
}

/// Windows global hotkey adapter backed by the `global-hotkey` crate.
///
/// `global-hotkey` internally manages the Win32 message pump thread required
/// for `RegisterHotKey`, so this adapter can be constructed from any thread.
#[cfg(target_os = "windows")]
pub struct WindowsGlobalHotkeyAdapter {
    manager: GlobalHotKeyManager,
    hotkey: HotKey,
    hotkey_id: u32,
}

#[cfg(target_os = "windows")]
impl WindowsGlobalHotkeyAdapter {
    pub fn new(shortcut: &str) -> Result<Self, HotkeyError> {
        let hotkey = parse_hotkey(shortcut)?;
        let manager = GlobalHotKeyManager::new().map_err(|error| HotkeyError::registration(shortcut, error))?;

        manager
            .register(hotkey)
            .map_err(|error| HotkeyError::registration(shortcut, error))?;

        Ok(Self {
            manager,
            hotkey,
            hotkey_id: hotkey.id(),
        })
    }
}

#[cfg(target_os = "windows")]
impl HotkeyAdapter for WindowsGlobalHotkeyAdapter {
    fn next_event_timeout(&mut self, timeout: Duration) -> Result<Option<PttEvent>, HotkeyError> {
        loop {
            match GlobalHotKeyEvent::receiver().recv_timeout(timeout) {
                Ok(event) => {
                    if let Some(ptt_event) = map_hotkey_event(self.hotkey_id, event.id, event.state) {
                        return Ok(Some(ptt_event));
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(error) => return Err(HotkeyError::listen(error)),
            }
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for WindowsGlobalHotkeyAdapter {
    fn drop(&mut self) {
        let _ = self.manager.unregister(self.hotkey);
    }
}

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
fn parse_hotkey(shortcut: &str) -> Result<HotKey, HotkeyError> {
    HotKey::from_str(shortcut).map_err(|error| HotkeyError::invalid_shortcut(shortcut, error))
}

impl HotkeyError {
    fn invalid_shortcut(shortcut: &str, error: HotKeyParseError) -> Self {
        Self::InvalidShortcut {
            shortcut: shortcut.to_owned(),
            message: error.to_string(),
        }
    }

    fn registration(shortcut: &str, error: impl ToString) -> Self {
        Self::RegistrationFailed {
            shortcut: shortcut.to_owned(),
            message: error.to_string(),
        }
    }

    fn listen(error: impl ToString) -> Self {
        Self::ListenFailed {
            message: error.to_string(),
        }
    }
}

#[cfg(any(test, target_os = "linux"))]
fn ensure_x11_session() -> Result<(), HotkeyError> {
    if std::env::var_os("DISPLAY").is_some() {
        return Ok(());
    }

    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Err(HotkeyError::SessionUnavailable {
            message: "DISPLAY is unset while WAYLAND_DISPLAY is present; Linux hotkey adapter currently requires X11"
                .to_owned(),
        });
    }

    Err(HotkeyError::SessionUnavailable {
        message: "DISPLAY is unset".to_owned(),
    })
}

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
fn map_hotkey_event(expected_id: u32, event_id: u32, state: HotKeyState) -> Option<PttEvent> {
    if event_id != expected_id {
        return None;
    }

    match state {
        HotKeyState::Pressed => Some(PttEvent::HotkeyPressed),
        HotKeyState::Released => Some(PttEvent::HotkeyReleased),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_shortcut_returns_typed_error() {
        let error = parse_hotkey("not-a-real-shortcut").expect_err("invalid shortcut should fail");

        assert!(matches!(error, HotkeyError::InvalidShortcut { .. }));
    }

    #[test]
    fn missing_display_is_reported_as_session_unavailable() {
        let original_display = std::env::var_os("DISPLAY");
        let original_wayland = std::env::var_os("WAYLAND_DISPLAY");

        unsafe {
            std::env::remove_var("DISPLAY");
            std::env::remove_var("WAYLAND_DISPLAY");
        }

        let error = ensure_x11_session().expect_err("missing display should fail");

        assert!(matches!(error, HotkeyError::SessionUnavailable { .. }));

        unsafe {
            match original_display {
                Some(value) => std::env::set_var("DISPLAY", value),
                None => std::env::remove_var("DISPLAY"),
            }
            match original_wayland {
                Some(value) => std::env::set_var("WAYLAND_DISPLAY", value),
                None => std::env::remove_var("WAYLAND_DISPLAY"),
            }
        }
    }

    #[test]
    fn foreign_hotkey_events_are_ignored() {
        assert_eq!(map_hotkey_event(7, 11, HotKeyState::Pressed), None);
        assert_eq!(map_hotkey_event(7, 11, HotKeyState::Released), None);
    }

    #[test]
    fn matching_hotkey_press_maps_to_domain_press() {
        assert_eq!(map_hotkey_event(7, 7, HotKeyState::Pressed), Some(PttEvent::HotkeyPressed));
    }

    #[test]
    fn matching_hotkey_release_maps_to_domain_release() {
        assert_eq!(map_hotkey_event(7, 7, HotKeyState::Released), Some(PttEvent::HotkeyReleased));
    }
}
