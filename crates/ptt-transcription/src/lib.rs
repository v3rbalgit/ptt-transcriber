//! Pure transcription boundary for `ptt-transcriber`.
//!
//! This crate is intentionally narrow: it owns the [`Transcriber`] trait that
//! the daemon depends on, the single validated value type ([`Transcript`]), the
//! settled [`WhisperTranscriber`] backend, and all model-lifecycle plumbing
//! ([`WhisperModelManager`], [`ModelPreset`], [`resolve_transcription_config`]).
//!
//! The split between this crate and the daemon binary keeps the transcription
//! contract free of daemon-specific concerns (hotkey handling, audio capture,
//! text injection), which makes it straightforward to test the inference path
//! without spinning up the full application.
//!
//! ## Typical call flow
//!
//! 1. Call [`resolve_transcription_config`] to apply auto model-selection and
//!    get a [`ModelSelectionReport`] for logging.
//! 2. Call [`WhisperModelManager::probe`] to check local readiness; if the
//!    model is [`ModelReadiness::Missing`] or [`ModelReadiness::Corrupted`],
//!    call [`WhisperModelManager::ensure_downloaded`] to fetch and verify it.
//! 3. Construct [`WhisperTranscriber`] and call [`WhisperTranscriber::warmup`]
//!    to pay the one-time setup cost before the first user-triggered request.
//! 4. Pass [`NormalizedAudio`](ptt_audio::NormalizedAudio) to
//!    [`Transcriber::transcribe`] and handle the [`TranscriptionError`] result.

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
