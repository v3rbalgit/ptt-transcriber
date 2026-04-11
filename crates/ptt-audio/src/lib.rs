//! Pure audio boundary types for `ptt-transcriber`.
//!
//! This crate defines the recording-session lifecycle and the normalization
//! contract without committing to any concrete device or DSP backend yet.

mod capture;
mod error;
mod format;
mod normalize;
mod session;

pub use crate::capture::{CapturedAudio, CapturedChunk};
pub use crate::error::{AudioDataError, NormalizationError, RecordingSessionError};
pub use crate::format::{AudioFormat, NORMALIZED_CHANNELS, NORMALIZED_SAMPLE_RATE_HZ};
pub use crate::normalize::{normalize, NormalizedAudio};
pub use crate::session::RecordingSession;
