//! Pure transcription boundary for `ptt-transcriber`.
//!
//! This crate defines the transcription contract used by the daemon alongside
//! the settled Whisper backend and model-management support.

mod error;
mod model_manager;
mod transcriber;
mod transcript;
mod whisper;

pub use crate::error::{Result, TranscriptRejection, TranscriptionError};
pub use crate::model_manager::{ModelReadiness, WhisperModelManager};
pub use crate::transcriber::Transcriber;
pub use crate::transcript::Transcript;
pub use crate::whisper::{BackendCapabilityReport, EffectiveExecution, WhisperTranscriber};
