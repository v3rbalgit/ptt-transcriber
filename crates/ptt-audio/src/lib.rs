//! Pure audio boundary types for `ptt-transcriber`.
//!
//! This crate defines the recording-session lifecycle and the normalization
//! contract plus the settled CPAL recording adapter used by the app today.

mod capture;
mod cpal_recorder;
mod error;
mod format;
mod normalize;
mod session;

pub use crate::capture::{CapturedAudio, CapturedChunk};
pub use crate::cpal_recorder::CpalRecorder;
pub use crate::error::{AudioDataError, CpalRecorderError, NormalizationError, RecordingSessionError};
pub use crate::format::{AudioFormat, NORMALIZED_CHANNELS, NORMALIZED_SAMPLE_RATE_HZ};
pub use crate::normalize::{NormalizedAudio, normalize};
pub use crate::session::RecordingSession;
