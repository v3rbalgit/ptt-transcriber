//! Pure push-to-talk domain logic.
//!
//! This crate intentionally avoids platform and I/O concerns so the daemon's
//! core behavior can be verified before real hotkey or audio integration.

mod machine;
mod state;

pub use crate::machine::{PttAction, PttEvent, Transition, transition};
pub use crate::state::PttState;
