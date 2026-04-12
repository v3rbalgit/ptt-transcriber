//! Pure push-to-talk domain logic.
//!
//! This crate intentionally avoids platform and I/O concerns so the daemon's
//! core behavior stays testable even as the real hotkey, audio, and output
//! adapters evolve around it.

mod machine;
mod state;

pub use crate::machine::{PttAction, PttEvent, Transition, transition};
pub use crate::state::PttState;
