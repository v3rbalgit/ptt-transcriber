use crate::capture::{validate_sample_layout, CapturedAudio};
use crate::error::NormalizationError;
use crate::format::{NORMALIZED_CHANNELS, NORMALIZED_SAMPLE_RATE_HZ};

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

/// Validates that captured audio already matches the canonical transcription
/// contract. Real resampling and downmixing belong in a later slice.
pub fn normalize(captured: CapturedAudio) -> Result<NormalizedAudio, NormalizationError> {
    let format = captured.format();
    validate_sample_layout(format, captured.samples())?;

    if format.sample_rate_hz() != NORMALIZED_SAMPLE_RATE_HZ {
        return Err(NormalizationError::UnsupportedSampleRate {
            expected_hz: NORMALIZED_SAMPLE_RATE_HZ,
            actual_hz: format.sample_rate_hz(),
        });
    }

    if format.channels() != NORMALIZED_CHANNELS {
        return Err(NormalizationError::UnsupportedChannelCount {
            expected_channels: NORMALIZED_CHANNELS,
            actual_channels: format.channels(),
        });
    }

    let mut peak_amplitude = 0.0_f32;
    for (index, sample) in captured.samples().iter().copied().enumerate() {
        if !sample.is_finite() {
            return Err(NormalizationError::NonFiniteSample { index });
        }

        if !(-1.0..=1.0).contains(&sample) {
            return Err(NormalizationError::SampleOutOfRange {
                index,
                value: sample,
            });
        }

        peak_amplitude = peak_amplitude.max(sample.abs());
    }

    let duration_ms =
        ((captured.samples().len() as u128) * 1_000 / u128::from(format.sample_rate_hz())) as u32;

    Ok(NormalizedAudio {
        samples: captured.into_samples(),
        sample_rate_hz: format.sample_rate_hz(),
        channels: format.channels(),
        duration_ms,
        peak_amplitude,
    })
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
        let audio = CapturedAudio::new(format, vec![0.0, 0.25, -0.75]);

        let normalized = normalize(audio).expect("valid audio should normalize");

        assert_eq!(normalized.sample_rate_hz(), 16_000);
        assert_eq!(normalized.channels(), 1);
        assert_eq!(normalized.samples(), &[0.0, 0.25, -0.75]);
    }

    #[test]
    fn normalize_rejects_empty_audio() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let error = normalize(CapturedAudio::new(format, Vec::new()))
            .expect_err("empty audio should be rejected");

        assert_eq!(
            error,
            NormalizationError::InvalidData(AudioDataError::EmptySamples)
        );
    }

    #[test]
    fn normalize_rejects_wrong_sample_rate() {
        let format = AudioFormat::new(48_000, 1).expect("format should be valid");
        let error = normalize(CapturedAudio::new(format, vec![0.1, 0.2]))
            .expect_err("wrong sample rate should fail");

        assert_eq!(
            error,
            NormalizationError::UnsupportedSampleRate {
                expected_hz: 16_000,
                actual_hz: 48_000,
            }
        );
    }

    #[test]
    fn normalize_rejects_wrong_channel_count() {
        let format = AudioFormat::new(16_000, 2).expect("format should be valid");
        let error = normalize(CapturedAudio::new(format, vec![0.1, -0.1]))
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
        let error = normalize(CapturedAudio::new(format, vec![0.1, f32::NAN]))
            .expect_err("non-finite sample should fail");

        assert_eq!(error, NormalizationError::NonFiniteSample { index: 1 });
    }

    #[test]
    fn normalize_rejects_out_of_range_samples() {
        let format = AudioFormat::new(16_000, 1).expect("format should be valid");
        let error = normalize(CapturedAudio::new(format, vec![1.2]))
            .expect_err("out-of-range sample should fail");

        assert_eq!(
            error,
            NormalizationError::SampleOutOfRange {
                index: 0,
                value: 1.2,
            }
        );
    }

    #[test]
    fn normalize_rejects_misaligned_sample_layout() {
        let format = AudioFormat::new(16_000, 2).expect("format should be valid");
        let error = normalize(CapturedAudio::new(format, vec![0.1, 0.2, 0.3]))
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
        let audio = CapturedAudio::new(format, vec![0.0, -1.0, 0.25, 0.5]);

        let normalized = normalize(audio).expect("valid audio should normalize");

        assert_eq!(normalized.duration_ms(), 0);
        assert_eq!(normalized.peak_amplitude(), 1.0);
    }
}
