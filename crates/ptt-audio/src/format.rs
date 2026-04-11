use crate::error::AudioDataError;

/// The canonical sample rate expected by the later transcription boundary.
pub const NORMALIZED_SAMPLE_RATE_HZ: u32 = 16_000;

/// The canonical channel count expected by the later transcription boundary.
pub const NORMALIZED_CHANNELS: u16 = 1;

/// Audio format metadata shared across raw capture and normalized handoff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    sample_rate_hz: u32,
    channels: u16,
}

impl AudioFormat {
    /// Creates a validated audio format description.
    pub fn new(sample_rate_hz: u32, channels: u16) -> Result<Self, AudioDataError> {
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

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn is_normalized_target(&self) -> bool {
        self.sample_rate_hz == NORMALIZED_SAMPLE_RATE_HZ && self.channels == NORMALIZED_CHANNELS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rejects_zero_sample_rate() {
        assert_eq!(
            AudioFormat::new(0, 1),
            Err(AudioDataError::InvalidSampleRate)
        );
    }

    #[test]
    fn format_rejects_zero_channels() {
        assert_eq!(
            AudioFormat::new(16_000, 0),
            Err(AudioDataError::InvalidChannelCount)
        );
    }

    #[test]
    fn format_knows_when_it_matches_normalized_target() {
        let normalized = AudioFormat::new(NORMALIZED_SAMPLE_RATE_HZ, NORMALIZED_CHANNELS)
            .expect("normalized target format should be valid");
        let stereo =
            AudioFormat::new(NORMALIZED_SAMPLE_RATE_HZ, 2).expect("stereo format should be valid");

        assert!(normalized.is_normalized_target());
        assert!(!stereo.is_normalized_target());
    }
}
