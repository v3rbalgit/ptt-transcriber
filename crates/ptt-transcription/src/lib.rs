//! Pure transcription boundary for `ptt-transcriber`.
//!
//! This crate defines the narrow transcription contract used by the daemon
//! before any concrete backend integration is introduced.

mod error;
mod transcript;
mod transcriber;

#[cfg(feature = "whisper-backend")]
mod whisper;

pub use crate::error::{Result, TranscriptionError, TranscriptRejection};
pub use crate::transcript::Transcript;
pub use crate::transcriber::Transcriber;

#[cfg(feature = "whisper-backend")]
pub use crate::whisper::WhisperTranscriber;
