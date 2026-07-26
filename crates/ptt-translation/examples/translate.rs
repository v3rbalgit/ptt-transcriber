//! Manual smoke test for the managed M2M100 translation backend.

use ptt_config::TranslationConfig;
use ptt_transcription::Transcript;
use ptt_translation::{M2m100Translator, TranslationModelManager, TranslationModelReadiness, Translator};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let source_language = arguments.next().ok_or("usage: translate <source> <target> <text>")?;
    let target_language = arguments.next().ok_or("usage: translate <source> <target> <text>")?;
    let text = arguments.collect::<Vec<_>>().join(" ");
    if text.trim().is_empty() {
        return Err("usage: translate <source> <target> <text>".into());
    }

    let config = TranslationConfig::default();
    let manager = TranslationModelManager::new(&config);
    let model_directory = match manager.probe() {
        TranslationModelReadiness::Ready { path } => path,
        TranslationModelReadiness::Missing { .. } | TranslationModelReadiness::Corrupted { .. } => {
            manager.ensure_downloaded().await?
        }
    };
    let mut translator = M2m100Translator::new(model_directory)?;
    let source = Transcript::with_language(text, source_language)?;
    let translated = translator.translate(&source, &target_language)?;
    println!("{}", translated.text());
    Ok(())
}
