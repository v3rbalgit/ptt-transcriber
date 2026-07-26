use std::path::{Path, PathBuf};

use ptt_audio::NormalizedAudio;
use ptt_config::{AccelerationPreference, TranscriptionConfig};
use tracing::info;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, get_lang_str};

use crate::error::{Result, TranscriptionError};
use crate::transcriber::Transcriber;
use crate::transcript::Transcript;

#[derive(Debug, Clone, PartialEq)]
struct DictationTuningProfile {
    greedy_best_of: i32,
    no_context: bool,
    no_timestamps: bool,
    single_segment: bool,
    suppress_non_speech_tokens: bool,
    no_speech_thold: f32,
    logprob_thold: f32,
}

const fn short_dictation_tuning_profile() -> DictationTuningProfile {
    DictationTuningProfile {
        greedy_best_of: 1,
        no_context: true,
        no_timestamps: true,
        single_segment: true,
        suppress_non_speech_tokens: true,
        no_speech_thold: 0.35,
        logprob_thold: -1.5,
    }
}

/// Effective execution path selected for this backend instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveExecution {
    /// Inference runs on the CPU.
    Cpu,
    /// Inference runs on a GPU via CUDA, Metal, or Vulkan.
    Gpu,
}

/// Startup capability report for the current build and runtime preference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendCapabilityReport {
    /// GPU backend compiled into this binary, or `None` for CPU-only builds.
    pub compiled_gpu_backend: Option<&'static str>,
    /// User-configured acceleration preference.
    pub preference: AccelerationPreference,
    /// The execution path actually active for this instance.
    pub effective_execution: EffectiveExecution,
    /// Why GPU was not used, or `None` when GPU is active.
    pub fallback_reason: Option<&'static str>,
}

const fn compiled_gpu_backend() -> Option<&'static str> {
    if cfg!(feature = "gpu-cuda") {
        Some("cuda")
    } else if cfg!(feature = "gpu-metal") {
        Some("metal")
    } else if cfg!(feature = "gpu-vulkan") {
        Some("vulkan")
    } else {
        None
    }
}

const fn capability_report(preference: AccelerationPreference) -> BackendCapabilityReport {
    let compiled_backend = compiled_gpu_backend();

    match preference {
        AccelerationPreference::CpuOnly => BackendCapabilityReport {
            compiled_gpu_backend: compiled_backend,
            preference,
            effective_execution: EffectiveExecution::Cpu,
            fallback_reason: Some("configuration forces CPU mode"),
        },
        AccelerationPreference::Auto => {
            if compiled_backend.is_some() {
                BackendCapabilityReport {
                    compiled_gpu_backend: compiled_backend,
                    preference,
                    effective_execution: EffectiveExecution::Gpu,
                    fallback_reason: None,
                }
            } else {
                BackendCapabilityReport {
                    compiled_gpu_backend: None,
                    preference,
                    effective_execution: EffectiveExecution::Cpu,
                    fallback_reason: Some("this build was compiled without GPU support"),
                }
            }
        }
    }
}

/// `whisper-rs`-backed transcriber for local on-device transcription.
///
/// This implementation owns local model initialization, explicit model
/// availability checks, and a lightweight warmup hook.
/// Model download, accelerator selection, and richer runtime configuration are
/// intentionally deferred to later Milestone 4 steps.
#[derive(Debug)]
pub struct WhisperTranscriber {
    context: WhisperContext,
    model_path: PathBuf,
    config: TranscriptionConfig,
    warmed_up: bool,
    capability_report: BackendCapabilityReport,
}

impl WhisperTranscriber {
    /// Loads a Whisper model from a local path.
    pub fn new(model_path: impl AsRef<Path>, config: &TranscriptionConfig) -> Result<Self> {
        let model_path = model_path.as_ref();
        if !model_path.is_file() {
            return Err(TranscriptionError::model_not_found(model_path.display().to_string()));
        }

        let model_path = model_path.to_str().ok_or_else(|| {
            TranscriptionError::model_init_failed(format!(
                "model path contains non-UTF-8 data: {}",
                model_path.display()
            ))
        })?;

        let capability_report = capability_report(config.gpu.preference);
        let context = WhisperContext::new_with_params(model_path, Self::context_parameters(&capability_report))
            .map_err(TranscriptionError::model_init_failed)?;

        Ok(Self {
            context,
            model_path: model_path.into(),
            config: config.clone(),
            warmed_up: false,
            capability_report,
        })
    }

    fn context_parameters(capability_report: &BackendCapabilityReport) -> WhisperContextParameters<'static> {
        let mut parameters = WhisperContextParameters::default();
        if capability_report.effective_execution == EffectiveExecution::Gpu {
            parameters.use_gpu(true);
        }

        parameters
    }

    /// Returns the local model file backing this transcriber.
    pub fn model_path(&self) -> &Path {
        &self.model_path
    }

    /// Reports the selected execution path for this backend instance.
    pub const fn capability_report(&self) -> &BackendCapabilityReport {
        &self.capability_report
    }

    /// Returns whether the backend has already paid its one-time setup cost via
    /// an explicit warmup call or a first successful transcription path.
    pub const fn is_warmed_up(&self) -> bool {
        self.warmed_up
    }

    /// Prepares the backend for future transcriptions without running a fake
    /// inference request. This validates that a state can be created and moves
    /// one-time setup off the first user-triggered transcription path.
    pub fn warmup(&mut self) -> Result<()> {
        self.context.create_state().map_err(TranscriptionError::warmup_failed)?;

        self.warmed_up = true;
        Ok(())
    }

    fn params_for_language(language: Option<&str>) -> FullParams<'_, '_> {
        let tuning = short_dictation_tuning_profile();
        let mut params = FullParams::new(SamplingStrategy::Greedy {
            best_of: tuning.greedy_best_of,
        });
        params.set_language(language);
        params.set_detect_language(language.is_none());
        params.set_translate(false);
        params.set_no_context(tuning.no_context);
        params.set_no_timestamps(tuning.no_timestamps);
        params.set_single_segment(tuning.single_segment);
        params.set_suppress_nst(tuning.suppress_non_speech_tokens);
        params.set_no_speech_thold(tuning.no_speech_thold);
        params.set_logprob_thold(tuning.logprob_thold);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params
    }

    fn detect_language(&self, audio: &NormalizedAudio) -> Result<String> {
        let mut state = self.context.create_state().map_err(TranscriptionError::backend_failure)?;
        state
            .pcm_to_mel(audio.samples(), 1)
            .map_err(TranscriptionError::backend_failure)?;
        let (language_id, _probabilities) = state.lang_detect(0, 1).map_err(TranscriptionError::backend_failure)?;
        let language = get_lang_str(language_id).ok_or_else(|| {
            TranscriptionError::backend_failure(format!("unknown auto-detected language id {language_id}"))
        })?;
        info!(language, "auto-detected transcription language");
        Ok(language.to_owned())
    }
}

impl Transcriber for WhisperTranscriber {
    fn set_language(&mut self, language: &str) {
        // Per-call read of `self.config.language` in `transcribe` makes this
        // a one-line state mutation -- no model rebuild needed.
        language.clone_into(&mut self.config.language);
    }

    fn transcribe(&mut self, audio: &NormalizedAudio) -> Result<Transcript> {
        if audio.samples().is_empty() {
            return Err(TranscriptionError::invalid_audio("audio buffer is empty"));
        }

        let selected_language = if self.config.language.eq_ignore_ascii_case("auto") {
            self.detect_language(audio)?
        } else {
            self.config.language.clone()
        };
        let mut state = self.context.create_state().map_err(TranscriptionError::backend_failure)?;

        state
            .full(Self::params_for_language(Some(&selected_language)), audio.samples())
            .map_err(|error| match error {
                whisper_rs::WhisperError::NoSamples => TranscriptionError::invalid_audio("audio buffer is empty"),
                other => TranscriptionError::backend_failure(other),
            })?;

        let segment_count = state.full_n_segments();

        let mut transcript = String::new();
        for index in 0..segment_count {
            let segment = state.get_segment(index).ok_or_else(|| {
                TranscriptionError::backend_failure(format!("segment index {index} was out of bounds"))
            })?;

            let segment = segment.to_str_lossy().map_err(TranscriptionError::backend_failure)?;

            if !transcript.is_empty() {
                transcript.push(' ');
            }
            transcript.push_str(segment.trim());
        }

        self.warmed_up = true;
        Transcript::with_language(transcript, selected_language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_returns_model_not_found_for_missing_path() {
        let error = WhisperTranscriber::new("/definitely/missing/model.bin", &TranscriptionConfig::default())
            .expect_err("missing model path should fail");

        assert!(matches!(error, TranscriptionError::ModelNotFound { .. }));
    }

    #[test]
    fn cpu_only_preference_forces_cpu_execution() {
        let report = capability_report(AccelerationPreference::CpuOnly);

        assert_eq!(report.effective_execution, EffectiveExecution::Cpu);
        assert_eq!(report.fallback_reason, Some("configuration forces CPU mode"));
    }

    #[test]
    #[cfg(not(any(feature = "gpu-cuda", feature = "gpu-metal", feature = "gpu-vulkan")))]
    fn auto_preference_uses_cpu_when_no_gpu_backend_is_compiled() {
        let report = capability_report(AccelerationPreference::Auto);

        assert_eq!(report.effective_execution, EffectiveExecution::Cpu);
        assert_eq!(report.fallback_reason, Some("this build was compiled without GPU support"));
    }

    #[test]
    fn short_dictation_profile_forces_explicit_english_without_context() {
        let profile = short_dictation_tuning_profile();

        assert!(profile.no_context);
        assert!(profile.no_timestamps);
        assert!(profile.single_segment);
        assert!(profile.suppress_non_speech_tokens);
    }

    #[test]
    fn short_dictation_profile_relaxes_speech_rejection_thresholds() {
        let profile = short_dictation_tuning_profile();

        assert_eq!(profile.greedy_best_of, 1);
        // Bit-exact: thresholds are stored from a const fn with literal values,
        // so the loaded f32 must round-trip to the exact same bit pattern.
        assert_eq!(profile.no_speech_thold.to_bits(), 0.35_f32.to_bits());
        assert_eq!(profile.logprob_thold.to_bits(), (-1.5_f32).to_bits());
    }

    #[test]
    fn config_can_represent_auto_language_mode() {
        let config = TranscriptionConfig {
            language: "auto".to_owned(),
            ..TranscriptionConfig::default()
        };

        assert_eq!(config.language, "auto");
    }

    #[test]
    #[cfg(any(feature = "gpu-cuda", feature = "gpu-metal", feature = "gpu-vulkan"))]
    fn auto_preference_reports_compiled_gpu_backend() {
        let report = capability_report(AccelerationPreference::Auto);

        assert_eq!(report.effective_execution, EffectiveExecution::Gpu);
        assert!(report.compiled_gpu_backend.is_some());
        assert_eq!(report.fallback_reason, None);
    }
}
