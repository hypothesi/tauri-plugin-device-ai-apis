use device_ai::*;
use serde::de::DeserializeOwned;
#[cfg(feature = "speech")]
use tauri::Emitter;
use tauri::{plugin::PluginApi, AppHandle, Runtime};

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<DeviceAiApis<R>> {
    Ok(DeviceAiApis {
        inner: DeviceAi::new(),
        app: app.clone(),
    })
}

/// Access to the device-ai-apis APIs on desktop platforms.
///
/// The Cargo features of this crate select which of them are compiled; a compiled-out one
/// returns [`Error::FeatureNotAvailable`], or [`Error::LlmNotAvailable`] for the language
/// model.
pub struct DeviceAiApis<R: Runtime> {
    inner: DeviceAi,
    /// Emits streaming speech transcripts.
    #[cfg_attr(not(feature = "speech"), allow(dead_code))]
    app: AppHandle<R>,
}

impl<R: Runtime> DeviceAiApis<R> {
    /// Get platform capabilities.
    pub fn get_capabilities(&self) -> crate::Result<Capabilities> {
        Ok(self.inner.capabilities())
    }
}

// The commands and their permissions are the same with any set of features, so each feature
// has a second implementation, used when it is compiled out, that reports it unavailable.

#[cfg(feature = "speech")]
impl<R: Runtime> DeviceAiApis<R> {
    /// Perform one-shot speech recognition.
    pub fn speech_recognize(
        &self,
        options: RecognitionOptions,
    ) -> crate::Result<RecognitionResult> {
        self.inner.speech().recognize(options)
    }

    /// Start streaming speech recognition. Transcripts are emitted as the
    /// `plugin:device-ai-apis:speech-transcript` event.
    pub fn speech_recognize_start(
        &self,
        options: RecognitionOptions,
    ) -> crate::Result<SpeechSessionId> {
        let app = self.app.clone();
        self.inner
            .speech()
            .start_recognition(options, move |event| {
                let _ = app.emit("plugin:device-ai-apis:speech-transcript", &event);
            })
    }

    /// Stop streaming speech recognition.
    pub fn speech_recognize_stop(
        &self,
        session_id: SpeechSessionId,
    ) -> crate::Result<RecognitionResult> {
        self.inner.speech().stop_recognition(session_id)
    }

    /// Synthesize and speak text.
    pub fn speech_synthesize(&self, text: &str, options: SynthesisOptions) -> crate::Result<()> {
        self.inner.speech().speak(text, options)
    }

    /// Get available voices for speech synthesis.
    pub fn speech_get_voices(&self) -> crate::Result<Vec<Voice>> {
        self.inner.speech().voices()
    }
}

#[cfg(not(feature = "speech"))]
impl<R: Runtime> DeviceAiApis<R> {
    pub fn speech_recognize(&self, _: RecognitionOptions) -> crate::Result<RecognitionResult> {
        Err(feature_not_available("speechRecognition"))
    }

    pub fn speech_recognize_start(&self, _: RecognitionOptions) -> crate::Result<SpeechSessionId> {
        Err(feature_not_available("streamingSpeechRecognition"))
    }

    pub fn speech_recognize_stop(&self, _: SpeechSessionId) -> crate::Result<RecognitionResult> {
        Err(feature_not_available("streamingSpeechRecognition"))
    }

    pub fn speech_synthesize(&self, _: &str, _: SynthesisOptions) -> crate::Result<()> {
        Err(feature_not_available("speechSynthesis"))
    }

    pub fn speech_get_voices(&self) -> crate::Result<Vec<Voice>> {
        Err(feature_not_available("speechSynthesis"))
    }
}

#[cfg(feature = "vision")]
impl<R: Runtime> DeviceAiApis<R> {
    /// Recognize text in an image.
    pub fn vision_recognize_text(
        &self,
        image: ImageSource,
        options: OcrOptions,
    ) -> crate::Result<TextRecognitionResult> {
        self.inner.vision().recognize_text(image, options)
    }

    /// Detect barcodes in an image.
    pub fn vision_detect_barcodes(
        &self,
        image: ImageSource,
        options: BarcodeOptions,
    ) -> crate::Result<Vec<Barcode>> {
        self.inner.vision().detect_barcodes(image, options)
    }

    /// Detect faces in an image.
    pub fn vision_detect_faces(
        &self,
        image: ImageSource,
        options: FaceOptions,
    ) -> crate::Result<Vec<Face>> {
        self.inner.vision().detect_faces(image, options)
    }

    /// Classify an image.
    pub fn vision_classify_image(
        &self,
        image: ImageSource,
        options: ClassificationOptions,
    ) -> crate::Result<Vec<Classification>> {
        self.inner.vision().classify_image(image, options)
    }
}

#[cfg(not(feature = "vision"))]
impl<R: Runtime> DeviceAiApis<R> {
    pub fn vision_recognize_text(
        &self,
        _: ImageSource,
        _: OcrOptions,
    ) -> crate::Result<TextRecognitionResult> {
        Err(feature_not_available("textRecognition"))
    }

    pub fn vision_detect_barcodes(
        &self,
        _: ImageSource,
        _: BarcodeOptions,
    ) -> crate::Result<Vec<Barcode>> {
        Err(feature_not_available("barcodeDetection"))
    }

    pub fn vision_detect_faces(&self, _: ImageSource, _: FaceOptions) -> crate::Result<Vec<Face>> {
        Err(feature_not_available("faceDetection"))
    }

    pub fn vision_classify_image(
        &self,
        _: ImageSource,
        _: ClassificationOptions,
    ) -> crate::Result<Vec<Classification>> {
        Err(feature_not_available("imageClassification"))
    }
}

#[cfg(feature = "text")]
impl<R: Runtime> DeviceAiApis<R> {
    /// Identify the language of text.
    pub fn text_identify_language(&self, text: &str) -> crate::Result<LanguageIdentification> {
        self.inner.text().identify_language(text)
    }
}

#[cfg(not(feature = "text"))]
impl<R: Runtime> DeviceAiApis<R> {
    pub fn text_identify_language(&self, _: &str) -> crate::Result<LanguageIdentification> {
        Err(feature_not_available("languageIdentification"))
    }
}

#[cfg(feature = "translation")]
impl<R: Runtime> DeviceAiApis<R> {
    /// Check on-device translation availability between two languages.
    pub fn text_check_translation_availability(
        &self,
        from: &str,
        to: &str,
    ) -> crate::Result<TranslationAvailability> {
        self.inner.text().check_translation_availability(from, to)
    }

    /// Translate text between languages.
    pub fn text_translate(&self, text: &str, from: &str, to: &str) -> crate::Result<Translation> {
        self.inner.text().translate(text, from, to)
    }
}

#[cfg(not(feature = "translation"))]
impl<R: Runtime> DeviceAiApis<R> {
    /// Like the library on a target without translation, reports the pair unsupported.
    pub fn text_check_translation_availability(
        &self,
        from: &str,
        to: &str,
    ) -> crate::Result<TranslationAvailability> {
        Ok(TranslationAvailability {
            status: TranslationStatus::Unsupported,
            source_language: from.to_string(),
            target_language: to.to_string(),
        })
    }

    pub fn text_translate(&self, _: &str, _: &str, _: &str) -> crate::Result<Translation> {
        Err(feature_not_available("translation"))
    }
}

#[cfg(feature = "llm")]
impl<R: Runtime> DeviceAiApis<R> {
    /// Check if on-device language model is available.
    pub fn llm_check_availability(&self) -> crate::Result<LlmAvailability> {
        self.inner.llm().check_availability()
    }

    /// Get language model information.
    pub fn llm_get_model_info(&self) -> crate::Result<LlmModelInfo> {
        self.inner.llm().model_info()
    }

    /// Generate text using the on-device language model.
    pub fn llm_generate(&self, options: LlmGenerateOptions) -> crate::Result<LlmGenerateResult> {
        self.inner.llm().generate(options)
    }

    /// Stream text generation from the on-device language model.
    pub fn llm_generate_stream(
        &self,
        options: LlmGenerateOptions,
        channel: tauri::ipc::Channel<LlmStreamEvent>,
    ) -> crate::Result<()> {
        self.inner.llm().generate_stream(options, move |event| {
            channel.send(event).map_err(stream_channel_error)
        })
    }

    /// Create a multi-turn language model session.
    pub fn llm_create_session(&self, options: LlmSessionOptions) -> crate::Result<LlmSessionId> {
        self.inner.llm().create_session(options)
    }

    /// Send a message in a language model session.
    pub fn llm_session_send(
        &self,
        session_id: LlmSessionId,
        message: String,
    ) -> crate::Result<LlmGenerateResult> {
        self.inner.llm().session_send(session_id, message)
    }

    /// Stream a response in a language model session.
    pub fn llm_session_send_stream(
        &self,
        session_id: LlmSessionId,
        message: String,
        channel: tauri::ipc::Channel<LlmStreamEvent>,
    ) -> crate::Result<()> {
        self.inner
            .llm()
            .session_send_stream(session_id, message, move |event| {
                channel.send(event).map_err(stream_channel_error)
            })
    }

    /// Destroy a language model session.
    pub fn llm_destroy_session(&self, session_id: LlmSessionId) -> crate::Result<()> {
        self.inner.llm().destroy_session(session_id)
    }

    /// Summarize text using the on-device language model.
    pub fn llm_summarize(&self, options: LlmSummarizeOptions) -> crate::Result<LlmSummarizeResult> {
        self.inner.llm().summarize(options)
    }

    /// Rewrite text using the on-device language model.
    pub fn llm_rewrite(&self, options: LlmRewriteOptions) -> crate::Result<LlmRewriteResult> {
        self.inner.llm().rewrite(options)
    }
}

#[cfg(not(feature = "llm"))]
impl<R: Runtime> DeviceAiApis<R> {
    pub fn llm_check_availability(&self) -> crate::Result<LlmAvailability> {
        Ok(LlmAvailability {
            available: false,
            reason: Some(LLM_DISABLED_REASON.to_string()),
        })
    }

    pub fn llm_get_model_info(&self) -> crate::Result<LlmModelInfo> {
        Err(llm_disabled())
    }

    pub fn llm_generate(&self, _: LlmGenerateOptions) -> crate::Result<LlmGenerateResult> {
        Err(llm_disabled())
    }

    pub fn llm_generate_stream(
        &self,
        _: LlmGenerateOptions,
        _: tauri::ipc::Channel<LlmStreamEvent>,
    ) -> crate::Result<()> {
        Err(llm_disabled())
    }

    pub fn llm_create_session(&self, _: LlmSessionOptions) -> crate::Result<LlmSessionId> {
        Err(llm_disabled())
    }

    pub fn llm_session_send(&self, _: LlmSessionId, _: String) -> crate::Result<LlmGenerateResult> {
        Err(llm_disabled())
    }

    pub fn llm_session_send_stream(
        &self,
        _: LlmSessionId,
        _: String,
        _: tauri::ipc::Channel<LlmStreamEvent>,
    ) -> crate::Result<()> {
        Err(llm_disabled())
    }

    pub fn llm_destroy_session(&self, _: LlmSessionId) -> crate::Result<()> {
        Err(llm_disabled())
    }

    pub fn llm_summarize(&self, _: LlmSummarizeOptions) -> crate::Result<LlmSummarizeResult> {
        Err(llm_disabled())
    }

    pub fn llm_rewrite(&self, _: LlmRewriteOptions) -> crate::Result<LlmRewriteResult> {
        Err(llm_disabled())
    }
}

#[cfg(not(all(
    feature = "speech",
    feature = "vision",
    feature = "text",
    feature = "translation"
)))]
fn feature_not_available(feature: &str) -> Error {
    Error::FeatureNotAvailable {
        feature: feature.to_string(),
    }
}

#[cfg(not(feature = "llm"))]
const LLM_DISABLED_REASON: &str = "The llm feature of tauri-plugin-device-ai-apis is disabled";

#[cfg(not(feature = "llm"))]
fn llm_disabled() -> Error {
    Error::LlmNotAvailable {
        reason: LLM_DISABLED_REASON.to_string(),
    }
}

#[cfg(feature = "llm")]
fn stream_channel_error(error: impl std::fmt::Display) -> Error {
    Error::LlmGenerationFailed {
        message: format!("Failed to emit streaming event: {error}"),
    }
}
