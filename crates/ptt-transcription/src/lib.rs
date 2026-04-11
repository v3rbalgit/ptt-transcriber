//! Pure transcription boundary for `ptt-transcriber`.
//!
//! This crate defines the narrow transcription contract used by the daemon
//! before any concrete backend integration is introduced.

mod error;
mod transcriber;
mod transcript;

#[cfg(feature = "whisper-backend")]
mod model_manager;
#[cfg(feature = "whisper-backend")]
mod whisper;

pub use crate::error::{Result, TranscriptRejection, TranscriptionError};
pub use crate::transcriber::Transcriber;
pub use crate::transcript::Transcript;

#[cfg(feature = "whisper-backend")]
pub use crate::model_manager::{ModelReadiness, WhisperModelManager};
#[cfg(feature = "whisper-backend")]
pub use crate::whisper::{BackendCapabilityReport, EffectiveExecution, WhisperTranscriber};
