//! # tauri-plugin-device-ai-apis
//!
//! A Tauri plugin that provides cross-platform access to device-native AI capabilities
//! including speech recognition, text-to-speech, vision (OCR, barcode, face detection),
//! natural language processing, and on-device language models.
//!
//! ## Features
//!
//! - **Speech Recognition**: Convert speech to text using platform-native APIs
//! - **Speech Synthesis**: Text-to-speech with voice selection
//! - **Vision**: OCR, barcode/QR detection, face detection, image classification
//! - **Text Processing**: Language identification, translation (where available)
//! - **Language Model**: On-device text generation, streaming, multi-turn sessions,
//!   summarization, and rewriting (macOS 26+, iOS 26+)
//!
//! ## Platform Support
//!
//! | Feature                        | macOS | iOS  | Android | Windows | Web     |
//! |--------------------------------|-------|------|---------|---------|---------|
//! | Speech recognition             | Yes   | Yes  | Yes     | Yes     | Partial |
//! | Streaming speech recognition   | Yes   | Yes  | No      | No      | Partial |
//! | Speech synthesis               | Yes   | Yes  | Yes     | Yes     | Yes     |
//! | Text recognition (OCR)         | Yes   | Yes  | Yes     | Yes     | No      |
//! | Barcode detection              | Yes   | Yes  | Yes     | No      | Partial |
//! | Face detection                 | Yes   | Yes  | Yes     | No      | No      |
//! | Image classification           | Yes   | Yes  | Yes     | No      | No      |
//! | Language identification        | Yes   | Yes  | Yes     | No      | No      |
//! | Translation                    | 26+   | 26+  | No      | No      | No      |
//! | Language model                 | 26+   | 26+  | No      | No      | No      |
//!
//! "26+" requires macOS 26 or iOS 26. "Partial" means the browser fallback works only
//! where the browser implements the Web Speech API or the Barcode Detection API.
//!
//! ## Cargo features
//!
//! All five features are enabled by default, and each one enables the `device-ai` feature
//! of the same name:
//!
//! | Feature | Commands |
//! |---------|----------|
//! | `speech` | `speech_*`: speech recognition and speech synthesis |
//! | `vision` | `vision_*`: OCR, barcode detection, face detection, image classification |
//! | `text` | `text_identify_language` |
//! | `translation` | `text_translate` and `text_check_translation_availability` |
//! | `llm` | `llm_*`: the on-device language model |
//!
//! The features affect desktop builds only. On iOS and Android the native plugins always
//! include every feature.
//!
//! Every command and permission exists with any set of features. On desktop, a command for
//! a compiled-out feature returns `FEATURE_NOT_AVAILABLE`, an `llm_*` command returns
//! `LLM_NOT_AVAILABLE`, `llm_check_availability` returns `available: false` with a reason,
//! `text_check_translation_availability` returns the status `unsupported`, and
//! `get_capabilities` reports the feature unavailable.
//!
//! On macOS, `translation` and `llm` compile Swift bridges that link Translation,
//! FoundationModels and the Swift runtime. Without both features, no Swift is compiled:
//!
//! ```toml
//! [dependencies]
//! tauri-plugin-device-ai-apis = { version = "0.3", default-features = false, features = ["speech", "vision", "text"] }
//! ```

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

pub use device_ai::*;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

mod commands;
#[cfg(any(mobile, test))]
mod error;

#[cfg(desktop)]
use desktop::DeviceAiApis;
#[cfg(mobile)]
use mobile::DeviceAiApis;

/// Extensions to [`tauri::App`], [`tauri::AppHandle`] and [`tauri::Window`] to access the device-ai-apis APIs.
pub trait DeviceAiApisExt<R: Runtime> {
    fn device_ai_apis(&self) -> &DeviceAiApis<R>;
}

impl<R: Runtime, T: Manager<R>> DeviceAiApisExt<R> for T {
    fn device_ai_apis(&self) -> &DeviceAiApis<R> {
        self.state::<DeviceAiApis<R>>().inner()
    }
}

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("device-ai-apis")
        .invoke_handler(tauri::generate_handler![
            // Capabilities
            commands::get_capabilities,
            // Speech
            commands::speech_recognize,
            commands::speech_recognize_start,
            commands::speech_recognize_stop,
            commands::speech_synthesize,
            commands::speech_get_voices,
            // Vision
            commands::vision_recognize_text,
            commands::vision_detect_barcodes,
            commands::vision_detect_faces,
            commands::vision_classify_image,
            // Text
            commands::text_identify_language,
            commands::text_check_translation_availability,
            commands::text_translate,
            // LLM
            commands::llm_check_availability,
            commands::llm_get_model_info,
            commands::llm_generate,
            commands::llm_generate_stream,
            commands::llm_create_session,
            commands::llm_session_send,
            commands::llm_session_send_stream,
            commands::llm_destroy_session,
            commands::llm_summarize,
            commands::llm_rewrite,
        ])
        .setup(|app, api| {
            #[cfg(mobile)]
            let device_ai_apis = mobile::init(app, api)?;
            #[cfg(desktop)]
            let device_ai_apis = desktop::init(app, api)?;
            app.manage(device_ai_apis);
            Ok(())
        })
        .build()
}
