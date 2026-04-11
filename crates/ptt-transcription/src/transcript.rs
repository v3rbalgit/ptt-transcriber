use crate::error::{Result, TranscriptRejection};

/// A validated transcript returned by the transcription boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    text: String,
}

impl Transcript {
    /// Creates a transcript value and rejects blank text early so callers never
    /// need to guess whether an empty successful result is meaningful.
    pub fn new(text: impl Into<String>) -> Result<Self> {
        let text = text.into();
        if text.trim().is_empty() {
            return Err(TranscriptRejection::Empty.into());
        }

        Ok(Self { text })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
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
