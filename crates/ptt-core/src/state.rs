/// Minimal daemon state for the push-to-talk core loop.
///
/// The app's richer runtime phases (transcription, delivery, shutdown) live in
/// the outer orchestration layer; this crate intentionally models only the
/// press/release state that must stay pure and deterministic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PttState {
    /// No hotkey is held; the recorder is not active. This is the initial state
    /// and the state the machine returns to after every completed recording.
    #[default]
    Idle,
    /// A hotkey press is in progress and audio capture has been requested.
    /// The machine stays here until the hotkey is released.
    Recording,
}
