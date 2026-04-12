/// Desired delivery mode for a transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMode {
    Inject,
    ClipboardOnly,
}

/// The effective method used to deliver the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMethod {
    ClipboardOnly,
    TextInjection,
}
