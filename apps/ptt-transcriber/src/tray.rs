//! System tray status presentation.
//!
//! Maps the daemon's internal state to user-visible tray labels, tooltips,
//! and icons. This module owns no state itself -- it is a pure mapping from
//! `ShellStatus` to presentation values consumed by the Tauri tray shell.

use tauri::image::Image;

/// Current state of the daemon as presented in the system tray.
///
/// Each variant carries a status label (shown in the tray menu), a tooltip
/// (shown on hover), and a distinct icon so the user can tell at a glance
/// whether the app is idle, actively recording, or needs attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellStatus {
    Initializing,
    Ready,
    Recording,
    Processing,
    Error,
}

impl ShellStatus {
    pub const fn status_label(self) -> &'static str {
        match self {
            Self::Initializing => "Status: initializing",
            Self::Ready => "Status: waiting for hotkey",
            Self::Recording => "Status: recording…",
            Self::Processing => "Status: transcribing…",
            Self::Error => "Status: last cycle failed",
        }
    }

    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::Initializing => "ptt-transcriber: initializing",
            Self::Ready => "ptt-transcriber: ready",
            Self::Recording => "ptt-transcriber: recording",
            Self::Processing => "ptt-transcriber: transcribing",
            Self::Error => "ptt-transcriber: attention needed",
        }
    }

    pub fn icon(self) -> tauri::Result<Image<'static>> {
        let bytes = match self {
            Self::Initializing => include_bytes!("../icons/tray-initializing.png").as_slice(),
            Self::Ready => include_bytes!("../icons/tray-ready.png").as_slice(),
            Self::Recording => include_bytes!("../icons/tray-recording.png").as_slice(),
            Self::Processing => include_bytes!("../icons/tray-processing.png").as_slice(),
            Self::Error => include_bytes!("../icons/tray-error.png").as_slice(),
        };

        Image::from_bytes(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::ShellStatus;

    #[test]
    fn ready_state_uses_waiting_language() {
        assert_eq!(ShellStatus::Ready.status_label(), "Status: waiting for hotkey");
        assert_eq!(ShellStatus::Ready.tooltip(), "ptt-transcriber: ready");
    }

    #[test]
    fn recording_and_processing_states_are_distinct() {
        assert_eq!(ShellStatus::Recording.status_label(), "Status: recording…");
        assert_eq!(ShellStatus::Processing.status_label(), "Status: transcribing…");
    }

    #[test]
    fn error_state_stays_short_and_actionable() {
        assert_eq!(ShellStatus::Error.status_label(), "Status: last cycle failed");
        assert_eq!(ShellStatus::Error.tooltip(), "ptt-transcriber: attention needed");
    }
}
