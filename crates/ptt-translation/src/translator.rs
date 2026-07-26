//! M2M100 translation adapter backed by CTranslate2.

use std::path::{Path, PathBuf};

use ct2rs::sys::{Config, TranslationOptions};
use ptt_config::is_supported_translation_language;
use ptt_transcription::Transcript;
use sentencepiece::SentencePieceProcessor;

use crate::{Result, TranslationError};

const SENTENCEPIECE_FILE: &str = "sentencepiece.bpe.model";
const END_OF_SENTENCE: &str = "</s>";
const MAX_SEQUENCE_TOKENS: usize = 512;

/// Synchronous boundary between a source transcript and translated text.
pub trait Translator: Send {
    /// Translates the exact transcript text into `target_language`.
    fn translate(&mut self, transcript: &Transcript, target_language: &str) -> Result<Transcript>;
}

/// Local multilingual translator using M2M100 418M int8 via CTranslate2.
pub struct M2m100Translator {
    translator: ct2rs::sys::Translator,
    tokenizer: SentencePieceProcessor,
    model_directory: PathBuf,
}

impl std::fmt::Debug for M2m100Translator {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("M2m100Translator")
            .field("model_directory", &self.model_directory)
            .finish_non_exhaustive()
    }
}

impl M2m100Translator {
    /// Loads a verified CTranslate2 model directory and its SentencePiece
    /// tokenizer. Model acquisition remains the manager's responsibility.
    pub fn new(model_directory: impl AsRef<Path>) -> Result<Self> {
        let model_directory = model_directory.as_ref();
        if !model_directory.join("model.bin").is_file()
            || !model_directory.join("config.json").is_file()
            || !model_directory.join("shared_vocabulary.json").is_file()
            || !model_directory.join(SENTENCEPIECE_FILE).is_file()
        {
            return Err(TranslationError::ModelNotReady {
                path: model_directory.display().to_string(),
            });
        }

        let translator = ct2rs::sys::Translator::new(model_directory, &Config::default())
            .map_err(TranslationError::model_init_failed)?;
        let tokenizer = SentencePieceProcessor::open(model_directory.join(SENTENCEPIECE_FILE))
            .map_err(TranslationError::model_init_failed)?;

        Ok(Self {
            translator,
            tokenizer,
            model_directory: model_directory.to_path_buf(),
        })
    }

    /// Directory backing the loaded translator.
    pub fn model_directory(&self) -> &Path {
        &self.model_directory
    }

    fn language_token(language: &str) -> Result<String> {
        let normalized = language.trim().to_ascii_lowercase();
        if !is_supported_translation_language(&normalized) {
            return Err(TranslationError::UnsupportedLanguage {
                language: language.to_owned(),
            });
        }
        Ok(format!("__{normalized}__"))
    }

    fn encode_source(&self, text: &str, source_language: &str) -> Result<Vec<String>> {
        let encoded = self.tokenizer.encode(text).map_err(TranslationError::tokenization_failed)?;
        let mut tokens = Vec::with_capacity(encoded.len() + 2);
        tokens.push(Self::language_token(source_language)?);
        tokens.extend(encoded.into_iter().map(|piece| piece.piece));
        tokens.push(END_OF_SENTENCE.to_owned());
        Ok(tokens)
    }

    fn decode_hypothesis(&self, mut tokens: Vec<String>, target_token: &str) -> Result<String> {
        if tokens.first().is_some_and(|token| token == target_token) {
            tokens.remove(0);
        }
        tokens.retain(|token| token != END_OF_SENTENCE && token != "<s>");

        let decoded = self
            .tokenizer
            .decode_pieces(&tokens)
            .map_err(TranslationError::tokenization_failed)?;
        let trimmed = decoded.trim();
        if trimmed.is_empty() {
            return Err(TranslationError::EmptyOutput);
        }
        Ok(trimmed.to_owned())
    }

    fn options() -> TranslationOptions<String, String> {
        TranslationOptions {
            beam_size: 4,
            max_input_length: MAX_SEQUENCE_TOKENS,
            max_decoding_length: MAX_SEQUENCE_TOKENS,
            ..TranslationOptions::default()
        }
    }
}

impl Translator for M2m100Translator {
    fn translate(&mut self, transcript: &Transcript, target_language: &str) -> Result<Transcript> {
        let source_language = transcript.language().ok_or(TranslationError::SourceLanguageMissing)?;
        let source_language = source_language.trim().to_ascii_lowercase();
        let target_language = target_language.trim().to_ascii_lowercase();
        Self::language_token(&source_language)?;
        let target_token = Self::language_token(&target_language)?;

        if source_language == target_language {
            return Transcript::with_language(transcript.text(), target_language)
                .map_err(|_| TranslationError::EmptyOutput);
        }

        let source = vec![self.encode_source(transcript.text(), &source_language)?];
        let target_prefixes = vec![vec![target_token.clone()]];
        tracing::info!(
            source_language,
            target_language,
            source_characters = transcript.text().chars().count(),
            "translating transcript locally"
        );
        let mut results = self
            .translator
            .translate_batch_with_target_prefix(&source, &target_prefixes, &Self::options(), None)
            .map_err(TranslationError::backend_failure)?;
        let result = results.pop().ok_or(TranslationError::EmptyOutput)?;
        let hypothesis = result.hypotheses.into_iter().next().ok_or(TranslationError::EmptyOutput)?;
        let translated = self.decode_hypothesis(hypothesis, &target_token)?;

        Transcript::with_language(translated, target_language).map_err(|_| TranslationError::EmptyOutput)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_tokens_match_m2m100_vocabulary_format() {
        assert_eq!(
            M2m100Translator::language_token("cs").expect("Czech should be supported"),
            "__cs__"
        );
        assert_eq!(
            M2m100Translator::language_token(" EN ").expect("English should be supported"),
            "__en__"
        );
    }

    #[test]
    fn unsupported_language_is_rejected_before_inference() {
        assert!(matches!(
            M2m100Translator::language_token("xx"),
            Err(TranslationError::UnsupportedLanguage { .. })
        ));
    }

    #[test]
    fn missing_model_directory_is_rejected() {
        let error = M2m100Translator::new("/definitely/missing/translation-model")
            .expect_err("missing model directory should fail");

        assert!(matches!(error, TranslationError::ModelNotReady { .. }));
    }
}
