/// Desired delivery mode for a transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMode {
    /// Attempt native text injection; fall back to clipboard if injection fails.
    InjectWithFallback,
    /// Require native text injection; fail if the injector returns an error.
    /// Not reachable from user config today (config `Inject` maps to
    /// `InjectWithFallback`). Reserved for a future strict mode.
    Inject,
    /// Write to the clipboard only; do not attempt injection.
    ClipboardOnly,
}

/// The effective method used to deliver the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMethod {
    /// The transcript was written to the clipboard.
    ClipboardOnly,
    /// The transcript was injected via native keystroke simulation.
    TextInjection,
}
