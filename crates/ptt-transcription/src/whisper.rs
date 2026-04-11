use std::path::{Path, PathBuf};

use ptt_audio::NormalizedAudio;
use ptt_config::AccelerationPreference;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::error::{Result, TranscriptionError};
use crate::transcriber::Transcriber;
use crate::transcript::Transcript;

/// Effective execution path selected for this backend instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveExecution {
    Cpu,
    Gpu,
}

/// Startup capability report for the current build and runtime preference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendCapabilityReport {
    pub compiled_gpu_backend: Option<&'static str>,
    pub preference: AccelerationPreference,
    pub effective_execution: EffectiveExecution,
    pub fallback_reason: Option<&'static str>,
}

fn compiled_gpu_backend() -> Option<&'static str> {
    #[cfg(feature = "gpu-cuda")]
    {
        return Some("cuda");
    }

    #[cfg(all(not(feature = "gpu-cuda"), feature = "gpu-metal"))]
    {
        return Some("metal");
    }

    #[cfg(all(
        not(feature = "gpu-cuda"),
        not(feature = "gpu-metal"),
        feature = "gpu-vulkan"
    ))]
    {
        return Some("vulkan");
    }

    None
}

fn capability_report(preference: AccelerationPreference) -> BackendCapabilityReport {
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
    warmed_up: bool,
    capability_report: BackendCapabilityReport,
}

impl WhisperTranscriber {
    /// Loads a Whisper model from a local path.
    pub fn new(model_path: impl AsRef<Path>, preference: AccelerationPreference) -> Result<Self> {
        let model_path = model_path.as_ref();
        if !model_path.is_file() {
            return Err(TranscriptionError::ModelNotFound {
                path: model_path.display().to_string(),
            });
        }

        let model_path =
            model_path
                .to_str()
                .ok_or_else(|| TranscriptionError::ModelInitFailed {
                    message: format!(
                        "model path contains non-UTF-8 data: {}",
                        model_path.display()
                    ),
                })?;

        let capability_report = capability_report(preference);
        let context = WhisperContext::new_with_params(
            model_path,
            Self::context_parameters(&capability_report),
        )
        .map_err(|error| TranscriptionError::ModelInitFailed {
            message: error.to_string(),
        })?;

        Ok(Self {
            context,
            model_path: model_path.into(),
            warmed_up: false,
            capability_report,
        })
    }

    fn context_parameters(
        capability_report: &BackendCapabilityReport,
    ) -> WhisperContextParameters<'static> {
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
    pub fn capability_report(&self) -> &BackendCapabilityReport {
        &self.capability_report
    }

    /// Returns whether the backend has already paid its one-time setup cost via
    /// an explicit warmup call or a first successful transcription path.
    pub fn is_warmed_up(&self) -> bool {
        self.warmed_up
    }

    /// Prepares the backend for future transcriptions without running a fake
    /// inference request. This validates that a state can be created and moves
    /// one-time setup off the first user-triggered transcription path.
    pub fn warmup(&mut self) -> Result<()> {
        self.context
            .create_state()
            .map_err(|error| TranscriptionError::WarmupFailed {
                message: error.to_string(),
            })?;

        self.warmed_up = true;
        Ok(())
    }

    fn default_params() -> FullParams<'static, 'static> {
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&mut self, audio: &NormalizedAudio) -> Result<Transcript> {
        if audio.samples().is_empty() {
            return Err(TranscriptionError::InvalidAudio {
                message: "audio buffer is empty".to_owned(),
            });
        }

        let mut state =
            self.context
                .create_state()
                .map_err(|error| TranscriptionError::BackendFailure {
                    message: error.to_string(),
                })?;

        state
            .full(Self::default_params(), audio.samples())
            .map_err(|error| match error {
                whisper_rs::WhisperError::NoSamples => TranscriptionError::InvalidAudio {
                    message: "audio buffer is empty".to_owned(),
                },
                other => TranscriptionError::BackendFailure {
                    message: other.to_string(),
                },
            })?;

        let segment_count = state.full_n_segments();

        let mut transcript = String::new();
        for index in 0..segment_count {
            let segment =
                state
                    .get_segment(index)
                    .ok_or_else(|| TranscriptionError::BackendFailure {
                        message: format!("segment index {index} was out of bounds"),
                    })?;

            let segment =
                segment
                    .to_str_lossy()
                    .map_err(|error| TranscriptionError::BackendFailure {
                        message: error.to_string(),
                    })?;

            if !transcript.is_empty() {
                transcript.push(' ');
            }
            transcript.push_str(segment.trim());
        }

        self.warmed_up = true;
        Transcript::new(transcript)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_returns_model_not_found_for_missing_path() {
        let error = WhisperTranscriber::new(
            "/definitely/missing/model.bin",
            AccelerationPreference::Auto,
        )
        .expect_err("missing model path should fail");

        assert!(matches!(error, TranscriptionError::ModelNotFound { .. }));
    }

    #[test]
    fn cpu_only_preference_forces_cpu_execution() {
        let report = capability_report(AccelerationPreference::CpuOnly);

        assert_eq!(report.effective_execution, EffectiveExecution::Cpu);
        assert_eq!(
            report.fallback_reason,
            Some("configuration forces CPU mode")
        );
    }

    #[test]
    fn auto_preference_uses_cpu_when_no_gpu_backend_is_compiled() {
        let report = capability_report(AccelerationPreference::Auto);

        #[cfg(not(any(feature = "gpu-cuda", feature = "gpu-metal", feature = "gpu-vulkan")))]
        {
            assert_eq!(report.effective_execution, EffectiveExecution::Cpu);
            assert_eq!(
                report.fallback_reason,
                Some("this build was compiled without GPU support")
            );
        }
    }
}
