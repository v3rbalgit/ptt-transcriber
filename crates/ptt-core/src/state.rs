/// Minimal daemon state for the push-to-talk core loop.
///
/// The app's richer runtime phases (transcription, delivery, shutdown) live in
/// the outer orchestration layer; this crate intentionally models only the
/// press/release state that must stay pure and deterministic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PttState {
    #[default]
    Idle,
    Recording,
}
