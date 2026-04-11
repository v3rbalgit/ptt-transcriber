/// Desired delivery mode for a transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMode {
    Paste,
    ClipboardOnly,
}

/// Request describing how transcript delivery should behave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryRequest {
    pub mode: DeliveryMode,
    pub restore_clipboard: bool,
}

impl DeliveryRequest {
    pub const fn clipboard_only() -> Self {
        Self {
            mode: DeliveryMode::ClipboardOnly,
            restore_clipboard: false,
        }
    }

    pub const fn paste(restore_clipboard: bool) -> Self {
        Self {
            mode: DeliveryMode::Paste,
            restore_clipboard,
        }
    }
}

/// The effective method used to deliver the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMethod {
    ClipboardOnly,
    ClipboardFallback,
    ClipboardPaste,
}

/// Whether the previous clipboard contents were restored after a successful
/// paste-style delivery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardRestoreStatus {
    NotRequested,
    Restored,
    Failed { message: String },
}

/// Outcome returned by the output boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryOutcome {
    pub method: DeliveryMethod,
    pub restore_status: ClipboardRestoreStatus,
}
