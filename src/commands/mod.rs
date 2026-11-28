//! Tauri commands for the device AI plugin.
//!
//! This module contains all the IPC commands exposed to the frontend.

mod llm;
mod speech;
mod text;
mod vision;

pub use llm::*;
pub use speech::*;
pub use text::*;
pub use vision::*;

use device_ai::Capabilities;
use serde::de::DeserializeOwned;
use tauri::{command, AppHandle, Runtime};

use crate::{DeviceAiApis, DeviceAiApisExt, Error, Result};

/// Get the AI capabilities available on the current platform.
#[command]
pub async fn get_capabilities<R: Runtime>(app: AppHandle<R>) -> Result<Capabilities> {
    run_blocking(app, |api| api.get_capabilities()).await
}

/// Deserialize a command argument that the command receives as raw JSON, so that a value
/// the type rejects (an unknown tool type, for example) reaches JavaScript as a typed
/// `INVALID_ARGUMENTS` error instead of Tauri's untyped argument error.
fn parse_argument<T: DeserializeOwned>(name: &str, value: serde_json::Value) -> Result<T> {
    serde_json::from_value(value).map_err(|error| Error::InvalidArgument {
        message: format!("Invalid {name}: {error}"),
    })
}

// Native speech, vision, and language model calls block for up to tens of seconds, which
// would otherwise hold an async runtime worker for that long.
async fn run_blocking<R: Runtime, T: Send + 'static>(
    app: AppHandle<R>,
    task: impl FnOnce(&DeviceAiApis<R>) -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || task(app.device_ai_apis()))
        .await
        .map_err(|error| Error::Platform(error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use device_ai::LlmGenerateOptions;

    #[test]
    fn unknown_tool_type_is_an_invalid_argument_for_javascript() {
        let options = serde_json::json!({ "prompt": "Hi", "tools": [{ "type": "custom" }] });

        let error = parse_argument::<LlmGenerateOptions>("options", options).unwrap_err();

        assert_eq!(error.code(), "INVALID_ARGUMENTS");
        assert!(error.to_string().contains("unknown variant `custom`"));
    }
}
