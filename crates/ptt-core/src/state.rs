/// Minimal daemon state for the first implementation slice.
///
/// Only the hold-to-record loop is modeled here. More detailed states like
/// transcription and delivery can be introduced later without changing the
/// contract for the basic press/release behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PttState {
    #[default]
    Idle,
    Recording,
}
