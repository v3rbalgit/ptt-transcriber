use thiserror::Error;

use crate::format::AudioFormat;

/// Structural problems in captured audio data that should be surfaced before
/// later stages try to interpret the sample buffer.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AudioDataError {
    #[error("audio format sample rate must be greater than zero")]
    InvalidSampleRate,
    #[error("audio format channel count must be greater than zero")]
    InvalidChannelCount,
    #[error("audio sample buffer must not be empty")]
    EmptySamples,
    #[error("sample count {sample_count} is not aligned to channel count {channels}")]
    MisalignedSampleCount { sample_count: usize, channels: u16 },
}

/// Errors emitted while assembling one hold-to-record interaction.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RecordingSessionError {
    #[error(transparent)]
    InvalidData(#[from] AudioDataError),
    #[error("chunk format {actual:?} does not match recording session format {expected:?}")]
    ChunkFormatMismatch {
        expected: AudioFormat,
        actual: AudioFormat,
    },
    #[error("recording session finished without any captured audio")]
    EmptyCapture,
}

/// Errors emitted while converting captured audio into the canonical backend
/// contract.
#[derive(Debug, Error, PartialEq)]
pub enum NormalizationError {
    #[error(transparent)]
    InvalidData(#[from] AudioDataError),
    #[error("normalized audio requires sample rate {expected_hz} Hz but got {actual_hz} Hz")]
    UnsupportedSampleRate { expected_hz: u32, actual_hz: u32 },
    #[error(
        "normalized audio requires channel count {expected_channels} but got {actual_channels}"
    )]
    UnsupportedChannelCount {
        expected_channels: u16,
        actual_channels: u16,
    },
    #[error("sample at index {index} is not finite")]
    NonFiniteSample { index: usize },
    #[error("sample at index {index} is outside the normalized range [-1.0, 1.0]: {value}")]
    SampleOutOfRange { index: usize, value: f32 },
}
