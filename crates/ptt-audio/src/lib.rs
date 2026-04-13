//! Audio capture and normalization for `ptt-transcriber`.
//!
//! The crate is structured around a one-way pipeline:
//!
//! 1. A [`CpalRecorder`] streams chunks from the default OS input device into a
//!    [`RecordingSession`], maintaining a rolling pre-roll buffer so audio that
//!    arrived just before the hotkey press is not lost.
//! 2. The session assembles [`CapturedChunk`]s into a single [`CapturedAudio`]
//!    value once the hotkey is released.
//! 3. [`normalize`] validates the raw capture and resamples it to the 16 kHz
//!    mono PCM format expected by every downstream transcription adapter,
//!    yielding a [`NormalizedAudio`] ready for handoff.
//!
//! All public types carry their own validation so invalid states cannot be
//! constructed and silently passed forward.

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
