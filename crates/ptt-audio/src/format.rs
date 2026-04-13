//! Audio format constants and validation.

use crate::error::AudioDataError;

/// 16 kHz -- the sample rate Whisper was trained on. All captured audio is
/// resampled to this rate before transcription.
pub const NORMALIZED_SAMPLE_RATE_HZ: u32 = 16_000;

/// Mono -- Whisper expects single-channel input. Multi-channel recordings
/// are downmixed during normalization.
pub const NORMALIZED_CHANNELS: u16 = 1;

/// Sample rate + channel count pair used to validate and interpret raw PCM
/// buffers. Rejects zero values at construction so downstream code can
/// safely divide by sample rate or channel count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    sample_rate_hz: u32,
    channels: u16,
}

impl AudioFormat {
    /// Creates a validated audio format description.
    pub const fn new(sample_rate_hz: u32, channels: u16) -> Result<Self, AudioDataError> {
        if sample_rate_hz == 0 {
            return Err(AudioDataError::InvalidSampleRate);
        }

        if channels == 0 {
            return Err(AudioDataError::InvalidChannelCount);
        }

        Ok(Self {
            sample_rate_hz,
            channels,
        })
    }

    /// The sample rate in Hz.
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    /// The number of audio channels.
    pub const fn channels(&self) -> u16 {
        self.channels
    }

    /// Returns `true` if this format already matches the Whisper target
    /// (16 kHz mono), allowing the normalizer to skip resampling.
    pub const fn is_normalized_target(&self) -> bool {
        self.sample_rate_hz == NORMALIZED_SAMPLE_RATE_HZ && self.channels == NORMALIZED_CHANNELS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rejects_zero_sample_rate() {
        assert_eq!(AudioFormat::new(0, 1), Err(AudioDataError::InvalidSampleRate));
    }

    #[test]
    fn format_rejects_zero_channels() {
        assert_eq!(AudioFormat::new(16_000, 0), Err(AudioDataError::InvalidChannelCount));
    }

    #[test]
    fn format_knows_when_it_matches_normalized_target() {
        let normalized = AudioFormat::new(NORMALIZED_SAMPLE_RATE_HZ, NORMALIZED_CHANNELS)
            .expect("normalized target format should be valid");
        let stereo = AudioFormat::new(NORMALIZED_SAMPLE_RATE_HZ, 2).expect("stereo format should be valid");

        assert!(normalized.is_normalized_target());
        assert!(!stereo.is_normalized_target());
    }
}
