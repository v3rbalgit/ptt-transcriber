//! Audio error types. Variants are self-documenting via `thiserror` messages.

use thiserror::Error;

use crate::format::AudioFormat;

/// Structural problems in captured audio data that should be surfaced before
/// later stages try to interpret the sample buffer.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AudioDataError {
    /// Sample rate was zero.
    #[error("audio format sample rate must be greater than zero")]
    InvalidSampleRate,
    /// Channel count was zero.
    #[error("audio format channel count must be greater than zero")]
    InvalidChannelCount,
    /// No samples were provided.
    #[error("audio sample buffer must not be empty")]
    EmptySamples,
    /// Sample count is not a whole multiple of the channel count.
    #[error("sample count {sample_count} is not aligned to channel count {channels}")]
    MisalignedSampleCount {
        /// Total number of samples in the buffer.
        sample_count: usize,
        /// Expected channel count the buffer should divide evenly by.
        channels: u16,
    },
}

/// Errors emitted while assembling one hold-to-record interaction.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RecordingSessionError {
    /// A chunk failed structural validation before being appended.
    #[error(transparent)]
    InvalidData(#[from] AudioDataError),
    /// A chunk's format does not match the session's expected format.
    #[error("chunk format {actual:?} does not match recording session format {expected:?}")]
    ChunkFormatMismatch {
        /// The format the session was created with.
        expected: AudioFormat,
        /// The format of the rejected chunk.
        actual: AudioFormat,
    },
    /// The session was finalized without receiving any audio data.
    #[error("recording session finished without any captured audio")]
    EmptyCapture,
}

/// Errors emitted by the CPAL-backed recorder adapter.
#[derive(Debug, Error, PartialEq)]
pub enum CpalRecorderError {
    /// A recording session is already active.
    #[error("recording is already in progress")]
    AlreadyRecording,
    /// No recording session is active to stop.
    #[error("recording is not active")]
    NotRecording,
    /// The OS reported no default input device.
    #[error("no default input device is available")]
    NoInputDevice,
    /// Failed to enumerate the device's supported configurations.
    #[error("failed to query supported input configs: {message}")]
    SupportedInputConfigs {
        /// Error message from the audio backend.
        message: String,
    },
    /// None of the device's configurations are usable.
    #[error("no supported input config is usable: {message}")]
    UnsupportedInputConfig {
        /// Why no config was acceptable.
        message: String,
    },
    /// The OS refused to create the audio input stream.
    #[error("failed to build input stream: {message}")]
    BuildStream {
        /// Error message from the audio backend.
        message: String,
    },
    /// The OS refused to start playback on the input stream.
    #[error("failed to start input stream: {message}")]
    PlayStream {
        /// Error message from the audio backend.
        message: String,
    },
    /// An error occurred inside the audio callback thread.
    #[error("recording callback failed: {message}")]
    Capture {
        /// Error message from the callback.
        message: String,
    },
    /// The recording session itself reported an error.
    #[error(transparent)]
    Session(#[from] RecordingSessionError),
    /// Audio normalization failed after the session finished.
    #[error(transparent)]
    Normalization(#[from] NormalizationError),
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "impl ToString is consumed by .to_string(); callers pass errors directly via .map_err(Constructor)"
)]
impl CpalRecorderError {
    pub(crate) fn supported_input_configs(error: impl ToString) -> Self {
        Self::SupportedInputConfigs {
            message: error.to_string(),
        }
    }

    pub(crate) fn unsupported_input_config(error: impl ToString) -> Self {
        Self::UnsupportedInputConfig {
            message: error.to_string(),
        }
    }

    pub(crate) fn build_stream(error: impl ToString) -> Self {
        Self::BuildStream {
            message: error.to_string(),
        }
    }

    pub(crate) fn play_stream(error: impl ToString) -> Self {
        Self::PlayStream {
            message: error.to_string(),
        }
    }

    pub(crate) fn capture(error: impl ToString) -> Self {
        Self::Capture {
            message: error.to_string(),
        }
    }
}

/// Errors emitted while converting captured audio into the canonical backend
/// contract.
#[derive(Debug, Error, PartialEq)]
pub enum NormalizationError {
    /// The raw audio buffer failed structural validation.
    #[error(transparent)]
    InvalidData(#[from] AudioDataError),
    /// Input is not mono; multi-channel downmix is not yet supported.
    #[error("normalized audio requires channel count {expected_channels} but got {actual_channels}")]
    UnsupportedChannelCount {
        /// The channel count the normalizer requires (always 1).
        expected_channels: u16,
        /// The channel count of the input audio.
        actual_channels: u16,
    },
    /// A sample value is NaN or infinity.
    #[error("sample at index {index} is not finite")]
    NonFiniteSample {
        /// Position of the invalid sample.
        index: usize,
    },
    /// A sample exceeds the accepted overshoot tolerance window.
    #[error("sample at index {index} is outside the accepted capture tolerance [-1.5, 1.5]: {value}")]
    SampleOutOfRange {
        /// Position of the out-of-range sample.
        index: usize,
        /// The actual sample value.
        value: f32,
    },
}
