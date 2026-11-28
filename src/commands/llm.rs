//! Language model Tauri commands.

use device_ai::{
    LlmAvailability, LlmGenerateOptions, LlmGenerateResult, LlmModelInfo, LlmRewriteOptions,
    LlmRewriteResult, LlmSessionId, LlmSessionOptions, LlmStreamEvent, LlmSummarizeOptions,
    LlmSummarizeResult,
};
use tauri::{command, ipc::Channel, AppHandle, Runtime};

use super::{parse_argument, run_blocking};
use crate::Result;

/// Check if on-device language model is available.
#[command]
pub async fn llm_check_availability<R: Runtime>(app: AppHandle<R>) -> Result<LlmAvailability> {
    run_blocking(app, |api| api.llm_check_availability()).await
}

/// Get language model information.
#[command]
pub async fn llm_get_model_info<R: Runtime>(app: AppHandle<R>) -> Result<LlmModelInfo> {
    run_blocking(app, |api| api.llm_get_model_info()).await
}

/// Generate text using the on-device language model.
#[command]
pub async fn llm_generate<R: Runtime>(
    app: AppHandle<R>,
    options: serde_json::Value,
) -> Result<LlmGenerateResult> {
    let options: LlmGenerateOptions = parse_argument("options", options)?;
    run_blocking(app, move |api| api.llm_generate(options)).await
}

/// Stream text generation from the on-device language model.
#[command]
pub async fn llm_generate_stream<R: Runtime>(
    app: AppHandle<R>,
    options: serde_json::Value,
    on_event: Channel<LlmStreamEvent>,
) -> Result<()> {
    let options: LlmGenerateOptions = parse_argument("options", options)?;
    run_blocking(app, move |api| api.llm_generate_stream(options, on_event)).await
}

/// Create a multi-turn language model session.
#[command]
pub async fn llm_create_session<R: Runtime>(
    app: AppHandle<R>,
    options: Option<serde_json::Value>,
) -> Result<LlmSessionId> {
    let options: LlmSessionOptions = options
        .map(|options| parse_argument("options", options))
        .transpose()?
        .unwrap_or_default();
    run_blocking(app, move |api| api.llm_create_session(options)).await
}

/// Send a message in a language model session.
#[command]
pub async fn llm_session_send<R: Runtime>(
    app: AppHandle<R>,
    session_id: LlmSessionId,
    message: String,
) -> Result<LlmGenerateResult> {
    run_blocking(app, move |api| api.llm_session_send(session_id, message)).await
}

/// Stream a response in a language model session.
#[command]
pub async fn llm_session_send_stream<R: Runtime>(
    app: AppHandle<R>,
    session_id: LlmSessionId,
    message: String,
    on_event: Channel<LlmStreamEvent>,
) -> Result<()> {
    run_blocking(app, move |api| {
        api.llm_session_send_stream(session_id, message, on_event)
    })
    .await
}

/// Destroy a language model session.
#[command]
pub async fn llm_destroy_session<R: Runtime>(
    app: AppHandle<R>,
    session_id: LlmSessionId,
) -> Result<()> {
    run_blocking(app, move |api| api.llm_destroy_session(session_id)).await
}

/// Summarize text using the on-device language model.
#[command]
pub async fn llm_summarize<R: Runtime>(
    app: AppHandle<R>,
    options: LlmSummarizeOptions,
) -> Result<LlmSummarizeResult> {
    run_blocking(app, move |api| api.llm_summarize(options)).await
}

/// Rewrite text using the on-device language model.
#[command]
pub async fn llm_rewrite<R: Runtime>(
    app: AppHandle<R>,
    options: LlmRewriteOptions,
) -> Result<LlmRewriteResult> {
    run_blocking(app, move |api| api.llm_rewrite(options)).await
}
