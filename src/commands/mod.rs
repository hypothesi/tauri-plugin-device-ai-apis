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
use tauri::{command, AppHandle, Runtime};

use crate::{DeviceAiApis, DeviceAiApisExt, Error, Result};

/// Get the AI capabilities available on the current platform.
#[command]
pub async fn get_capabilities<R: Runtime>(app: AppHandle<R>) -> Result<Capabilities> {
    run_blocking(app, |api| api.get_capabilities()).await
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
