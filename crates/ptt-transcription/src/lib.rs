//! Pure transcription boundary for `ptt-transcriber`.
//!
//! This crate defines the transcription contract used by the daemon alongside
//! the settled Whisper backend and model-management support.

mod error;
mod model_manager;
mod model_selection;
mod transcriber;
mod transcript;
mod whisper;

pub use crate::error::{Result, TranscriptRejection, TranscriptionError};
pub use crate::model_manager::{ModelReadiness, WhisperModelManager};
pub use crate::model_selection::{
    ModelPreset, ModelSelectionReport, detect_gpu_available, detect_system_ram_gb, resolve_transcription_config,
    select_model_preset,
};
pub use crate::transcriber::Transcriber;
pub use crate::transcript::Transcript;
pub use crate::whisper::{BackendCapabilityReport, EffectiveExecution, WhisperTranscriber};
