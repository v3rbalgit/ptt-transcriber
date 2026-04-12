/// Desired delivery mode for a transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMode {
    /// Attempt native text injection; fall back to clipboard if injection fails.
    InjectWithFallback,
    /// Require native text injection; fail if the injector returns an error.
    Inject,
    ClipboardOnly,
}

/// The effective method used to deliver the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMethod {
    ClipboardOnly,
    TextInjection,
}
