use std::path::Path;
use std::process::Command;

use ptt_config::{AccelerationPreference, TranscriptionConfig};
use sysinfo::System;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelPreset {
    BaseEn,
    Small,
    SmallEn,
    Medium,
    MediumEn,
    LargeTurbo,
}

impl ModelPreset {
    pub const fn model_filename(self) -> &'static str {
        match self {
            Self::BaseEn => "ggml-base.en-q5_1.bin",
            Self::Small => "ggml-small-q5_1.bin",
            Self::SmallEn => "ggml-small.en-q5_1.bin",
            Self::Medium => "ggml-medium-q5_0.bin",
            Self::MediumEn => "ggml-medium.en-q5_0.bin",
            Self::LargeTurbo => "ggml-large-v3-turbo-q5_0.bin",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::BaseEn => "base-en-fallback",
            Self::Small => "small-multilingual",
            Self::SmallEn => "small-english",
            Self::Medium => "medium-multilingual",
            Self::MediumEn => "medium-english",
            Self::LargeTurbo => "large-v3-turbo",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSelectionReport {
    pub configured_model: String,
    pub selected_model: String,
    pub selected_preset: Option<ModelPreset>,
    pub auto_selected: bool,
    pub detected_ram_gb: u64,
    pub gpu_available: bool,
}

pub fn resolve_transcription_config(config: &TranscriptionConfig) -> (TranscriptionConfig, ModelSelectionReport) {
    let detected_ram_gb = detect_system_ram_gb();
    let gpu_available = detect_gpu_available(config.gpu.preference);
    let mut resolved = config.clone();

    let selected_preset = if config.model_auto_select {
        let preset = select_model_preset(detected_ram_gb, gpu_available, &config.language);
        resolved.model = preset.model_filename().to_owned();
        Some(preset)
    } else {
        None
    };

    let report = ModelSelectionReport {
        configured_model: config.model.clone(),
        selected_model: resolved.model.clone(),
        selected_preset,
        auto_selected: config.model_auto_select,
        detected_ram_gb,
        gpu_available,
    };

    (resolved, report)
}

pub fn select_model_preset(ram_gb: u64, has_gpu: bool, language: &str) -> ModelPreset {
    let english_only = is_explicit_english(language);

    match (ram_gb, has_gpu, english_only) {
        (r, true, _) if r >= 16 => ModelPreset::LargeTurbo,
        (r, true, true) if r >= 8 => ModelPreset::MediumEn,
        (r, true, false) if r >= 8 => ModelPreset::Medium,
        (r, _, true) if r >= 4 => ModelPreset::SmallEn,
        (r, _, false) if r >= 4 => ModelPreset::Small,
        _ => ModelPreset::BaseEn,
    }
}

pub fn detect_system_ram_gb() -> u64 {
    let mut system = System::new_all();
    system.refresh_memory();

    let total_memory_bytes = system.total_memory();
    let total_memory_gb = total_memory_bytes / (1024 * 1024 * 1024);

    total_memory_gb.max(1)
}

pub fn detect_gpu_available(preference: AccelerationPreference) -> bool {
    if preference == AccelerationPreference::CpuOnly {
        return false;
    }

    if cfg!(feature = "gpu-cuda") {
        return command_succeeds("nvidia-smi", ["-L"]);
    }

    if cfg!(feature = "gpu-vulkan") {
        return command_succeeds("vulkaninfo", ["--summary"]) || Path::new("/dev/dri/renderD128").exists();
    }

    if cfg!(feature = "gpu-metal") {
        return cfg!(target_os = "macos");
    }

    false
}

fn is_explicit_english(language: &str) -> bool {
    let normalized = language.trim().to_ascii_lowercase();
    normalized.is_empty() || normalized == "en"
}

fn command_succeeds<I, S>(program: &str, args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    Command::new(program)
        .args(args)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ptt_config::{GpuConfig, TranscriptionConfig};

    #[test]
    fn english_gpu_machine_prefers_medium_en_until_premium_tier() {
        assert_eq!(select_model_preset(8, true, "en"), ModelPreset::MediumEn);
        assert_eq!(select_model_preset(12, true, "en"), ModelPreset::MediumEn);
        assert_eq!(select_model_preset(16, true, "en"), ModelPreset::LargeTurbo);
    }

    #[test]
    fn multilingual_gpu_machine_prefers_multilingual_models() {
        assert_eq!(select_model_preset(4, true, "es"), ModelPreset::Small);
        assert_eq!(select_model_preset(8, true, "fr"), ModelPreset::Medium);
    }

    #[test]
    fn cpu_fallback_stays_on_small_or_base() {
        assert_eq!(select_model_preset(4, false, "en"), ModelPreset::SmallEn);
        assert_eq!(select_model_preset(4, false, "de"), ModelPreset::Small);
        assert_eq!(select_model_preset(2, false, "en"), ModelPreset::BaseEn);
    }

    #[test]
    fn resolve_transcription_config_keeps_manual_model_when_auto_select_disabled() {
        let config = TranscriptionConfig {
            model: ModelPreset::Medium.model_filename().to_owned(),
            language: "es".to_owned(),
            model_auto_select: false,
            model_directory: std::env::temp_dir(),
            gpu: GpuConfig::default(),
        };

        let (resolved, report) = resolve_transcription_config(&config);

        assert_eq!(resolved.model, config.model);
        assert_eq!(report.selected_preset, None);
        assert!(!report.auto_selected);
    }

    #[test]
    fn resolve_transcription_config_reports_auto_selection() {
        let config = TranscriptionConfig {
            model: ModelPreset::BaseEn.model_filename().to_owned(),
            language: "fr".to_owned(),
            model_auto_select: true,
            model_directory: std::env::temp_dir(),
            gpu: GpuConfig::default(),
        };

        let (_resolved, report) = resolve_transcription_config(&config);

        assert!(report.auto_selected);
        assert!(!report.selected_model.is_empty());
    }
}
