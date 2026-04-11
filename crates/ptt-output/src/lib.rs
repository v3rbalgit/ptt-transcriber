//! Pure output delivery boundary for `ptt-transcriber`.
//!
//! This crate models transcript delivery without depending on any concrete
//! platform typing or clipboard implementation yet.

mod delivery;
mod error;
pub mod platforms;
mod sink;

pub use crate::delivery::{ClipboardRestoreStatus, DeliveryMethod, DeliveryMode, DeliveryOutcome, DeliveryRequest};
pub use crate::error::{ClipboardFailure, OutputError, PasteFailure, Result};
pub use crate::sink::{ClipboardPastingSink, ClipboardPort, OutputSink, PastePort};
