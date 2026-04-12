//! Pure output delivery boundary for `ptt-transcriber`.
//!
//! This crate models transcript delivery without depending on any concrete
//! platform typing or clipboard implementation yet.

mod delivery;
mod error;
pub mod platforms;
mod sink;

pub use crate::delivery::{DeliveryMethod, DeliveryMode};
pub use crate::error::{ClipboardFailure, OutputError, Result, TextInjectionFailure};
pub use crate::sink::{ClipboardPort, DirectInjectorSink, OutputSink, TextInjector};
