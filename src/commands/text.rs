//! Text processing Tauri commands.

use device_ai::{LanguageIdentification, Translation, TranslationAvailability};
use tauri::{command, AppHandle, Runtime};

use super::run_blocking;
use crate::Result;

/// Identify the language of text.
#[command]
pub async fn text_identify_language<R: Runtime>(
    app: AppHandle<R>,
    text: String,
) -> Result<LanguageIdentification> {
    run_blocking(app, move |api| api.text_identify_language(&text)).await
}

/// Check on-device translation availability between two languages.
#[command]
pub async fn text_check_translation_availability<R: Runtime>(
    app: AppHandle<R>,
    from: String,
    to: String,
) -> Result<TranslationAvailability> {
    run_blocking(app, move |api| {
        api.text_check_translation_availability(&from, &to)
    })
    .await
}

/// Translate text between languages.
#[command]
pub async fn text_translate<R: Runtime>(
    app: AppHandle<R>,
    text: String,
    from: String,
    to: String,
) -> Result<Translation> {
    run_blocking(app, move |api| api.text_translate(&text, &from, &to)).await
}
