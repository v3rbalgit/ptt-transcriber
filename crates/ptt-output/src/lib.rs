//! Transcript output delivery boundary for `ptt-transcriber`.
//!
//! The crate is organized in two layers:
//!
//! - **Abstract layer** (`OutputSink`, `ClipboardPort`, `TextInjector`): pure
//!   traits and the `DirectInjectorSink` combinator that wires them together.
//!   No OS APIs here -- fully testable with fakes.
//! - **Platform layer** (`platforms`): concrete adapters (arboard, enigo) for
//!   Linux/macOS/Windows, kept behind `#[cfg(target_os)]` gates.
//!
//! Callers compose a `DirectInjectorSink` from a platform clipboard adapter
//! and a platform text injector, then pass it around as `dyn OutputSink`.

mod delivery;
mod error;
pub mod platforms;
mod sink;

pub use crate::delivery::{DeliveryMethod, DeliveryMode};
pub use crate::error::{ClipboardFailure, OutputError, Result, TextInjectionFailure};
pub use crate::sink::{ClipboardPort, DirectInjectorSink, OutputSink, TextInjector};
