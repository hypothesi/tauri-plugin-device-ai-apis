//! Cross-platform access to native, on-device AI APIs.
//!
//! This crate provides Rust-first access to platform-native speech recognition, speech
//! synthesis, OCR, biometric detection, and local language model APIs. Backends exist for
//! macOS and Windows.
//!
//! ## Platform support
//!
//! * **macOS:** all features. The language model needs macOS 26 and Apple Intelligence.
//!   Translation needs macOS 26.
//! * **Windows:** microphone speech recognition, speech synthesis (synthesizes but does not
//!   play audio yet), and OCR. The language model is a stub: availability checks return
//!   `Ok` with `available: false` and every other LLM call returns
//!   [`Error::LlmNotAvailable`]. Everything else returns [`Error::FeatureNotAvailable`].
//! * **Other targets, including iOS and Android:** this crate has no backend. Mobile apps
//!   use the Tauri plugin's own bridge. [`DeviceAi::capabilities`] reports every feature
//!   unavailable, [`Llm::check_availability`] and [`Text::check_translation_availability`]
//!   return `Ok` (unavailable and unsupported), LLM calls return
//!   [`Error::LlmNotAvailable`], and every other call returns
//!   [`Error::FeatureNotAvailable`].
//!
//! ## Quick start
//!
//! ```no_run
//! use device_ai::{DeviceAi, ImageSource, OcrOptions};
//!
//! fn main() -> device_ai::Result<()> {
//!     let ai = DeviceAi::new();
//!
//!     // Check what's available on this platform
//!     let caps = ai.capabilities();
//!     println!("speech recognition: {}", caps.speech_recognition.available);
//!     println!("OCR: {}", caps.text_recognition.available);
//!
//! # #[cfg(feature = "vision")] {
//!     // Run OCR on an image
//!     let result = ai.vision().recognize_text(
//!         ImageSource::from_path("receipt.png"),
//!         OcrOptions::new(),
//!     )?;
//!     println!("recognized: {}", result.text);
//! # }
//!
//!     Ok(())
//! }
//! ```
//!
//! ## Cargo features
//!
//! All five features are enabled by default. Disable the default features and list the ones
//! you need:
//!
//! ```toml
//! [dependencies]
//! device-ai = { version = "0.3", default-features = false, features = ["speech", "vision"] }
//! ```
//!
//! | Feature | Enables | macOS frameworks |
//! |---------|---------|------------------|
//! | `speech` | [`DeviceAi::speech`]: speech recognition and speech synthesis | Speech, AVFoundation, AVFAudio |
//! | `vision` | [`DeviceAi::vision`]: OCR, barcode detection, face detection, image classification | Vision, Core Image |
//! | `text` | [`Text::identify_language`] | NaturalLanguage |
//! | `translation` | [`Text::translate`] and [`Text::check_translation_availability`] | Translation, through a Swift bridge |
//! | `llm` | [`DeviceAi::llm`]: the on-device language model | FoundationModels, through a Swift bridge |
//!
//! [`DeviceAi::text`] exists when `text` or `translation` is enabled. A disabled feature
//! removes its methods, its backend code, and its platform dependencies, and
//! [`DeviceAi::capabilities`] reports it unavailable. The model types and [`Error`] stay
//! available with any set of features.
//!
//! The Swift bridges are compiled for macOS 26 and link the Swift runtime. A build without
//! `translation` and `llm` compiles no Swift and links neither FoundationModels nor
//! Translation.

mod capabilities;
mod error;
mod models;
#[cfg(any(all(target_os = "macos", feature = "speech"), test))]
mod speech_live_ctrl;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "windows")]
mod windows;

pub use capabilities::get_platform_capabilities;
pub use error::{Error, ErrorDetails, Result};
pub use models::*;

#[cfg(all(feature = "llm", not(any(target_os = "macos", target_os = "windows"))))]
const LANGUAGE_MODEL_UNAVAILABLE_REASON: &str = "Language model not available on this platform";

/// Entry point for the device AI library.
///
/// # Quick start
///
/// ```no_run
/// use device_ai::DeviceAi;
///
/// fn main() -> device_ai::Result<()> {
///     let ai = DeviceAi::new();
///     let caps = ai.capabilities();
///
///     println!("speech recognition: {}", caps.speech_recognition.available);
///     println!("OCR: {}", caps.text_recognition.available);
///     Ok(())
/// }
/// ```
#[derive(Debug, Default, Clone, Copy)]
pub struct DeviceAi;

impl DeviceAi {
    /// Create a new client for the current target platform.
    pub const fn new() -> Self {
        Self
    }

    /// Get the capabilities available on the current platform.
    ///
    /// Returns a [`Capabilities`] struct indicating which AI features are available,
    /// whether they run on-device, and if they require user permission.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use device_ai::DeviceAi;
    ///
    /// fn main() -> device_ai::Result<()> {
    ///     let ai = DeviceAi::new();
    ///     let caps = ai.capabilities();
    ///
    ///     if caps.speech_recognition.available {
    ///         println!("speech is available on-device: {}", caps.speech_recognition.on_device);
    ///         println!("requires permission: {}", caps.speech_recognition.requires_permission);
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub fn capabilities(&self) -> Capabilities {
        capabilities::get_platform_capabilities()
    }

    /// Access speech-related APIs.
    ///
    /// Provides speech recognition and speech synthesis capabilities.
    #[cfg(feature = "speech")]
    pub fn speech(&self) -> Speech<'_> {
        Speech(self)
    }

    /// Access vision-related APIs.
    ///
    /// Provides OCR, barcode detection, face detection, and image classification.
    #[cfg(feature = "vision")]
    pub fn vision(&self) -> Vision<'_> {
        Vision(self)
    }

    /// Access text-related APIs.
    ///
    /// Provides language identification (feature `text`) and translation (feature
    /// `translation`).
    #[cfg(any(feature = "text", feature = "translation"))]
    pub fn text(&self) -> Text<'_> {
        Text(self)
    }

    /// Access language-model APIs.
    ///
    /// Provides on-device LLM generation, summarization, and rewriting (macOS only).
    #[cfg(feature = "llm")]
    pub fn llm(&self) -> Llm<'_> {
        Llm(self)
    }
}

/// Speech-related APIs.
///
/// Provides access to speech recognition and speech synthesis capabilities.
///
/// # Example
///
/// ```no_run
/// use device_ai::{DeviceAi, RecognitionOptions, SynthesisOptions};
///
/// fn main() -> device_ai::Result<()> {
///     let ai = DeviceAi::new();
///
///     // Get available voices for synthesis
///     let voices = ai.speech().voices()?;
///     for voice in voices.iter().take(3) {
///         println!("{} ({})", voice.name, voice.language);
///     }
///
///     // Synthesize speech (plays audio on macOS)
///     ai.speech().speak("Hello, world!", SynthesisOptions::new())?;
///     Ok(())
/// }
/// ```
#[cfg(feature = "speech")]
pub struct Speech<'a>(&'a DeviceAi);

#[cfg(feature = "speech")]
impl Speech<'_> {
    /// Perform one-shot speech recognition.
    ///
    /// Converts audio to text. On Windows only the microphone is supported, and a file,
    /// base64, or bytes source returns [`Error::FeatureNotAvailable`]. Windows uses
    /// Microsoft's online dictation service, so it needs the "Online speech recognition"
    /// privacy setting as well as microphone access.
    ///
    /// On macOS the audio source can be the microphone, a file path, base64 data, or bytes.
    /// `language` defaults to the user's language. The call blocks until the recognizer
    /// returns, and can be made from any thread, including the main thread of a process
    /// without a run loop.
    ///
    /// * A file is recognized as a whole; in-memory audio is written to a temporary file
    ///   whose extension matches its format (WAV, AIFF, CAF, FLAC, M4A or MP3), which is
    ///   deleted afterwards. The result carries up to three alternative transcriptions.
    /// * The microphone listens until the speaker pauses (1.2 s), with a 30 s cap per
    ///   utterance. With `continuous`, it keeps listening for further utterances until one
    ///   hears no speech for 8 s, and returns them joined. Only one microphone recognition
    ///   can run at a time; a second one fails with [`Error::SpeechRecognitionFailed`].
    ///
    /// Errors: [`Error::PermissionDenied`], or [`Error::PermissionRequired`] when the
    /// prompt was not answered or cannot be shown, with `permission` set to
    /// `"speech_recognition"` or `"microphone"`. macOS only shows the prompt to an app
    /// whose Info.plist has `NSSpeechRecognitionUsageDescription` (and
    /// `NSMicrophoneUsageDescription` for the microphone), and terminates any other process
    /// that asks, so without the key this returns the error instead of asking. Other
    /// errors: [`Error::LanguageNotSupported`]; [`Error::NoSpeechDetected`];
    /// [`Error::FeatureNotAvailable`] when the recognizer is unavailable or there is no
    /// audio input device; [`Error::Io`] for an unreadable file; [`Error::InvalidArgument`]
    /// for invalid base64.
    ///
    /// Speech runs on-device when
    /// [`Capabilities::speech_recognition`](crate::Capabilities)`.on_device` is true for
    /// the language, but this crate does not require it, so Speech may still send audio to
    /// Apple's servers.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use device_ai::{DeviceAi, RecognitionOptions, AudioSource};
    ///
    /// fn main() -> device_ai::Result<()> {
    ///     let ai = DeviceAi::new();
    ///
    ///     // Recognize from a file
    ///     let result = ai.speech().recognize(
    ///         RecognitionOptions::new().with_audio_source(AudioSource::from_path("audio.wav")),
    ///     )?;
    ///     println!("recognized: {}", result.text);
    ///     Ok(())
    /// }
    /// ```
    pub fn recognize(&self, options: RecognitionOptions) -> Result<RecognitionResult> {
        let _ = self.0;

        #[cfg(target_os = "windows")]
        {
            windows::speech_recognize(options)
        }
        #[cfg(target_os = "macos")]
        {
            macos::speech_recognize(options)
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let _ = options;

            Err(feature_not_available("speechRecognition"))
        }
    }

    /// Start streaming speech recognition from the microphone.
    ///
    /// Returns once the microphone is listening (after any permission prompt), with a
    /// session ID for [`stop_recognition`](Self::stop_recognition). `on_transcript` runs on
    /// a background thread for each final transcript, and for each partial transcript when
    /// `options.interim_results` is true. Only the microphone is supported; another audio
    /// source returns [`Error::InvalidArgument`].
    ///
    /// The session follows the microphone rules of [`recognize`](Self::recognize),
    /// including `continuous`, and ends by itself on silence, no speech, or an error. When
    /// it ends with an error, `on_transcript` receives an empty final transcript, and
    /// [`stop_recognition`](Self::stop_recognition) returns the error. Implemented on macOS
    /// only; other targets return [`Error::FeatureNotAvailable`].
    ///
    /// # Example
    ///
    /// ```no_run
    /// use device_ai::{DeviceAi, RecognitionOptions};
    ///
    /// fn main() -> device_ai::Result<()> {
    ///     let ai = DeviceAi::new();
    ///     let session_id = ai.speech().start_recognition(
    ///         RecognitionOptions::new().interim_results(true),
    ///         |event| println!("{} (final: {})", event.text, event.is_final),
    ///     )?;
    ///
    ///     std::thread::sleep(std::time::Duration::from_secs(5));
    ///     let result = ai.speech().stop_recognition(session_id)?;
    ///     println!("recognized: {}", result.text);
    ///     Ok(())
    /// }
    /// ```
    pub fn start_recognition<F>(
        &self,
        options: RecognitionOptions,
        on_transcript: F,
    ) -> Result<SpeechSessionId>
    where
        F: FnMut(SpeechTranscriptEvent) + Send + 'static,
    {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::speech_recognize_start(options, on_transcript)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (options, on_transcript);
            Err(feature_not_available("streamingSpeechRecognition"))
        }
    }

    /// Stop streaming speech recognition.
    ///
    /// Stops listening and waits up to about 12 seconds for the recognizer's final result
    /// for what it heard. If the session already ended by itself, returns how it ended. An
    /// unknown or already stopped session returns [`Error::InvalidSessionId`]. Implemented
    /// on macOS only; other targets return [`Error::FeatureNotAvailable`].
    pub fn stop_recognition(&self, session_id: SpeechSessionId) -> Result<RecognitionResult> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::speech_recognize_stop(session_id)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = session_id;
            Err(feature_not_available("streamingSpeechRecognition"))
        }
    }

    /// Synthesize and play text as speech.
    ///
    /// Converts text to audio and plays it. On Windows, synthesizes but does not play audio
    /// yet.
    ///
    /// On macOS, plays through the default audio output with `AVSpeechSynthesizer` and
    /// returns when speech has finished. `rate` multiplies the default rate (clamped to the
    /// system's range), `pitch` is clamped to 0.5 to 2.0, and `volume` to 0.0 to 1.0. An
    /// unknown `voice` ID returns [`Error::InvalidArgument`].
    pub fn speak(&self, text: &str, options: SynthesisOptions) -> Result<()> {
        let _ = self.0;

        #[cfg(target_os = "windows")]
        {
            windows::speech_synthesize(text, options)
        }
        #[cfg(target_os = "macos")]
        {
            macos::speech_synthesize(text, options)
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let _ = (text, options);

            Err(feature_not_available("speechSynthesis"))
        }
    }

    /// Get available voices for speech synthesis.
    ///
    /// Returns a list of voices installed on the system. On macOS, `language` is a BCP-47
    /// tag such as `en-US`, and exactly one voice, the system voice for the user's language,
    /// has `is_default` set.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use device_ai::DeviceAi;
    ///
    /// fn main() -> device_ai::Result<()> {
    ///     let ai = DeviceAi::new();
    ///     let voices = ai.speech().voices()?;
    ///
    ///     // Find English voices
    ///     let en_voices: Vec<_> = voices.iter()
    ///         .filter(|v| v.language.starts_with("en"))
    ///         .collect();
    ///     println!("{} English voices available", en_voices.len());
    ///     Ok(())
    /// }
    /// ```
    pub fn voices(&self) -> Result<Vec<Voice>> {
        let _ = self.0;

        #[cfg(target_os = "windows")]
        {
            windows::speech_get_voices()
        }
        #[cfg(target_os = "macos")]
        {
            macos::speech_get_voices()
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Err(feature_not_available("speechSynthesis"))
        }
    }
}

/// Vision-related APIs.
///
/// Provides access to OCR, barcode detection, face detection, and image classification.
///
/// On macOS, every call reads the image's EXIF orientation and reports coordinates
/// relative to the image as it is displayed. An image that cannot be decoded returns
/// [`Error::InvalidImageData`], and an unreadable file returns [`Error::Io`].
///
/// # Example
///
/// ```no_run
/// use device_ai::{DeviceAi, ImageSource, OcrOptions};
///
/// fn main() -> device_ai::Result<()> {
///     let ai = DeviceAi::new();
///
///     let result = ai.vision().recognize_text(
///         ImageSource::from_path("receipt.png"),
///         OcrOptions::new(),
///     )?;
///     println!("recognized: {}", result.text);
///     Ok(())
/// }
/// ```
#[cfg(feature = "vision")]
pub struct Vision<'a>(&'a DeviceAi);

#[cfg(feature = "vision")]
impl Vision<'_> {
    /// Recognize text in an image (OCR).
    ///
    /// Extracts text from an image. Each block is one recognized line. Bounding boxes are
    /// normalized (0.0 to 1.0) with a top-left origin. Available on macOS and Windows.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use device_ai::{DeviceAi, ImageSource, OcrOptions};
    ///
    /// fn main() -> device_ai::Result<()> {
    ///     let ai = DeviceAi::new();
    ///
    ///     let result = ai.vision().recognize_text(
    ///         ImageSource::from_path("document.png"),
    ///         OcrOptions::new().with_language("en-US"),
    ///     )?;
    ///     println!("found {} lines", result.blocks.len());
    ///     Ok(())
    /// }
    /// ```
    pub fn recognize_text(
        &self,
        image: ImageSource,
        options: OcrOptions,
    ) -> Result<TextRecognitionResult> {
        let _ = self.0;

        #[cfg(target_os = "windows")]
        {
            windows::vision_recognize_text(image, options)
        }
        #[cfg(target_os = "macos")]
        {
            macos::vision_recognize_text(image, options)
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let _ = (image, options);

            Err(feature_not_available("textRecognition"))
        }
    }

    /// Detect barcodes in an image.
    ///
    /// Detects and decodes barcodes and QR codes. Currently only available on macOS.
    ///
    /// When `options.formats` is not empty, only those formats are returned. Symbologies
    /// without a [`BarcodeFormat`] are returned as [`BarcodeFormat::Unknown`]; micro QR and
    /// micro PDF417 codes are returned as QR and PDF417. An EAN-13 code that starts with 0
    /// is returned as [`BarcodeFormat::UpcA`] with its 12-digit value.
    pub fn detect_barcodes(
        &self,
        image: ImageSource,
        options: BarcodeOptions,
    ) -> Result<Vec<Barcode>> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::vision_detect_barcodes(image, options)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (image, options);

            Err(feature_not_available("barcodeDetection"))
        }
    }

    /// Detect faces in an image.
    ///
    /// Detects faces with optional landmarks and attributes. Currently only available on macOS.
    ///
    /// Bounding boxes and landmark points are normalized (0.0 to 1.0) to the whole upright
    /// image, with a top-left origin. `roll_angle` and `yaw_angle` are in degrees, and
    /// `None` when Vision does not estimate them. On macOS the attributes come from Core
    /// Image, which reports yes/no flags, so each probability is 0.0 or 1.0; a face that
    /// Core Image does not find has no attributes.
    pub fn detect_faces(&self, image: ImageSource, options: FaceOptions) -> Result<Vec<Face>> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::vision_detect_faces(image, options)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (image, options);

            Err(feature_not_available("faceDetection"))
        }
    }

    /// Classify an image.
    ///
    /// Classifies an image into categories, most confident first. Currently only available
    /// on macOS, where `max_results` defaults to 10 and `min_confidence` to 0.1.
    pub fn classify_image(
        &self,
        image: ImageSource,
        options: ClassificationOptions,
    ) -> Result<Vec<Classification>> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::vision_classify_image(image, options)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (image, options);

            Err(feature_not_available("imageClassification"))
        }
    }
}

/// Text-related APIs.
///
/// Provides access to language identification (feature `text`) and translation (feature
/// `translation`).
#[cfg(any(feature = "text", feature = "translation"))]
pub struct Text<'a>(&'a DeviceAi);

#[cfg(any(feature = "text", feature = "translation"))]
impl Text<'_> {
    /// Identify the language of text.
    ///
    /// Detects the most likely language for the given text. Currently only available on macOS.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use device_ai::DeviceAi;
    ///
    /// fn main() -> device_ai::Result<()> {
    ///     let ai = DeviceAi::new();
    ///
    ///     let result = ai.text().identify_language("Hello world")?;
    ///     println!("detected: {} (confidence: {})", result.language, result.confidence);
    ///     Ok(())
    /// }
    /// ```
    #[cfg(feature = "text")]
    pub fn identify_language(&self, text: &str) -> Result<LanguageIdentification> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::text_identify_language(text)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = text;

            Err(feature_not_available("languageIdentification"))
        }
    }

    /// Check translation availability between two languages.
    ///
    /// Never returns an error for an unsupported target: the status is then
    /// [`TranslationStatus::Unsupported`].
    #[cfg(feature = "translation")]
    pub fn check_translation_availability(
        &self,
        from: &str,
        to: &str,
    ) -> Result<TranslationAvailability> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::text_check_translation_availability(from, to)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (from, to);
            Ok(TranslationAvailability {
                status: TranslationStatus::Unsupported,
                source_language: from.to_string(),
                target_language: to.to_string(),
            })
        }
    }

    /// Translate text between languages.
    ///
    /// Uses Apple's on-device translation. Requires macOS 26; other targets return
    /// [`Error::FeatureNotAvailable`].
    #[cfg(feature = "translation")]
    pub fn translate(&self, text: &str, from: &str, to: &str) -> Result<Translation> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::text_translate(text, from, to)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (text, from, to);

            Err(feature_not_available("translation"))
        }
    }
}

/// Language-model APIs.
///
/// Provides access to on-device language model generation, summarization, and rewriting.
/// Generation requires macOS 26 with Apple Intelligence. On Windows and other targets,
/// [`Llm::check_availability`] returns `Ok` with `available: false` and every other call
/// returns [`Error::LlmNotAvailable`].
///
/// # Example
///
/// ```no_run
/// use device_ai::{DeviceAi, LlmGenerateOptions};
///
/// fn main() -> device_ai::Result<()> {
///     let ai = DeviceAi::new();
///
///     // Check availability
///     let availability = ai.llm().check_availability()?;
///     if !availability.available {
///         println!("LLM not available: {}", availability.reason.as_deref().unwrap_or("unknown"));
///         return Ok(());
///     }
///
///     // Generate text
///     let result = ai.llm().generate(
///         LlmGenerateOptions::new("What is Rust?").max_tokens(100),
///     )?;
///     println!("response: {}", result.content);
///     Ok(())
/// }
/// ```
#[cfg(feature = "llm")]
pub struct Llm<'a>(&'a DeviceAi);

#[cfg(feature = "llm")]
impl Llm<'_> {
    /// Check whether the on-device language model is available.
    ///
    /// Returns availability status and reason if unavailable. Never returns an error for
    /// an unsupported target. On macOS, requires macOS 26 and Apple Intelligence.
    pub fn check_availability(&self) -> Result<LlmAvailability> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_check_availability()
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_check_availability()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Ok(LlmAvailability {
                available: false,
                reason: Some(LANGUAGE_MODEL_UNAVAILABLE_REASON.to_string()),
            })
        }
    }

    /// Get information about the on-device language model.
    ///
    /// Returns model details including context window size and capabilities.
    /// Currently only available on macOS.
    pub fn model_info(&self) -> Result<LlmModelInfo> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_get_model_info()
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_get_model_info()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Err(llm_not_available())
        }
    }

    /// Generate text using the on-device language model.
    ///
    /// Performs single-shot text generation. For streaming output, use
    /// [`generate_stream`](Self::generate_stream) instead.
    pub fn generate(&self, options: LlmGenerateOptions) -> Result<LlmGenerateResult> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_generate(options)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_generate(options)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = options;

            Err(llm_not_available())
        }
    }

    /// Stream generated text from the on-device language model.
    ///
    /// Calls the provided callback with incremental text chunks. Use for real-time output.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use device_ai::{DeviceAi, LlmGenerateOptions, LlmStreamEvent};
    ///
    /// fn main() -> device_ai::Result<()> {
    ///     let ai = DeviceAi::new();
    ///
    ///     ai.llm().generate_stream(
    ///         LlmGenerateOptions::new("Count to 3"),
    ///         |event| {
    ///             match event {
    ///                 LlmStreamEvent::Delta { content } => print!("{}", content),
    ///                 LlmStreamEvent::Done { .. } => println!(),
    ///                 LlmStreamEvent::ToolCall { .. } => {}
    ///                 LlmStreamEvent::Error { message } => eprintln!("error: {}", message),
    ///             }
    ///             Ok(())
    ///         },
    ///     )?;
    ///     Ok(())
    /// }
    /// ```
    pub fn generate_stream<F>(&self, options: LlmGenerateOptions, on_event: F) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_generate_stream(options, on_event)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_generate_stream(options, on_event)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (options, on_event);

            Err(llm_not_available())
        }
    }

    /// Create a multi-turn language-model session.
    ///
    /// Sessions maintain conversation history for contextual responses.
    /// Currently only available on macOS.
    pub fn create_session(&self, options: LlmSessionOptions) -> Result<LlmSessionId> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_create_session(options)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_create_session(options)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = options;

            Err(llm_not_available())
        }
    }

    /// Send a message to a language-model session.
    ///
    /// Send a message to an existing session. Use [`create_session`](Self::create_session)
    /// to create a new session first.
    pub fn session_send(
        &self,
        session_id: LlmSessionId,
        message: String,
    ) -> Result<LlmGenerateResult> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_session_send(session_id, message)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_session_send(session_id.as_str(), message.as_str())
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (session_id, message);

            Err(llm_not_available())
        }
    }

    /// Stream a response from a language-model session.
    ///
    /// Streams a response from an existing session. Use [`create_session`](Self::create_session)
    /// to create a new session first.
    pub fn session_send_stream<F>(
        &self,
        session_id: LlmSessionId,
        message: String,
        on_event: F,
    ) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_session_send_stream(session_id, message, on_event)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_session_send_stream(session_id.as_str(), message.as_str(), on_event)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (session_id, message, on_event);

            Err(llm_not_available())
        }
    }

    /// Destroy a language-model session.
    ///
    /// Ends a session and releases its resources. Currently only available on macOS.
    pub fn destroy_session(&self, session_id: LlmSessionId) -> Result<()> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_destroy_session(session_id)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_destroy_session(session_id.as_str())
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = session_id;

            Err(llm_not_available())
        }
    }

    /// Summarize text using the on-device language model.
    ///
    /// Generates a summary of the provided text. Currently only available on macOS.
    pub fn summarize(&self, options: LlmSummarizeOptions) -> Result<LlmSummarizeResult> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_summarize(options)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_summarize(options)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = options;

            Err(llm_not_available())
        }
    }

    /// Rewrite text using the on-device language model.
    ///
    /// Rewrites text with an optional tone. Currently only available on macOS.
    pub fn rewrite(&self, options: LlmRewriteOptions) -> Result<LlmRewriteResult> {
        let _ = self.0;

        #[cfg(target_os = "macos")]
        {
            macos::llm_rewrite(options)
        }
        #[cfg(target_os = "windows")]
        {
            windows::llm_rewrite(options)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = options;

            Err(llm_not_available())
        }
    }
}

#[cfg(all(
    not(target_os = "macos"),
    any(
        feature = "speech",
        feature = "vision",
        feature = "text",
        feature = "translation"
    )
))]
fn feature_not_available(feature: &str) -> Error {
    Error::FeatureNotAvailable {
        feature: feature.to_string(),
    }
}

#[cfg(all(feature = "llm", not(any(target_os = "macos", target_os = "windows"))))]
fn llm_not_available() -> Error {
    Error::LlmNotAvailable {
        reason: LANGUAGE_MODEL_UNAVAILABLE_REASON.to_string(),
    }
}

#[cfg(all(
    test,
    target_os = "macos",
    any(feature = "speech", feature = "translation")
))]
mod tests {
    use super::*;

    #[test]
    #[cfg(feature = "translation")]
    fn test_translate_empty_text() {
        let ai = DeviceAi::new();
        let result = ai.text().translate("", "en", "es").unwrap();
        assert_eq!(result.translated_text, "");
        assert_eq!(result.source_language, "en");
        assert_eq!(result.target_language, "es");
    }

    #[test]
    #[cfg(feature = "speech")]
    fn test_stop_recognition_nonexistent_session() {
        let ai = DeviceAi::new();
        let result = ai
            .speech()
            .stop_recognition("nonexistent-session-id".to_string());

        match result {
            Err(Error::InvalidSessionId { session_id }) => {
                assert_eq!(session_id, "nonexistent-session-id");
            }
            other => panic!("Expected InvalidSessionId, got: {:?}", other),
        }
    }

    #[test]
    #[cfg(feature = "translation")]
    fn test_translate_rejects_embedded_nul() {
        let ai = DeviceAi::new();
        let error = ai.text().translate("hello\0world", "en", "es").unwrap_err();

        match error {
            Error::TranslationFailed { message } => {
                assert!(message.contains("Invalid text"));
            }
            other => panic!("Expected TranslationFailed, got: {:?}", other),
        }
    }
}
