use crate::error::AudioDataError;
use crate::format::AudioFormat;

/// A chunk of samples emitted during one in-progress recording session.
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

    pub(crate) fn new_unchecked(format: AudioFormat, samples: Vec<f32>) -> Self {
        Self { format, samples }
    }

    pub fn format(&self) -> AudioFormat {
        self.format
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

/// Raw captured audio collected across one finished recording session.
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

    pub(crate) fn new_unchecked(format: AudioFormat, samples: Vec<f32>) -> Self {
        Self { format, samples }
    }

    pub fn format(&self) -> AudioFormat {
        self.format
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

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
