//! Local transcript-first translation for `ptt-transcriber`.
//!
//! This crate deliberately starts after speech recognition. Whisper produces
//! source-language text and tags it with the selected or detected language;
//! [`M2m100Translator`] then translates that exact text with a local
//! CTranslate2 model. Keeping the stages separate prevents speech translation
//! from inventing an output unrelated to the visible transcript.

mod error;
mod model_manager;
mod translator;

pub use crate::error::{Result, TranslationError};
pub use crate::model_manager::{TranslationModelManager, TranslationModelReadiness};
pub use crate::translator::{M2m100Translator, Translator};
