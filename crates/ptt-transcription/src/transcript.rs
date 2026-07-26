//! Validated transcript value type.

use crate::error::{Result, TranscriptRejection};

/// A non-empty, trimmed-validated piece of transcribed text.
///
/// The invariant is simple but load-bearing: construction through
/// [`Transcript::new`] rejects blank input at the boundary, so downstream
/// code (text injection, clipboard, UI) never needs to defensively check
/// for emptiness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    text: String,
    language: Option<String>,
}

impl Transcript {
    /// Creates a transcript value and rejects blank text early so callers never
    /// need to guess whether an empty successful result is meaningful.
    pub fn new(text: impl Into<String>) -> Result<Self> {
        let text = text.into();
        if text.trim().is_empty() {
            return Err(TranscriptRejection::Empty.into());
        }

        Ok(Self { text, language: None })
    }

    /// Creates a transcript tagged with the source language selected or
    /// detected by the transcription backend.
    pub fn with_language(text: impl Into<String>, language: impl Into<String>) -> Result<Self> {
        let mut transcript = Self::new(text)?;
        let language = language.into();
        let normalized = language.trim().to_ascii_lowercase();
        if !normalized.is_empty() {
            transcript.language = Some(normalized);
        }
        Ok(transcript)
    }

    /// The validated transcript text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// ISO language code selected or detected during transcription.
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TranscriptionError;

    #[test]
    fn transcript_accepts_non_blank_text() {
        let transcript = Transcript::new("hello world").expect("valid transcript should build");

        assert_eq!(transcript.text(), "hello world");
        assert_eq!(transcript.language(), None);
    }

    #[test]
    fn transcript_can_carry_detected_language() {
        let transcript = Transcript::with_language("Ahoj svet", " SK ").expect("valid transcript should build");

        assert_eq!(transcript.text(), "Ahoj svet");
        assert_eq!(transcript.language(), Some("sk"));
    }

    #[test]
    fn transcript_rejects_empty_text() {
        assert_eq!(
            Transcript::new(""),
            Err(TranscriptionError::Rejected(TranscriptRejection::Empty))
        );
    }

    #[test]
    fn transcript_rejects_whitespace_only_text() {
        assert_eq!(
            Transcript::new("   \n\t  "),
            Err(TranscriptionError::Rejected(TranscriptRejection::Empty))
        );
    }
}
