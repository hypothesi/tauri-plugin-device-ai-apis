//! Speech-related Tauri commands.

use device_ai::{RecognitionOptions, RecognitionResult, SpeechSessionId, SynthesisOptions, Voice};
use tauri::{command, AppHandle, Runtime};

use super::run_blocking;
use crate::Result;

/// Perform one-shot speech recognition.
#[command]
pub async fn speech_recognize<R: Runtime>(
    app: AppHandle<R>,
    options: Option<RecognitionOptions>,
) -> Result<RecognitionResult> {
    let options = options.unwrap_or_default();
    run_blocking(app, move |api| api.speech_recognize(options)).await
}

/// Start streaming speech recognition.
#[command]
pub async fn speech_recognize_start<R: Runtime>(
    app: AppHandle<R>,
    options: Option<RecognitionOptions>,
) -> Result<SpeechSessionId> {
    let options = options.unwrap_or_default();
    run_blocking(app, move |api| api.speech_recognize_start(options)).await
}

/// Stop streaming speech recognition.
#[command]
pub async fn speech_recognize_stop<R: Runtime>(
    app: AppHandle<R>,
    session_id: SpeechSessionId,
) -> Result<RecognitionResult> {
    run_blocking(app, move |api| api.speech_recognize_stop(session_id)).await
}

/// Synthesize and speak text.
#[command]
pub async fn speech_synthesize<R: Runtime>(
    app: AppHandle<R>,
    text: String,
    options: Option<SynthesisOptions>,
) -> Result<()> {
    let options = options.unwrap_or_default();
    run_blocking(app, move |api| api.speech_synthesize(&text, options)).await
}

/// Get available voices for speech synthesis.
#[command]
pub async fn speech_get_voices<R: Runtime>(app: AppHandle<R>) -> Result<Vec<Voice>> {
    run_blocking(app, |api| api.speech_get_voices()).await
}
