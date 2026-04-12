use crate::capture::{CapturedAudio, validate_sample_layout};
use crate::error::NormalizationError;
use crate::format::{NORMALIZED_CHANNELS, NORMALIZED_SAMPLE_RATE_HZ};

const ACCEPTED_SAMPLE_TOLERANCE: f32 = 1.5;

/// Canonical backend-ready audio representation used by later transcription
/// adapters.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedAudio {
    samples: Vec<f32>,
    sample_rate_hz: u32,
    channels: u16,
    duration_ms: u32,
    peak_amplitude: f32,
}

impl NormalizedAudio {
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn duration_ms(&self) -> u32 {
        self.duration_ms
    }

    pub fn peak_amplitude(&self) -> f32 {
        self.peak_amplitude
    }
}

/// Validates and normalizes captured audio into the canonical transcription
/// contract. Mono input is resampled to 16 kHz so device-native 44.1/48 kHz
/// inputs do not fail before transcription starts.
pub fn normalize(captured: CapturedAudio) -> Result<NormalizedAudio, NormalizationError> {
    let format = captured.format();
    validate_sample_layout(format, captured.samples())?;

    if format.channels() != NORMALIZED_CHANNELS {
        return Err(NormalizationError::UnsupportedChannelCount {
            expected_channels: NORMALIZED_CHANNELS,
            actual_channels: format.channels(),
        });
    }

    let mut tolerated_samples = Vec::with_capacity(captured.samples().len());

    for (index, sample) in captured.samples().iter().copied().enumerate() {
        if !sample.is_finite() {
            return Err(NormalizationError::NonFiniteSample { index });
        }

        if !(-ACCEPTED_SAMPLE_TOLERANCE..=ACCEPTED_SAMPLE_TOLERANCE).contains(&sample) {
            return Err(NormalizationError::SampleOutOfRange { index, value: sample });
        }

        tolerated_samples.push(sample.clamp(-1.0, 1.0));
    }

    let normalized_samples = if format.sample_rate_hz() == NORMALIZED_SAMPLE_RATE_HZ {
        tolerated_samples
    } else {
        resample_linear_mono(&tolerated_samples, format.sample_rate_hz(), NORMALIZED_SAMPLE_RATE_HZ)
    };

    let peak_amplitude = normalized_samples
        .iter()
        .copied()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));

    let duration_ms = ((normalized_samples.len() as u128) * 1_000 / u128::from(NORMALIZED_SAMPLE_RATE_HZ)) as u32;

    Ok(NormalizedAudio {
        samples: normalized_samples,
        sample_rate_hz: NORMALIZED_SAMPLE_RATE_HZ,
        channels: format.channels(),
        duration_ms,
        peak_amplitude,
    })
}

fn resample_linear_mono(samples: &[f32], input_rate_hz: u32, output_rate_hz: u32) -> Vec<f32> {
    if samples.len() <= 1 || input_rate_hz == output_rate_hz {
        return samples.to_vec();
    }

    let output_len = ((samples.len() as u128) * u128::from(output_rate_hz) / u128::from(input_rate_hz)).max(1) as usize;
    let step = (input_rate_hz as f64) / (output_rate_hz as f64);
    let mut output = Vec::with_capacity(output_len);

    for index in 0..output_len {
        let source_position = (index as f64) * step;
        let left_index = source_position.floor() as usize;
        let right_index = left_index.saturating_add(1).min(samples.len() - 1);
        let fraction = (source_position - (left_index as f64)) as f32;
        let left = samples[left_index];
        let right = samples[right_index];
        output.push(left + ((right - left) * fraction));
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CapturedAudio;
    use crate::error::{AudioDataError, NormalizationError};
    use crate::format::AudioFormat;

    #[test]
    fn normalize_accepts_valid_mono_16khz_audio() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let audio = CapturedAudio::try_new(format, vec![0.0, 0.25, -0.75]).expect("audio should be valid");

        let normalized = normalize(audio).expect("valid audio should normalize");

        assert_eq!(normalized.sample_rate_hz(), 16_000);
        assert_eq!(normalized.channels(), 1);
        assert_eq!(normalized.samples(), &[0.0, 0.25, -0.75]);
    }

    #[test]
    fn normalize_rejects_empty_audio() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let error =
            normalize(CapturedAudio::new_unchecked(format, Vec::new())).expect_err("empty audio should be rejected");

        assert_eq!(error, NormalizationError::InvalidData(AudioDataError::EmptySamples));
    }

    #[test]
    fn normalize_resamples_supported_mono_audio() {
        let format = AudioFormat::new(48_000, 1).expect("format should be valid");
        let audio =
            CapturedAudio::try_new(format, vec![0.0, 0.25, -0.75, 0.5, 0.0, -0.5]).expect("audio should be valid");

        let normalized = normalize(audio).expect("48 kHz mono audio should be resampled");

        assert_eq!(normalized.sample_rate_hz(), 16_000);
        assert_eq!(normalized.channels(), 1);
        assert_eq!(normalized.samples().len(), 2);
    }

    #[test]
    fn normalize_rejects_wrong_channel_count() {
        let format = AudioFormat::new(16_000, 2).expect("format should be valid");
        let error =
            normalize(CapturedAudio::try_new(format, vec![0.1, -0.1]).expect("audio should be structurally valid"))
                .expect_err("wrong channel count should fail");

        assert_eq!(
            error,
            NormalizationError::UnsupportedChannelCount {
                expected_channels: 1,
                actual_channels: 2,
            }
        );
    }

    #[test]
    fn normalize_rejects_non_finite_samples() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let error =
            normalize(CapturedAudio::try_new(format, vec![0.1, f32::NAN]).expect("audio should be structurally valid"))
                .expect_err("non-finite sample should fail");

        assert_eq!(error, NormalizationError::NonFiniteSample { index: 1 });
    }

    #[test]
    fn normalize_rejects_out_of_range_samples() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let error = normalize(CapturedAudio::try_new(format, vec![1.6]).expect("audio should be structurally valid"))
            .expect_err("out-of-range sample should fail");

        assert_eq!(error, NormalizationError::SampleOutOfRange { index: 0, value: 1.6 });
    }

    #[test]
    fn normalize_clamps_small_live_input_overshoot() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let audio = CapturedAudio::try_new(format, vec![1.0290617, -1.0914617]).expect("audio should be valid");

        let normalized = normalize(audio).expect("small overshoot should be tolerated");

        assert_eq!(normalized.samples(), &[1.0, -1.0]);
        assert_eq!(normalized.peak_amplitude(), 1.0);
    }

    #[test]
    fn normalize_rejects_misaligned_sample_layout() {
        let format = AudioFormat::new(16_000, 2).expect("format should be valid");
        let error = normalize(CapturedAudio::new_unchecked(format, vec![0.1, 0.2, 0.3]))
            .expect_err("misaligned audio should fail");

        assert_eq!(
            error,
            NormalizationError::InvalidData(AudioDataError::MisalignedSampleCount {
                sample_count: 3,
                channels: 2,
            })
        );
    }

    #[test]
    fn normalize_derives_duration_and_peak_amplitude() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let audio = CapturedAudio::try_new(format, vec![0.0, -1.0, 0.25, 0.5]).expect("audio should be valid");

        let normalized = normalize(audio).expect("valid audio should normalize");

        assert_eq!(normalized.duration_ms(), 0);
        assert_eq!(normalized.peak_amplitude(), 1.0);
    }
}
