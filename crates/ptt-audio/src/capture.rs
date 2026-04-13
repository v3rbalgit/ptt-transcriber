//! Raw audio capture types.
//!
//! `CapturedChunk` represents a single OS audio callback's worth of samples
//! (pushed into a `RecordingSession` as they arrive). `CapturedAudio` is the
//! validated output of a finished session, ready for normalization.

use crate::error::AudioDataError;
use crate::format::AudioFormat;

/// A single buffer of samples from one OS audio callback. Pushed into a
/// `RecordingSession` as the device delivers data; not meaningful on its own.
#[derive(Debug, Clone, PartialEq)]
pub struct CapturedChunk {
    format: AudioFormat,
    samples: Vec<f32>,
}

impl CapturedChunk {
    /// Creates a structurally valid chunk for the recording session boundary.
    pub fn try_new(format: AudioFormat, samples: Vec<f32>) -> Result<Self, AudioDataError> {
        validate_sample_layout(format, &samples)?;
        Ok(Self { format, samples })
    }

    pub(crate) const fn new_unchecked(format: AudioFormat, samples: Vec<f32>) -> Self {
        Self { format, samples }
    }

    /// The audio format of this chunk.
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// The raw PCM sample buffer.
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

/// All samples from a completed recording session. Owns the full sample
/// buffer and is consumed by `normalize()` to produce `NormalizedAudio`.
#[derive(Debug, Clone, PartialEq)]
pub struct CapturedAudio {
    format: AudioFormat,
    samples: Vec<f32>,
}

impl CapturedAudio {
    /// Creates a structurally valid raw captured-audio value.
    pub fn try_new(format: AudioFormat, samples: Vec<f32>) -> Result<Self, AudioDataError> {
        validate_sample_layout(format, &samples)?;
        Ok(Self { format, samples })
    }

    pub(crate) const fn new_unchecked(format: AudioFormat, samples: Vec<f32>) -> Self {
        Self { format, samples }
    }

    /// The audio format of this captured audio.
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// The raw PCM sample buffer.
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Consumes self and returns the owned sample buffer.
    pub fn into_samples(self) -> Vec<f32> {
        self.samples
    }
}

pub(crate) fn validate_sample_layout(format: AudioFormat, samples: &[f32]) -> Result<(), AudioDataError> {
    if samples.is_empty() {
        return Err(AudioDataError::EmptySamples);
    }

    let channels = usize::from(format.channels());
    if !samples.len().is_multiple_of(channels) {
        return Err(AudioDataError::MisalignedSampleCount {
            sample_count: samples.len(),
            channels: format.channels(),
        });
    }

    Ok(())
}
