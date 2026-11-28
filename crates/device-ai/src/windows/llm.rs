//! Language model stubs for Windows AI (Phi Silica).

use crate::models::*;

// The Windows Phi Silica APIs (Microsoft.Windows.AI.Text) are part of the Windows
// App SDK, which uses the `Microsoft.*` WinRT namespace. The `windows` crate
// only covers `Windows.*` namespaces. Full implementation requires either:
// 1. The `windows` crate adding Microsoft.Windows.AI.Text support
// 2. Using `windows-bindgen` with Windows App SDK .winmd metadata files
// 3. A C++/WinRT bridge similar to the macOS Swift FFI approach

const WINDOWS_LLM_REASON: &str =
    "Windows Phi Silica APIs (Microsoft.Windows.AI.Text) require Windows App SDK bindings not yet available from Rust";

fn llm_not_available<T>() -> crate::Result<T> {
    Err(crate::Error::LlmNotAvailable {
        reason: WINDOWS_LLM_REASON.to_string(),
    })
}

pub fn llm_check_availability() -> crate::Result<LlmAvailability> {
    Ok(LlmAvailability {
        available: false,
        reason: Some(WINDOWS_LLM_REASON.to_string()),
    })
}

pub fn llm_get_model_info() -> crate::Result<LlmModelInfo> {
    llm_not_available()
}

pub fn llm_generate(_options: LlmGenerateOptions) -> crate::Result<LlmGenerateResult> {
    llm_not_available()
}

pub fn llm_generate_stream<F>(_options: LlmGenerateOptions, _on_event: F) -> crate::Result<()>
where
    F: FnMut(LlmStreamEvent) -> crate::Result<()> + 'static,
{
    llm_not_available()
}

pub fn llm_create_session(_options: LlmSessionOptions) -> crate::Result<LlmSessionId> {
    llm_not_available()
}

pub fn llm_session_send(_session_id: &str, _message: &str) -> crate::Result<LlmGenerateResult> {
    llm_not_available()
}

pub fn llm_session_send_stream<F>(
    _session_id: &str,
    _message: &str,
    _on_event: F,
) -> crate::Result<()>
where
    F: FnMut(LlmStreamEvent) -> crate::Result<()> + 'static,
{
    llm_not_available()
}

pub fn llm_destroy_session(_session_id: &str) -> crate::Result<()> {
    llm_not_available()
}

pub fn llm_summarize(_options: LlmSummarizeOptions) -> crate::Result<LlmSummarizeResult> {
    llm_not_available()
}

pub fn llm_rewrite(_options: LlmRewriteOptions) -> crate::Result<LlmRewriteResult> {
    llm_not_available()
}
