use device_ai::*;
use serde::de::{DeserializeOwned, IgnoredAny};
use tauri::{
    ipc::Channel,
    plugin::{mobile::PluginInvokeError, PluginApi, PluginHandle},
    AppHandle, Emitter, Runtime,
};

use crate::error::from_native_rejection;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_device_ai_apis);

// initializes the Kotlin or Swift plugin classes
pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> crate::Result<DeviceAiApis<R>> {
    // register_*_plugin returns PluginInvokeError, which is not directly
    // convertible into device_ai::Error, so apply the shared mapper.
    #[cfg(target_os = "android")]
    let handle = api
        .register_android_plugin("com.hypothesi.device_ai_apis", "DeviceAiPlugin")
        .map_err(mobile_invoke_error)?;
    #[cfg(target_os = "ios")]
    let handle = api
        .register_ios_plugin(init_plugin_device_ai_apis)
        .map_err(mobile_invoke_error)?;
    Ok(DeviceAiApis {
        handle,
        app: app.clone(),
    })
}

/// Access to the device-ai-apis APIs on mobile platforms.
pub struct DeviceAiApis<R: Runtime> {
    handle: PluginHandle<R>,
    app: AppHandle<R>,
}

fn mobile_invoke_error(error: PluginInvokeError) -> Error {
    match error {
        PluginInvokeError::InvokeRejected(response) => {
            from_native_rejection(response.code.as_deref(), response.message)
        }
        error => Error::Platform(error.to_string()),
    }
}

#[cfg(target_os = "android")]
const LLM_UNAVAILABLE_ON_ANDROID: &str = "No on-device language model is available on Android";

// Forwards each native stream message to the JavaScript channel. A message that does not
// parse becomes an error event so the caller is not left waiting for a `done` event.
fn llm_stream_relay(on_event: Channel<LlmStreamEvent>) -> Channel<LlmStreamEvent> {
    Channel::new(move |body| {
        let event = body
            .deserialize::<LlmStreamEvent>()
            .unwrap_or_else(|error| LlmStreamEvent::Error {
                message: format!("Invalid stream event from the native plugin: {error}"),
            });
        on_event.send(event)
    })
}

impl<R: Runtime> DeviceAiApis<R> {
    // =========================================================================
    // Capabilities
    // =========================================================================

    /// Get the AI capabilities that the native plugin detects on this device.
    pub fn get_capabilities(&self) -> crate::Result<Capabilities> {
        self.handle
            .run_mobile_plugin("getCapabilities", ())
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Speech Recognition
    // =========================================================================

    /// Perform one-shot speech recognition.
    pub fn speech_recognize(
        &self,
        options: RecognitionOptions,
    ) -> crate::Result<RecognitionResult> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            options: RecognitionOptions,
        }
        self.handle
            .run_mobile_plugin("speechRecognize", Args { options })
            .map_err(mobile_invoke_error)
    }

    /// Start streaming speech recognition.
    pub fn speech_recognize_start(
        &self,
        options: RecognitionOptions,
    ) -> crate::Result<SpeechSessionId> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            options: RecognitionOptions,
            on_transcript: Channel<SpeechTranscriptEvent>,
        }
        let app = self.app.clone();
        let on_transcript = Channel::new(move |body| {
            let event = body.deserialize::<SpeechTranscriptEvent>()?;
            app.emit("plugin:device-ai-apis:speech-transcript", &event)
        });
        self.handle
            .run_mobile_plugin(
                "speechRecognizeStart",
                Args {
                    options,
                    on_transcript,
                },
            )
            .map_err(mobile_invoke_error)
    }

    /// Stop streaming speech recognition.
    pub fn speech_recognize_stop(
        &self,
        session_id: SpeechSessionId,
    ) -> crate::Result<RecognitionResult> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            session_id: SpeechSessionId,
        }
        self.handle
            .run_mobile_plugin("speechRecognizeStop", Args { session_id })
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Speech Synthesis
    // =========================================================================

    /// Synthesize and speak text.
    pub fn speech_synthesize(&self, text: &str, options: SynthesisOptions) -> crate::Result<()> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args<'a> {
            text: &'a str,
            options: SynthesisOptions,
        }
        self.handle
            .run_mobile_plugin::<IgnoredAny>("speechSynthesize", Args { text, options })
            .map(|_| ())
            .map_err(mobile_invoke_error)
    }

    /// Get available voices for speech synthesis.
    pub fn speech_get_voices(&self) -> crate::Result<Vec<Voice>> {
        self.handle
            .run_mobile_plugin("speechGetVoices", ())
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Vision - Text Recognition
    // =========================================================================

    /// Recognize text in an image.
    pub fn vision_recognize_text(
        &self,
        image: ImageSource,
        options: OcrOptions,
    ) -> crate::Result<TextRecognitionResult> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            image: ImageSource,
            options: OcrOptions,
        }
        self.handle
            .run_mobile_plugin("visionRecognizeText", Args { image, options })
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Vision - Barcode Detection
    // =========================================================================

    /// Detect barcodes in an image.
    pub fn vision_detect_barcodes(
        &self,
        image: ImageSource,
        options: BarcodeOptions,
    ) -> crate::Result<Vec<Barcode>> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            image: ImageSource,
            options: BarcodeOptions,
        }
        self.handle
            .run_mobile_plugin("visionDetectBarcodes", Args { image, options })
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Vision - Face Detection
    // =========================================================================

    /// Detect faces in an image.
    pub fn vision_detect_faces(
        &self,
        image: ImageSource,
        options: FaceOptions,
    ) -> crate::Result<Vec<Face>> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            image: ImageSource,
            options: FaceOptions,
        }
        self.handle
            .run_mobile_plugin("visionDetectFaces", Args { image, options })
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Vision - Image Classification
    // =========================================================================

    /// Classify an image.
    pub fn vision_classify_image(
        &self,
        image: ImageSource,
        options: ClassificationOptions,
    ) -> crate::Result<Vec<Classification>> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            image: ImageSource,
            options: ClassificationOptions,
        }
        self.handle
            .run_mobile_plugin("visionClassifyImage", Args { image, options })
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Text Processing
    // =========================================================================

    /// Identify the language of text.
    pub fn text_identify_language(&self, text: &str) -> crate::Result<LanguageIdentification> {
        #[derive(serde::Serialize)]
        struct Args<'a> {
            text: &'a str,
        }
        self.handle
            .run_mobile_plugin("textIdentifyLanguage", Args { text })
            .map_err(mobile_invoke_error)
    }

    /// Check translation availability between two languages.
    pub fn text_check_translation_availability(
        &self,
        from: &str,
        to: &str,
    ) -> crate::Result<TranslationAvailability> {
        #[derive(serde::Serialize)]
        struct Args<'a> {
            from: &'a str,
            to: &'a str,
        }
        self.handle
            .run_mobile_plugin("textCheckTranslationAvailability", Args { from, to })
            .map_err(mobile_invoke_error)
    }

    /// Translate text between languages.
    pub fn text_translate(&self, text: &str, from: &str, to: &str) -> crate::Result<Translation> {
        #[derive(serde::Serialize)]
        struct Args<'a> {
            text: &'a str,
            from: &'a str,
            to: &'a str,
        }
        self.handle
            .run_mobile_plugin("textTranslate", Args { text, from, to })
            .map_err(mobile_invoke_error)
    }

    // =========================================================================
    // Language Model
    // =========================================================================

    /// Check if on-device language model is available.
    pub fn llm_check_availability(&self) -> crate::Result<LlmAvailability> {
        #[cfg(target_os = "android")]
        {
            Ok(LlmAvailability {
                available: false,
                reason: Some(LLM_UNAVAILABLE_ON_ANDROID.to_string()),
            })
        }
        #[cfg(target_os = "ios")]
        {
            self.run_llm_plugin("llmCheckAvailability", ())
        }
    }

    /// Get language model information.
    pub fn llm_get_model_info(&self) -> crate::Result<LlmModelInfo> {
        self.run_llm_plugin("llmGetModelInfo", ())
    }

    /// Generate text using the on-device language model.
    pub fn llm_generate(&self, options: LlmGenerateOptions) -> crate::Result<LlmGenerateResult> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            options: LlmGenerateOptions,
        }
        self.run_llm_plugin("llmGenerate", Args { options })
    }

    /// Stream text generation from the on-device language model.
    pub fn llm_generate_stream(
        &self,
        options: LlmGenerateOptions,
        on_event: Channel<LlmStreamEvent>,
    ) -> crate::Result<()> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            options: LlmGenerateOptions,
            on_event: Channel<LlmStreamEvent>,
        }
        self.run_llm_plugin::<IgnoredAny>(
            "llmGenerateStream",
            Args {
                options,
                on_event: llm_stream_relay(on_event),
            },
        )
        .map(|_| ())
    }

    /// Create a multi-turn language model session.
    pub fn llm_create_session(&self, options: LlmSessionOptions) -> crate::Result<LlmSessionId> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            options: LlmSessionOptions,
        }
        self.run_llm_plugin("llmCreateSession", Args { options })
    }

    /// Send a message in a language model session.
    pub fn llm_session_send(
        &self,
        session_id: LlmSessionId,
        message: String,
    ) -> crate::Result<LlmGenerateResult> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            session_id: LlmSessionId,
            message: String,
        }
        self.run_llm_plugin(
            "llmSessionSend",
            Args {
                session_id,
                message,
            },
        )
    }

    /// Stream a response in a language model session.
    pub fn llm_session_send_stream(
        &self,
        session_id: LlmSessionId,
        message: String,
        on_event: Channel<LlmStreamEvent>,
    ) -> crate::Result<()> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            session_id: LlmSessionId,
            message: String,
            on_event: Channel<LlmStreamEvent>,
        }
        self.run_llm_plugin::<IgnoredAny>(
            "llmSessionSendStream",
            Args {
                session_id,
                message,
                on_event: llm_stream_relay(on_event),
            },
        )
        .map(|_| ())
    }

    /// Destroy a language model session.
    pub fn llm_destroy_session(&self, session_id: LlmSessionId) -> crate::Result<()> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            session_id: LlmSessionId,
        }
        self.run_llm_plugin::<IgnoredAny>("llmDestroySession", Args { session_id })
            .map(|_| ())
    }

    /// Summarize text using the on-device language model.
    pub fn llm_summarize(&self, options: LlmSummarizeOptions) -> crate::Result<LlmSummarizeResult> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            options: LlmSummarizeOptions,
        }
        self.run_llm_plugin("llmSummarize", Args { options })
    }

    /// Rewrite text using the on-device language model.
    pub fn llm_rewrite(&self, options: LlmRewriteOptions) -> crate::Result<LlmRewriteResult> {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            options: LlmRewriteOptions,
        }
        self.run_llm_plugin("llmRewrite", Args { options })
    }

    // The Kotlin plugin has no language model commands.
    #[cfg(target_os = "android")]
    fn run_llm_plugin<T: DeserializeOwned>(
        &self,
        _command: &str,
        _payload: impl serde::Serialize,
    ) -> crate::Result<T> {
        Err(Error::LlmNotAvailable {
            reason: LLM_UNAVAILABLE_ON_ANDROID.to_string(),
        })
    }

    #[cfg(target_os = "ios")]
    fn run_llm_plugin<T: DeserializeOwned>(
        &self,
        command: &str,
        payload: impl serde::Serialize,
    ) -> crate::Result<T> {
        self.handle
            .run_mobile_plugin(command, payload)
            .map_err(mobile_invoke_error)
    }
}
