//! macOS backend, built on Apple's Speech, AVFoundation, Vision, Core Image and
//! NaturalLanguage frameworks, plus a Swift bridge for translation and the language model.

use crate::models::{
    AudioSource, Barcode, BarcodeFormat, BarcodeOptions, BoundingBox, Classification,
    ClassificationOptions, Face, FaceAttributes, FaceLandmarks, FaceOptions, FeatureStatus,
    ImageSource, LanguageAlternative, LanguageIdentification, OcrOptions, Point,
    RecognitionAlternative, RecognitionLevel, RecognitionOptions, RecognitionResult,
    SpeechSessionId, SpeechTranscriptEvent, SynthesisOptions, TextBlock, TextLine,
    TextRecognitionResult, Translation, Voice, VoiceGender, VoiceQuality,
};
use crate::speech_live_ctrl::{self, LiveAction, LiveState};
use crate::{Error, Result};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, AnyThread};
use objc2_foundation::{
    NSArray, NSBundle, NSData, NSDictionary, NSError, NSLocale, NSNumber, NSOperationQueue,
    NSPoint, NSRect, NSString, NSURL,
};

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

// =============================================================================
// Language Identification
// =============================================================================

const MAX_LANGUAGE_HYPOTHESES: usize = 5;

/// Identify the language of the given text using NLLanguageRecognizer.
pub fn text_identify_language(text: &str) -> Result<LanguageIdentification> {
    use objc2_natural_language::NLLanguageRecognizer;

    let recognizer = unsafe { NLLanguageRecognizer::new() };
    unsafe { recognizer.processString(&NSString::from_str(text)) };

    let language = unsafe { recognizer.dominantLanguage() }
        .map(|language| language.to_string())
        .ok_or_else(|| Error::TextProcessingFailed {
            message: "Could not identify language".to_string(),
        })?;

    let hypotheses = unsafe { recognizer.languageHypothesesWithMaximum(MAX_LANGUAGE_HYPOTHESES) };
    let mut confidence = 1.0f32;
    let mut alternatives: Vec<LanguageAlternative> = Vec::new();

    for key in hypotheses.allKeys().iter() {
        let Some(value) = hypotheses.objectForKey(&key) else {
            continue;
        };
        let code = key.to_string();
        let score = value.doubleValue() as f32;

        if code == language {
            confidence = score;
        } else {
            alternatives.push(LanguageAlternative {
                language: code,
                confidence: score,
            });
        }
    }

    alternatives.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));

    Ok(LanguageIdentification {
        language,
        confidence,
        alternatives,
    })
}

// =============================================================================
// Translation
// =============================================================================

/// Translate text from one language to another using Apple's Translation framework.
pub fn text_translate(text: &str, from: &str, to: &str) -> Result<Translation> {
    translation_ffi::translate(text, from, to)
}

/// Check translation availability between two languages.
pub fn text_check_translation_availability(
    from: &str,
    to: &str,
) -> Result<crate::models::TranslationAvailability> {
    translation_ffi::check_availability(from, to)
}

/// JSON exchange with the Swift bridge, shared by translation and the language model.
#[cfg(has_swift_bridge)]
mod swift_json {
    use crate::error::ErrorDetails;
    use crate::{Error, Result};
    use serde::Deserialize;
    use std::ffi::CStr;
    use std::os::raw::c_char;

    /// `{"error": message, "code": code, "details": {...}}`, sent by the bridge in place of
    /// a result. `code` is one of the strings from `Error::code()`.
    #[derive(Deserialize)]
    struct ErrorEnvelope {
        error: String,
        code: String,
        #[serde(default)]
        details: Option<ErrorDetails>,
    }

    /// Copy a string returned by the bridge and release it with the bridge's `free`.
    ///
    /// # Safety
    ///
    /// `ptr` must be null or a NUL-terminated string allocated by the bridge that has not
    /// been freed yet.
    pub unsafe fn take_string(
        ptr: *mut c_char,
        free: unsafe extern "C" fn(*mut c_char),
    ) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        let value = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        free(ptr);
        Some(value)
    }

    /// Return the typed error if `json` is an error envelope.
    pub fn error_from(json: &str) -> Option<Error> {
        let value: serde_json::Value = serde_json::from_str(json).ok()?;
        value.get("error")?;
        let envelope: ErrorEnvelope = serde_json::from_value(value).ok()?;
        Some(Error::from_code(
            &envelope.code,
            envelope.error,
            envelope.details,
        ))
    }

    /// Parse a bridge response, turning an error envelope into its typed error.
    pub fn parse<T: serde::de::DeserializeOwned>(
        json: &str,
        malformed: impl FnOnce(String) -> Error,
    ) -> Result<T> {
        if let Some(error) = error_from(json) {
            return Err(error);
        }
        serde_json::from_str(json)
            .map_err(|e| malformed(format!("Failed to parse Swift bridge response: {e}")))
    }
}

#[cfg(has_swift_bridge)]
mod translation_ffi {
    use super::swift_json;
    use crate::models::{Translation, TranslationAvailability, TranslationStatus};
    use crate::{Error, Result};
    use std::ffi::CString;
    use std::os::raw::c_char;

    const STATUS_INSTALLED: i32 = 0;
    const STATUS_SUPPORTED: i32 = 1;
    const STATUS_UNSUPPORTED: i32 = 2;
    const STATUS_TIMED_OUT: i32 = -1;

    extern "C" {
        fn swift_translation_check_availability(
            source_lang: *const c_char,
            target_lang: *const c_char,
        ) -> i32;
        fn swift_translation_translate(
            text: *const c_char,
            from: *const c_char,
            to: *const c_char,
        ) -> *mut c_char;
        fn swift_translation_free_string(ptr: *mut c_char);
    }

    fn c_string(value: &str, what: &str) -> Result<CString> {
        CString::new(value).map_err(|e| Error::TranslationFailed {
            message: format!("Invalid {what}: {e}"),
        })
    }

    pub fn check_availability(from: &str, to: &str) -> Result<TranslationAvailability> {
        let c_from = c_string(from, "source language")?;
        let c_to = c_string(to, "target language")?;

        let status_code =
            unsafe { swift_translation_check_availability(c_from.as_ptr(), c_to.as_ptr()) };

        let status = match status_code {
            STATUS_INSTALLED => TranslationStatus::Installed,
            STATUS_SUPPORTED => TranslationStatus::Supported,
            STATUS_UNSUPPORTED => TranslationStatus::Unsupported,
            STATUS_TIMED_OUT => {
                return Err(Error::TranslationFailed {
                    message: "Translation availability check timed out".to_string(),
                })
            }
            other => {
                return Err(Error::TranslationFailed {
                    message: format!("Translation bridge returned unknown status {other}"),
                })
            }
        };

        Ok(TranslationAvailability {
            status,
            source_language: from.to_string(),
            target_language: to.to_string(),
        })
    }

    pub fn translate(text: &str, from: &str, to: &str) -> Result<Translation> {
        let c_text = c_string(text, "text")?;
        let c_from = c_string(from, "source language")?;
        let c_to = c_string(to, "target language")?;

        let json = unsafe {
            swift_json::take_string(
                swift_translation_translate(c_text.as_ptr(), c_from.as_ptr(), c_to.as_ptr()),
                swift_translation_free_string,
            )
        }
        .ok_or_else(|| Error::TranslationFailed {
            message: "Translation bridge returned null pointer".to_string(),
        })?;

        swift_json::parse(&json, |message| Error::TranslationFailed { message })
    }
}

/// Used when the Swift bridge did not compile; see build.rs.
#[cfg(not(has_swift_bridge))]
mod translation_ffi {
    use crate::models::{Translation, TranslationAvailability, TranslationStatus};
    use crate::{Error, Result};

    pub fn check_availability(from: &str, to: &str) -> Result<TranslationAvailability> {
        Ok(TranslationAvailability {
            status: TranslationStatus::Unsupported,
            source_language: from.to_string(),
            target_language: to.to_string(),
        })
    }

    pub fn translate(_text: &str, _from: &str, _to: &str) -> Result<Translation> {
        Err(Error::FeatureNotAvailable {
            feature: "translation".to_string(),
        })
    }
}

// =============================================================================
// Speech Recognition
// =============================================================================

use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus, SFSpeechURLRecognitionRequest,
    SFTranscription,
};

const SPEECH_PERMISSION: &str = "speech_recognition";
const MICROPHONE_PERMISSION: &str = "microphone";
const SPEECH_FEATURE: &str = "speechRecognition";
const SPEECH_USAGE_DESCRIPTION_KEY: &str = "NSSpeechRecognitionUsageDescription";
const MICROPHONE_USAGE_DESCRIPTION_KEY: &str = "NSMicrophoneUsageDescription";

/// Long enough for a person to read and answer the permission prompt. A prompt that cannot
/// be shown (for example in a headless process) never answers.
const AUTHORIZATION_TIMEOUT: Duration = Duration::from_secs(60);

/// Bound for one file recognition. On-device recognition runs faster than real time, so
/// this covers several minutes of audio.
const FILE_RECOGNITION_TIMEOUT: Duration = Duration::from_secs(120);

/// How often a live recognition re-evaluates the `speech_live_ctrl` rules when no result
/// arrives.
const LIVE_TICK: Duration = Duration::from_millis(200);

/// `stop` waits for the final result for at most the final grace period, plus this margin
/// for the session thread to notice the stop request and clean up.
const STOP_MARGIN: Duration = Duration::from_secs(2);

const MAX_RECOGNITION_ALTERNATIVES: usize = 3;
const MICROPHONE_TAP_BUFFER_SIZE: u32 = 1024;

/// Speech's error for an utterance without any recognizable speech.
const NO_SPEECH_ERROR_DOMAIN: &str = "kAFAssistantErrorDomain";
const NO_SPEECH_ERROR_CODE: isize = 1110;

/// Recognize speech from an audio file, audio data or the microphone.
pub fn speech_recognize(options: RecognitionOptions) -> Result<RecognitionResult> {
    let recognizer = speech_recognizer(options.language.as_deref())?;

    match options.audio_source {
        Some(AudioSource::FilePath(path)) => {
            // Open the file first so that a missing or unreadable file is an I/O error
            // instead of a vague recognizer failure.
            std::fs::File::open(&path)?;
            let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
            recognize_url(&recognizer, &url)
        }
        Some(AudioSource::Base64(data)) => {
            let bytes = decode_base64(&data).ok_or_else(|| Error::InvalidArgument {
                message: "audioSource base64 is not valid base64".to_string(),
            })?;
            recognize_audio_data(&recognizer, &bytes)
        }
        Some(AudioSource::Bytes(bytes)) => recognize_audio_data(&recognizer, &bytes),
        Some(AudioSource::Microphone) | None => {
            authorize_speech()?;
            authorize_microphone()?;
            let _lease = MicrophoneLease::acquire()?;
            LiveRecognition::start(
                recognizer,
                options.continuous,
                Arc::new(LiveControl::default()),
                Box::new(|_| {}),
            )?
            .run()
        }
    }
}

/// Whether speech recognition works for the user's language, and whether that language
/// has an on-device model. Speech may still send audio to Apple's servers when a model
/// exists, because requests do not set `requiresOnDeviceRecognition`.
pub fn speech_recognition_status() -> FeatureStatus {
    let Some(recognizer) = (unsafe { SFSpeechRecognizer::init(SFSpeechRecognizer::alloc()) })
    else {
        return FeatureStatus::unavailable();
    };
    let available = unsafe { recognizer.isAvailable() };
    let mut languages: Vec<String> = unsafe { SFSpeechRecognizer::supportedLocales() }
        .iter()
        .map(|locale| bcp47(&locale.localeIdentifier().to_string()))
        .collect();
    languages.sort();

    FeatureStatus {
        available,
        on_device: available && unsafe { recognizer.supportsOnDeviceRecognition() },
        requires_permission: true,
        supported_languages: Some(languages),
    }
}

/// Apple locale identifiers use an underscore (`en_US`); the API uses BCP-47 (`en-US`).
fn bcp47(identifier: &str) -> String {
    identifier.replace('_', "-")
}

/// Strips a `data:...;base64,` prefix when present.
fn decode_base64(data: &str) -> Option<Vec<u8>> {
    use base64::Engine;

    let encoded = data.split_once(',').map_or(data, |(_, encoded)| encoded);
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
}

/// Creates a recognizer whose result handlers run on its own serial queue. The default
/// queue is the main queue, which never runs when the caller blocks the main thread or the
/// process has no main run loop (a command-line tool, for example).
fn speech_recognizer(language: Option<&str>) -> Result<Retained<SFSpeechRecognizer>> {
    let recognizer = match language {
        Some(language) => unsafe {
            let locale = NSLocale::initWithLocaleIdentifier(
                NSLocale::alloc(),
                &NSString::from_str(language),
            );
            SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
        },
        None => unsafe { SFSpeechRecognizer::init(SFSpeechRecognizer::alloc()) },
    };
    let recognizer = recognizer.ok_or_else(|| Error::LanguageNotSupported {
        language: language
            .map(str::to_string)
            .unwrap_or_else(|| bcp47(&NSLocale::currentLocale().localeIdentifier().to_string())),
    })?;

    if !unsafe { recognizer.isAvailable() } {
        return Err(Error::FeatureNotAvailable {
            feature: SPEECH_FEATURE.to_string(),
        });
    }

    let queue = NSOperationQueue::new();
    queue.setMaxConcurrentOperationCount(1);
    unsafe { recognizer.setQueue(&queue) };

    Ok(recognizer)
}

/// Waits for a permission prompt's answer. `None` means it was not answered in time.
fn wait_for_answer<T: Send + 'static>(ask: impl FnOnce(mpsc::Sender<T>)) -> Option<T> {
    let (sender, receiver) = mpsc::channel();
    ask(sender);
    receiver.recv_timeout(AUTHORIZATION_TIMEOUT).ok()
}

fn permission_denied(permission: &str) -> Error {
    Error::PermissionDenied {
        permission: permission.to_string(),
    }
}

fn permission_required(permission: &str) -> Error {
    Error::PermissionRequired {
        permission: permission.to_string(),
    }
}

/// Whether the app's Info.plist explains why it asks for a permission. Without the
/// explanation, macOS terminates the process when it asks.
fn can_ask_for(usage_description_key: &str) -> bool {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&NSString::from_str(usage_description_key))
        .is_some()
}

/// Asks for speech recognition permission when the user has not decided yet.
fn authorize_speech() -> Result<()> {
    let mut status = unsafe { SFSpeechRecognizer::authorizationStatus() };

    if status == SFSpeechRecognizerAuthorizationStatus::NotDetermined {
        if !can_ask_for(SPEECH_USAGE_DESCRIPTION_KEY) {
            return Err(permission_required(SPEECH_PERMISSION));
        }
        status = wait_for_answer(|sender| {
            let handler = RcBlock::new(move |answer: SFSpeechRecognizerAuthorizationStatus| {
                let _ = sender.send(answer);
            });
            unsafe { SFSpeechRecognizer::requestAuthorization(&handler) };
        })
        .ok_or_else(|| permission_required(SPEECH_PERMISSION))?;
    }

    match status {
        SFSpeechRecognizerAuthorizationStatus::Authorized => Ok(()),
        SFSpeechRecognizerAuthorizationStatus::NotDetermined => {
            Err(permission_required(SPEECH_PERMISSION))
        }
        _ => Err(permission_denied(SPEECH_PERMISSION)),
    }
}

/// Asks for microphone access when the user has not decided yet.
fn authorize_microphone() -> Result<()> {
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return Err(Error::FeatureNotAvailable {
            feature: MICROPHONE_PERMISSION.to_string(),
        });
    };

    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        AVAuthorizationStatus::Authorized => Ok(()),
        AVAuthorizationStatus::NotDetermined => {
            if !can_ask_for(MICROPHONE_USAGE_DESCRIPTION_KEY) {
                return Err(permission_required(MICROPHONE_PERMISSION));
            }
            let granted = wait_for_answer(|sender| {
                let handler = RcBlock::new(move |granted: Bool| {
                    let _ = sender.send(granted.as_bool());
                });
                unsafe {
                    AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &handler)
                };
            })
            .ok_or_else(|| permission_required(MICROPHONE_PERMISSION))?;

            if granted {
                Ok(())
            } else {
                Err(permission_denied(MICROPHONE_PERMISSION))
            }
        }
        _ => Err(permission_denied(MICROPHONE_PERMISSION)),
    }
}

/// Averages the segment confidences. Partial results report 0 for every segment, which
/// means the recognizer has not scored them yet, so they have no confidence.
fn transcription_confidence(transcription: &SFTranscription) -> Option<f32> {
    let confidences: Vec<f32> = unsafe { transcription.segments() }
        .iter()
        .map(|segment| unsafe { segment.confidence() })
        .collect();

    confidences
        .iter()
        .any(|confidence| *confidence > 0.0)
        .then(|| confidences.iter().sum::<f32>() / confidences.len() as f32)
}

fn recognition_result(result: &SFSpeechRecognitionResult) -> RecognitionResult {
    let best = unsafe { result.bestTranscription() };
    let alternatives = unsafe { result.transcriptions() }
        .iter()
        .skip(1)
        .take(MAX_RECOGNITION_ALTERNATIVES)
        .map(|transcription| RecognitionAlternative {
            text: unsafe { transcription.formattedString() }.to_string(),
            confidence: transcription_confidence(&transcription),
        })
        .collect();

    RecognitionResult {
        text: unsafe { best.formattedString() }.to_string(),
        confidence: transcription_confidence(&best),
        is_final: unsafe { result.isFinal() },
        alternatives,
    }
}

fn has_text(result: &RecognitionResult) -> bool {
    !result.text.trim().is_empty()
}

fn empty_final_result() -> RecognitionResult {
    RecognitionResult {
        text: String::new(),
        confidence: None,
        is_final: true,
        alternatives: vec![],
    }
}

fn is_no_speech_error(error: &NSError) -> bool {
    error.domain().to_string() == NO_SPEECH_ERROR_DOMAIN && error.code() == NO_SPEECH_ERROR_CODE
}

fn recognition_failed(message: impl Into<String>) -> Error {
    Error::SpeechRecognitionFailed {
        message: message.into(),
    }
}

/// The error a recognition task reported.
fn task_error(error: &NSError) -> Error {
    if is_no_speech_error(error) {
        Error::NoSpeechDetected
    } else {
        recognition_failed(error.localizedDescription().to_string())
    }
}

// MARK: Audio files

/// A temporary copy of in-memory audio, deleted when dropped.
struct TemporaryAudioFile(PathBuf);

impl TemporaryAudioFile {
    fn write(bytes: &[u8]) -> Result<Self> {
        let mut name = format!("device-ai-speech-{}", uuid::Uuid::new_v4());
        // Core Audio picks the file parser from the extension, so give it the real format.
        if let Some(extension) = audio_file_extension(bytes) {
            name.push('.');
            name.push_str(extension);
        }

        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, bytes)?;
        Ok(Self(path))
    }
}

impl Drop for TemporaryAudioFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The file extension for the audio container in `bytes`, from its signature.
fn audio_file_extension(bytes: &[u8]) -> Option<&'static str> {
    let at = |offset: usize, signature: &[u8]| {
        bytes.get(offset..offset + signature.len()) == Some(signature)
    };

    if at(0, b"RIFF") && at(8, b"WAVE") {
        Some("wav")
    } else if at(0, b"FORM") && at(8, b"AIFC") {
        Some("aifc")
    } else if at(0, b"FORM") && at(8, b"AIFF") {
        Some("aiff")
    } else if at(0, b"caff") {
        Some("caf")
    } else if at(0, b"fLaC") {
        Some("flac")
    } else if at(4, b"ftyp") {
        Some("m4a")
    } else if at(0, b"ID3") || (bytes.len() > 1 && bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0) {
        Some("mp3")
    } else {
        None
    }
}

fn recognize_audio_data(
    recognizer: &SFSpeechRecognizer,
    bytes: &[u8],
) -> Result<RecognitionResult> {
    let file = TemporaryAudioFile::write(bytes)?;
    let path = file.0.to_string_lossy();
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
    recognize_url(recognizer, &url)
}

fn recognize_url(recognizer: &SFSpeechRecognizer, url: &NSURL) -> Result<RecognitionResult> {
    authorize_speech()?;

    let request = unsafe {
        SFSpeechURLRecognitionRequest::initWithURL(SFSpeechURLRecognitionRequest::alloc(), url)
    };
    unsafe { request.setShouldReportPartialResults(false) };

    let (sender, receiver) = mpsc::channel::<Result<RecognitionResult>>();
    let handler = RcBlock::new(
        move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            let outcome = match (unsafe { result.as_ref() }, unsafe { error.as_ref() }) {
                (Some(result), _) if unsafe { result.isFinal() } => {
                    let recognized = recognition_result(result);
                    if has_text(&recognized) {
                        Ok(recognized)
                    } else {
                        Err(Error::NoSpeechDetected)
                    }
                }
                (_, Some(error)) => Err(task_error(error)),
                _ => return,
            };
            let _ = sender.send(outcome);
        },
    );

    let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };

    match receiver.recv_timeout(FILE_RECOGNITION_TIMEOUT) {
        Ok(outcome) => outcome,
        Err(_) => {
            unsafe { task.cancel() };
            Err(recognition_failed(
                "Speech recognition timed out before the recognizer returned a result",
            ))
        }
    }
}

// MARK: Microphone

/// Rejects a second microphone recognition while one is running, like iOS.
static MICROPHONE_BUSY: AtomicBool = AtomicBool::new(false);

struct MicrophoneLease;

impl MicrophoneLease {
    fn acquire() -> Result<Self> {
        MICROPHONE_BUSY
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| {
                recognition_failed("Speech recognition is already listening to the microphone")
            })
    }
}

impl Drop for MicrophoneLease {
    fn drop(&mut self) {
        MICROPHONE_BUSY.store(false, Ordering::Release);
    }
}

/// Hands microphone buffers from the audio thread to the current request, if any.
#[derive(Default)]
struct AudioSink(Mutex<Option<Retained<SFSpeechAudioBufferRecognitionRequest>>>);

// SAFETY: the audio thread and the recognition thread both use the sink. Retain and release
// are thread-safe, the mutex serializes access to the request reference, and
// `appendAudioPCMBuffer:` is designed to be called from an audio tap's thread.
unsafe impl Send for AudioSink {}
unsafe impl Sync for AudioSink {}

impl AudioSink {
    fn route(&self, request: Option<Retained<SFSpeechAudioBufferRecognitionRequest>>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = request;
    }

    fn append(&self, buffer: *mut AnyObject) {
        let request = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let (Some(request), false) = (request, buffer.is_null()) {
            // The typed method takes an `AVAudioPCMBuffer` from objc2-avf-audio, which this
            // crate does not depend on directly.
            let _: () = unsafe { msg_send![&request, appendAudioPCMBuffer: buffer] };
        }
    }
}

/// Microphone input through `AVAudioEngine`, forwarded to an [`AudioSink`].
struct MicrophoneCapture {
    engine: Retained<AnyObject>,
    is_running: bool,
}

impl MicrophoneCapture {
    fn start(sink: Arc<AudioSink>) -> Result<Self> {
        unsafe {
            let engine: Retained<AnyObject> = msg_send![class!(AVAudioEngine), new];
            let input: Retained<AnyObject> = msg_send![&engine, inputNode];
            let format: Retained<AnyObject> = msg_send![&input, outputFormatForBus: 0usize];
            let sample_rate: f64 = msg_send![&format, sampleRate];
            let channels: u32 = msg_send![&format, channelCount];

            // Without an input device the format is 0 Hz, and installing a tap would raise
            // an Objective-C exception instead of returning an error.
            if sample_rate <= 0.0 || channels == 0 {
                return Err(Error::FeatureNotAvailable {
                    feature: MICROPHONE_PERMISSION.to_string(),
                });
            }

            let tap = RcBlock::new(move |buffer: *mut AnyObject, _when: *mut AnyObject| {
                sink.append(buffer);
            });
            let _: () = msg_send![
                &input,
                installTapOnBus: 0usize,
                bufferSize: MICROPHONE_TAP_BUFFER_SIZE,
                format: &*format,
                block: &*tap
            ];

            let capture = Self {
                engine,
                is_running: true,
            };
            let _: () = msg_send![&capture.engine, prepare];
            let started: std::result::Result<(), Retained<NSError>> =
                msg_send![&capture.engine, startAndReturnError: _];

            started.map(|()| capture).map_err(|error| {
                recognition_failed(format!(
                    "Failed to start the audio engine: {}",
                    error.localizedDescription()
                ))
            })
        }
    }

    fn stop(&mut self) {
        if !self.is_running {
            return;
        }
        self.is_running = false;

        unsafe {
            let _: () = msg_send![&self.engine, stop];
            let input: Retained<AnyObject> = msg_send![&self.engine, inputNode];
            let _: () = msg_send![&input, removeTapOnBus: 0usize];
        }
    }
}

impl Drop for MicrophoneCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What a recognition task's result handler reported, tagged with its utterance.
enum TaskEvent {
    Result {
        utterance: u64,
        result: RecognitionResult,
    },
    Error {
        utterance: u64,
        error: Error,
    },
}

#[derive(Default)]
struct LiveInbox {
    events: VecDeque<TaskEvent>,
    stop_requested: bool,
}

/// The channel between a live recognition's thread and everything that wakes it: result
/// handlers on the recognizer's queue and `stop` callers.
#[derive(Default)]
struct LiveControl {
    inbox: Mutex<LiveInbox>,
    wake: Condvar,
}

impl LiveControl {
    fn update(&self, change: impl FnOnce(&mut LiveInbox)) {
        change(&mut self.inbox.lock().unwrap_or_else(|e| e.into_inner()));
        self.wake.notify_all();
    }

    fn post(&self, event: TaskEvent) {
        self.update(|inbox| inbox.events.push_back(event));
    }

    fn request_stop(&self) {
        self.update(|inbox| inbox.stop_requested = true);
    }

    /// Waits up to `timeout` for news and takes it: the task events, and whether a stop was
    /// requested since the last call.
    fn wait(&self, timeout: Duration) -> (Vec<TaskEvent>, bool) {
        let inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        let (mut inbox, _) = self
            .wake
            .wait_timeout_while(inbox, timeout, |inbox| {
                inbox.events.is_empty() && !inbox.stop_requested
            })
            .unwrap_or_else(|e| e.into_inner());

        (
            inbox.events.drain(..).collect(),
            std::mem::take(&mut inbox.stop_requested),
        )
    }
}

type TranscriptHandler = Box<dyn FnMut(&RecognitionResult)>;

/// One microphone recognition, driven by the rules in `speech_live_ctrl`, with the same
/// behavior as `LiveRecognition` in the iOS plugin.
///
/// Each utterance gets its own request and number, so a late callback from an earlier
/// task cannot affect a later one. A continuous recognition starts a new utterance after
/// each final result and ends when an utterance hears no speech.
struct LiveRecognition {
    recognizer: Retained<SFSpeechRecognizer>,
    continuous: bool,
    on_transcript: TranscriptHandler,
    control: Arc<LiveControl>,
    sink: Arc<AudioSink>,
    capture: MicrophoneCapture,
    request: Option<Retained<SFSpeechAudioBufferRecognitionRequest>>,
    task: Option<Retained<SFSpeechRecognitionTask>>,
    utterance: u64,
    utterance_started_at: Instant,
    last_change_at: Option<Instant>,
    end_audio_sent_at: Option<Instant>,
    latest: Option<RecognitionResult>,
    finals: Vec<RecognitionResult>,
    is_stopping: bool,
}

impl LiveRecognition {
    fn start(
        recognizer: Retained<SFSpeechRecognizer>,
        continuous: bool,
        control: Arc<LiveControl>,
        on_transcript: TranscriptHandler,
    ) -> Result<Self> {
        let sink = Arc::new(AudioSink::default());
        let capture = MicrophoneCapture::start(Arc::clone(&sink))?;

        Ok(Self {
            recognizer,
            continuous,
            on_transcript,
            control,
            sink,
            capture,
            request: None,
            task: None,
            utterance: 0,
            utterance_started_at: Instant::now(),
            last_change_at: None,
            end_audio_sent_at: None,
            latest: None,
            finals: Vec::new(),
            is_stopping: false,
        })
    }

    /// Runs until the recognition ends, then releases the microphone.
    fn run(&mut self) -> Result<RecognitionResult> {
        let outcome = self.listen();
        self.release();
        outcome
    }

    fn listen(&mut self) -> Result<RecognitionResult> {
        self.begin_utterance();

        loop {
            let (events, stop_requested) = self.control.wait(LIVE_TICK);
            for event in events {
                if let Some(outcome) = self.handle(event) {
                    return outcome;
                }
            }

            if stop_requested && !self.is_stopping {
                if let Some(outcome) = self.stop() {
                    return outcome;
                }
            }

            if let Some(outcome) = self.tick() {
                return outcome;
            }
        }
    }

    fn release(&mut self) {
        if let Some(task) = self.task.take() {
            unsafe { task.cancel() };
        }
        self.sink.route(None);
        self.capture.stop();
    }

    fn begin_utterance(&mut self) {
        let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
        // Partial results drive silence detection, even when the caller does not want them.
        unsafe { request.setShouldReportPartialResults(true) };

        self.utterance += 1;
        self.utterance_started_at = Instant::now();
        self.last_change_at = None;
        self.end_audio_sent_at = None;
        self.latest = None;
        self.sink.route(Some(request.clone()));

        let control = Arc::clone(&self.control);
        let utterance = self.utterance;
        let handler = RcBlock::new(
            move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                if let Some(result) = unsafe { result.as_ref() } {
                    control.post(TaskEvent::Result {
                        utterance,
                        result: recognition_result(result),
                    });
                }
                if let Some(error) = unsafe { error.as_ref() } {
                    control.post(TaskEvent::Error {
                        utterance,
                        error: task_error(error),
                    });
                }
            },
        );

        self.task = Some(unsafe {
            self.recognizer
                .recognitionTaskWithRequest_resultHandler(&request, &handler)
        });
        self.request = Some(request);
    }

    fn handle(&mut self, event: TaskEvent) -> Option<Result<RecognitionResult>> {
        match event {
            TaskEvent::Result { utterance, result } if utterance == self.utterance => {
                if self.latest.as_ref().map(|latest| &latest.text) != Some(&result.text) {
                    self.last_change_at = Some(Instant::now());
                }
                self.latest = Some(result.clone());

                if result.is_final {
                    return self.complete_utterance(result);
                }
                (self.on_transcript)(&result);
                None
            }
            TaskEvent::Error { utterance, error } if utterance == self.utterance => {
                Some(self.fail(error))
            }
            _ => None,
        }
    }

    fn complete_utterance(
        &mut self,
        mut result: RecognitionResult,
    ) -> Option<Result<RecognitionResult>> {
        result.is_final = true;
        self.task = None;

        if has_text(&result) {
            (self.on_transcript)(&result);
            self.finals.push(result);
        }

        if self.continuous && !self.is_stopping {
            self.begin_utterance();
            None
        } else if self.finals.is_empty() && !self.is_stopping {
            Some(Err(Error::NoSpeechDetected))
        } else {
            Some(Ok(self.combined_result()))
        }
    }

    fn fail(&mut self, error: Error) -> Result<RecognitionResult> {
        if let Some(mut latest) = self.latest.take().filter(has_text) {
            latest.is_final = true;
            (self.on_transcript)(&latest);
            self.finals.push(latest);
        }

        if !self.finals.is_empty() || self.is_stopping {
            Ok(self.combined_result())
        } else {
            Err(error)
        }
    }

    /// Stops listening. The recognition then ends when the recognizer delivers the final
    /// result for what it heard, or after the final grace period.
    fn stop(&mut self) -> Option<Result<RecognitionResult>> {
        self.is_stopping = true;
        self.capture.stop();

        if self.latest.as_ref().is_some_and(has_text) {
            self.send_end_audio(Instant::now());
            None
        } else {
            Some(Ok(self.combined_result()))
        }
    }

    fn tick(&mut self) -> Option<Result<RecognitionResult>> {
        let now = Instant::now();
        let since_start =
            |instant: Instant| instant.saturating_duration_since(self.utterance_started_at);
        let state = LiveState {
            have_text: self.latest.as_ref().is_some_and(has_text),
            last_change: self.last_change_at.map(since_start),
            elapsed: since_start(now),
            end_audio_sent: self.end_audio_sent_at.is_some(),
            end_audio_at: self.end_audio_sent_at.map(since_start),
        };

        match speech_live_ctrl::next_action(&state) {
            LiveAction::Continue => None,
            LiveAction::EndAudio => {
                self.send_end_audio(now);
                None
            }
            LiveAction::CancelNoSpeech => Some(if self.finals.is_empty() {
                Err(Error::NoSpeechDetected)
            } else {
                Ok(self.combined_result())
            }),
            LiveAction::CancelTimeout => {
                if let Some(latest) = self.latest.clone().filter(has_text) {
                    if let Some(task) = self.task.take() {
                        unsafe { task.cancel() };
                    }
                    self.complete_utterance(latest)
                } else if !self.finals.is_empty() || self.is_stopping {
                    Some(Ok(self.combined_result()))
                } else {
                    Some(Err(recognition_failed("Speech recognition timed out")))
                }
            }
        }
    }

    fn send_end_audio(&mut self, now: Instant) {
        if self.end_audio_sent_at.is_some() {
            return;
        }

        self.sink.route(None);
        if let Some(request) = &self.request {
            unsafe { request.endAudio() };
        }
        self.end_audio_sent_at = Some(now);

        // A continuous recognition keeps the microphone open for the next utterance.
        if !self.continuous || self.is_stopping {
            self.capture.stop();
        }
    }

    fn combined_result(&self) -> RecognitionResult {
        match self.finals.as_slice() {
            [] => empty_final_result(),
            [only] => only.clone(),
            finals => {
                let confidences: Vec<f32> = finals
                    .iter()
                    .filter_map(|result| result.confidence)
                    .collect();
                RecognitionResult {
                    text: finals
                        .iter()
                        .map(|result| result.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
                    confidence: (!confidences.is_empty())
                        .then(|| confidences.iter().sum::<f32>() / confidences.len() as f32),
                    is_final: true,
                    alternatives: vec![],
                }
            }
        }
    }
}

impl Drop for LiveRecognition {
    fn drop(&mut self) {
        self.release();
    }
}

// MARK: Streaming sessions

struct StreamingSession {
    control: Arc<LiveControl>,
    outcome: mpsc::Receiver<Result<RecognitionResult>>,
}

fn streaming_sessions() -> &'static Mutex<HashMap<SpeechSessionId, StreamingSession>> {
    static SESSIONS: OnceLock<Mutex<HashMap<SpeechSessionId, StreamingSession>>> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Start listening to the microphone on a background thread. Transcripts go to
/// `on_transcript` on that thread.
pub fn speech_recognize_start<F>(
    options: RecognitionOptions,
    mut on_transcript: F,
) -> Result<SpeechSessionId>
where
    F: FnMut(SpeechTranscriptEvent) + Send + 'static,
{
    if !matches!(options.audio_source, None | Some(AudioSource::Microphone)) {
        return Err(Error::InvalidArgument {
            message: "Streaming recognition only listens to the microphone. Use recognize for audio files."
                .to_string(),
        });
    }

    let session_id = uuid::Uuid::new_v4().to_string();
    let control = Arc::new(LiveControl::default());
    let (started_sender, started) = mpsc::channel::<Result<()>>();
    let (outcome_sender, outcome) = mpsc::channel();

    let thread_control = Arc::clone(&control);
    let thread_session_id = session_id.clone();
    std::thread::Builder::new()
        .name("device-ai-speech".to_string())
        .spawn(move || {
            let interim_results = options.interim_results;
            let on_result = move |result: &RecognitionResult| {
                if result.is_final || interim_results {
                    on_transcript(SpeechTranscriptEvent {
                        session_id: thread_session_id.clone(),
                        text: result.text.clone(),
                        confidence: result.confidence,
                        is_final: result.is_final,
                        alternatives: result.alternatives.clone(),
                    });
                }
            };
            let prepared = speech_recognizer(options.language.as_deref()).and_then(|recognizer| {
                authorize_speech()?;
                authorize_microphone()?;
                let lease = MicrophoneLease::acquire()?;
                let live = LiveRecognition::start(
                    recognizer,
                    options.continuous,
                    thread_control,
                    Box::new(on_result),
                )?;
                Ok((live, lease))
            });
            let (mut live, _lease) = match prepared {
                Ok(prepared) => prepared,
                Err(error) => {
                    let _ = started_sender.send(Err(error));
                    return;
                }
            };
            let _ = started_sender.send(Ok(()));

            let result = live.run();
            // A failure ends the transcript stream with an empty final transcript, like
            // iOS. The error itself is returned by `stop`.
            if result.is_err() {
                (live.on_transcript)(&empty_final_result());
            }
            let _ = outcome_sender.send(result);
        })?;

    started
        .recv()
        .map_err(|_| recognition_failed("The speech recognition thread ended unexpectedly"))??;

    streaming_sessions()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(session_id.clone(), StreamingSession { control, outcome });

    Ok(session_id)
}

/// Stop a streaming session and wait (bounded) for its final result. A session that
/// already ended by itself returns how it ended.
pub fn speech_recognize_stop(session_id: SpeechSessionId) -> Result<RecognitionResult> {
    let session = streaming_sessions()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&session_id)
        .ok_or(Error::InvalidSessionId { session_id })?;

    session.control.request_stop();
    session
        .outcome
        .recv_timeout(speech_live_ctrl::FINAL_GRACE + LIVE_TICK + STOP_MARGIN)
        .unwrap_or_else(|_| {
            Err(recognition_failed(
                "Speech recognition did not stop in time",
            ))
        })
}

// =============================================================================
// Speech Synthesis
// =============================================================================

// `AVSpeechSynthesizer` and its voices live in AVFAudio. objc2-avf-audio has typed
// bindings, but this crate only reaches it through objc2-speech, which does not enable
// them, so these calls use `msg_send!`.
#[link(name = "AVFAudio", kind = "framework")]
extern "C" {
    static AVSpeechUtteranceDefaultSpeechRate: f32;
    static AVSpeechUtteranceMinimumSpeechRate: f32;
    static AVSpeechUtteranceMaximumSpeechRate: f32;
}

/// `AVSpeechUtterance.pitchMultiplier` accepts 0.5 to 2.0.
const MIN_PITCH: f32 = 0.5;
const MAX_PITCH: f32 = 2.0;

/// `AVSpeechSynthesisVoiceQuality` and `AVSpeechSynthesisVoiceGender` raw values.
const VOICE_QUALITY_ENHANCED: isize = 2;
const VOICE_QUALITY_PREMIUM: isize = 3;
const VOICE_GENDER_MALE: isize = 1;
const VOICE_GENDER_FEMALE: isize = 2;

const SPEAKING_POLL_INTERVAL: Duration = Duration::from_millis(20);
const SPEECH_START_TIMEOUT: Duration = Duration::from_secs(5);

fn synthesis_failed(message: impl Into<String>) -> Error {
    Error::SpeechSynthesisFailed {
        message: message.into(),
    }
}

/// Speak `text` through the default audio output and return when speech has finished.
pub fn speech_synthesize(text: &str, options: SynthesisOptions) -> Result<()> {
    if text.trim().is_empty() {
        return Ok(());
    }

    unsafe {
        let utterance: Option<Retained<AnyObject>> = msg_send![
            class!(AVSpeechUtterance),
            speechUtteranceWithString: &*NSString::from_str(text)
        ];
        let utterance =
            utterance.ok_or_else(|| synthesis_failed("Failed to create a speech utterance"))?;

        if let Some(voice_id) = &options.voice {
            let voice: Option<Retained<AnyObject>> = msg_send![
                class!(AVSpeechSynthesisVoice),
                voiceWithIdentifier: &*NSString::from_str(voice_id)
            ];
            let voice = voice.ok_or_else(|| Error::InvalidArgument {
                message: format!("Unknown voice: {voice_id}"),
            })?;
            let _: () = msg_send![&utterance, setVoice: &*voice];
        }
        if let Some(rate) = options.rate {
            let rate = (rate * AVSpeechUtteranceDefaultSpeechRate).clamp(
                AVSpeechUtteranceMinimumSpeechRate,
                AVSpeechUtteranceMaximumSpeechRate,
            );
            let _: () = msg_send![&utterance, setRate: rate];
        }
        if let Some(pitch) = options.pitch {
            let _: () =
                msg_send![&utterance, setPitchMultiplier: pitch.clamp(MIN_PITCH, MAX_PITCH)];
        }
        if let Some(volume) = options.volume {
            let _: () = msg_send![&utterance, setVolume: volume.clamp(0.0, 1.0)];
        }

        let synthesizer: Retained<AnyObject> = msg_send![class!(AVSpeechSynthesizer), new];
        let _: () = msg_send![&synthesizer, speakUtterance: &*utterance];
        let is_speaking = || -> bool { msg_send![&synthesizer, isSpeaking] };

        // `speaking` turns true shortly after `speakUtterance:` returns, not at once.
        let queued_at = Instant::now();
        while !is_speaking() {
            if queued_at.elapsed() >= SPEECH_START_TIMEOUT {
                return Err(synthesis_failed("Speech synthesis did not start"));
            }
            std::thread::sleep(SPEAKING_POLL_INTERVAL);
        }
        while is_speaking() {
            std::thread::sleep(SPEAKING_POLL_INTERVAL);
        }
    }

    Ok(())
}

/// The voices installed on the system. The default is the system voice for the user's
/// language.
pub fn speech_get_voices() -> Result<Vec<Voice>> {
    unsafe {
        let voices: Retained<NSArray<AnyObject>> =
            msg_send![class!(AVSpeechSynthesisVoice), speechVoices];
        let current_language: Retained<NSString> =
            msg_send![class!(AVSpeechSynthesisVoice), currentLanguageCode];
        let default_voice: Option<Retained<AnyObject>> = msg_send![
            class!(AVSpeechSynthesisVoice),
            voiceWithLanguage: &*current_language
        ];
        let default_id = default_voice.map(|voice| voice_string(&voice, VoiceString::Identifier));

        Ok(voices
            .iter()
            .map(|voice| {
                let id = voice_string(&voice, VoiceString::Identifier);
                let quality: isize = msg_send![&voice, quality];
                let gender: isize = msg_send![&voice, gender];

                Voice {
                    is_default: default_id.as_deref() == Some(id.as_str()),
                    id,
                    name: voice_string(&voice, VoiceString::Name),
                    language: voice_string(&voice, VoiceString::Language),
                    quality: Some(match quality {
                        VOICE_QUALITY_PREMIUM => VoiceQuality::Premium,
                        VOICE_QUALITY_ENHANCED => VoiceQuality::Enhanced,
                        _ => VoiceQuality::Default,
                    }),
                    gender: match gender {
                        VOICE_GENDER_MALE => Some(VoiceGender::Male),
                        VOICE_GENDER_FEMALE => Some(VoiceGender::Female),
                        _ => None,
                    },
                }
            })
            .collect())
    }
}

/// Languages that have at least one installed voice.
pub fn speech_synthesis_status() -> FeatureStatus {
    let mut languages: Vec<String> = speech_get_voices()
        .unwrap_or_default()
        .into_iter()
        .map(|voice| voice.language)
        .collect();
    languages.sort();
    languages.dedup();

    if languages.is_empty() {
        return FeatureStatus::unavailable();
    }
    FeatureStatus::available_on_device(false).with_languages(languages)
}

enum VoiceString {
    Identifier,
    Name,
    Language,
}

unsafe fn voice_string(voice: &AnyObject, field: VoiceString) -> String {
    let value: Retained<NSString> = match field {
        VoiceString::Identifier => msg_send![voice, identifier],
        VoiceString::Name => msg_send![voice, name],
        VoiceString::Language => msg_send![voice, language],
    };
    value.to_string()
}

// =============================================================================
// Vision
// =============================================================================

use objc2_core_image::{
    CIDetector, CIDetectorAccuracy, CIDetectorAccuracyHigh, CIDetectorEyeBlink, CIDetectorSmile,
    CIDetectorTypeFace, CIFaceFeature, CIImage,
};
use objc2_vision::{
    VNBarcodeObservation, VNClassificationObservation, VNClassifyImageRequest,
    VNDetectBarcodesRequest, VNDetectFaceLandmarksRequest, VNDetectFaceRectanglesRequest,
    VNFaceLandmarkRegion2D, VNFaceLandmarks2D, VNFaceObservation, VNFaceObservationAccepting,
    VNImageRequestHandler, VNRecognizeTextRequest, VNRecognizedTextObservation, VNRequest,
    VNRequestTextRecognitionLevel,
};

/// EXIF orientation of an image stored upright.
const ORIENTATION_UP: u32 = 1;

/// Minimum overlap (intersection over union) for a Core Image face to count as the face
/// that Vision found.
const MIN_FACE_MATCH_OVERLAP: f64 = 0.1;

const DEFAULT_MAX_CLASSIFICATIONS: u32 = 10;
const DEFAULT_MIN_CLASSIFICATION_CONFIDENCE: f32 = 0.1;

/// An encoded image and the EXIF orientation it is displayed with.
struct LoadedImage {
    data: Retained<NSData>,
    image: Retained<CIImage>,
    orientation: u32,
}

fn load_image(source: ImageSource) -> Result<LoadedImage> {
    let bytes = match source {
        ImageSource::Base64(data) => decode_base64(&data).ok_or(Error::InvalidImageData)?,
        ImageSource::Bytes(bytes) => bytes,
        ImageSource::FilePath(path) => std::fs::read(path)?,
    };
    let data = NSData::with_bytes(&bytes);
    let image = unsafe { CIImage::imageWithData(&data) }.ok_or(Error::InvalidImageData)?;
    let orientation = exif_orientation(&image);

    Ok(LoadedImage {
        data,
        image,
        orientation,
    })
}

fn exif_orientation(image: &CIImage) -> u32 {
    // The value of `kCGImagePropertyOrientation`, from ImageIO.
    let key = NSString::from_str("Orientation");
    unsafe { image.properties() }
        .objectForKey(&key)
        .and_then(|value| value.downcast::<NSNumber>().ok())
        .map(|value| value.unsignedIntValue())
        .filter(|orientation| (1..=8).contains(orientation))
        .unwrap_or(ORIENTATION_UP)
}

/// Runs `request` on the upright image: given the EXIF orientation, Vision reports every
/// coordinate relative to the image as it is displayed.
fn perform(image: &LoadedImage, request: &VNRequest, what: &str) -> Result<()> {
    perform_with(&request_handler(image), request, what)
}

fn request_handler(image: &LoadedImage) -> Retained<VNImageRequestHandler> {
    let options = NSDictionary::<NSString, AnyObject>::new();
    // `orientation` is a `CGImagePropertyOrientation` (a `uint32_t`) from objc2-image-io,
    // which this crate does not depend on directly.
    unsafe {
        msg_send![
            VNImageRequestHandler::alloc(),
            initWithData: &*image.data,
            orientation: image.orientation,
            options: &*options
        ]
    }
}

fn perform_with(handler: &VNImageRequestHandler, request: &VNRequest, what: &str) -> Result<()> {
    handler
        .performRequests_error(&NSArray::from_slice(&[request]))
        .map_err(|error| Error::ImageProcessingFailed {
            message: format!("{what} failed: {}", error.localizedDescription()),
        })
}

/// The results of a performed request, as `T`.
fn observations<T: objc2::DowncastTarget>(request: &VNRequest) -> Vec<Retained<T>> {
    unsafe { request.results() }
        .map(|results| {
            results
                .iter()
                .filter_map(|observation| observation.downcast::<T>().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Converts a Vision rectangle (normalized, bottom-left origin) to the API's normalized
/// top-left origin.
fn top_left_box(rect: NSRect) -> BoundingBox {
    BoundingBox {
        x: rect.origin.x as f32,
        y: (1.0 - rect.origin.y - rect.size.height) as f32,
        width: rect.size.width as f32,
        height: rect.size.height as f32,
    }
}

fn top_left_point(point: NSPoint) -> Point {
    Point {
        x: point.x as f32,
        y: (1.0 - point.y) as f32,
    }
}

fn degrees(radians: &NSNumber) -> f32 {
    radians.floatValue().to_degrees()
}

// MARK: Text recognition

/// Recognize text in an image using VNRecognizeTextRequest. Each block is one line.
pub fn vision_recognize_text(
    image: ImageSource,
    options: OcrOptions,
) -> Result<TextRecognitionResult> {
    let image = load_image(image)?;
    let request = VNRecognizeTextRequest::new();

    request.setRecognitionLevel(match options.recognition_level {
        Some(RecognitionLevel::Fast) => VNRequestTextRecognitionLevel::Fast,
        Some(RecognitionLevel::Accurate) | None => VNRequestTextRecognitionLevel::Accurate,
    });
    if !options.languages.is_empty() {
        let languages: Vec<Retained<NSString>> = options
            .languages
            .iter()
            .map(|language| NSString::from_str(language))
            .collect();
        request.setRecognitionLanguages(&NSArray::from_retained_slice(&languages));
    }

    perform(&image, &request, "Text recognition")?;

    let blocks: Vec<TextBlock> = observations::<VNRecognizedTextObservation>(&request)
        .iter()
        .filter_map(|observation| {
            let candidate = observation.topCandidates(1).firstObject()?;
            let text = candidate.string().to_string();
            let bounding_box = top_left_box(unsafe { observation.boundingBox() });

            Some(TextBlock {
                text: text.clone(),
                bounding_box,
                lines: vec![TextLine { text, bounding_box }],
                confidence: Some(candidate.confidence()),
            })
        })
        .collect();

    Ok(TextRecognitionResult {
        text: blocks
            .iter()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        blocks,
    })
}

/// Languages that text recognition supports at the accurate level.
pub fn text_recognition_status() -> FeatureStatus {
    let request = VNRecognizeTextRequest::new();
    let languages = unsafe { request.supportedRecognitionLanguagesAndReturnError() }
        .map(|languages| {
            languages
                .iter()
                .map(|language| language.to_string())
                .collect()
        })
        .unwrap_or_default();

    FeatureStatus::available_on_device(false).with_languages(languages)
}

// MARK: Barcodes

/// Vision symbology names and the format each one is reported as. Variants of a format
/// (micro, checksum and full-ASCII forms) are reported as that format, like iOS.
const BARCODE_SYMBOLOGIES: &[(&str, BarcodeFormat)] = &[
    ("VNBarcodeSymbologyAztec", BarcodeFormat::Aztec),
    ("VNBarcodeSymbologyCodabar", BarcodeFormat::Codabar),
    ("VNBarcodeSymbologyCode39", BarcodeFormat::Code39),
    ("VNBarcodeSymbologyCode39Checksum", BarcodeFormat::Code39),
    ("VNBarcodeSymbologyCode39FullASCII", BarcodeFormat::Code39),
    (
        "VNBarcodeSymbologyCode39FullASCIIChecksum",
        BarcodeFormat::Code39,
    ),
    ("VNBarcodeSymbologyCode93", BarcodeFormat::Code93),
    ("VNBarcodeSymbologyCode93i", BarcodeFormat::Code93),
    ("VNBarcodeSymbologyCode128", BarcodeFormat::Code128),
    ("VNBarcodeSymbologyDataMatrix", BarcodeFormat::DataMatrix),
    ("VNBarcodeSymbologyEAN8", BarcodeFormat::Ean8),
    ("VNBarcodeSymbologyEAN13", BarcodeFormat::Ean13),
    ("VNBarcodeSymbologyI2of5", BarcodeFormat::Itf),
    ("VNBarcodeSymbologyI2of5Checksum", BarcodeFormat::Itf),
    ("VNBarcodeSymbologyITF14", BarcodeFormat::Itf),
    ("VNBarcodeSymbologyPDF417", BarcodeFormat::Pdf417),
    ("VNBarcodeSymbologyMicroPDF417", BarcodeFormat::Pdf417),
    ("VNBarcodeSymbologyQR", BarcodeFormat::QrCode),
    ("VNBarcodeSymbologyMicroQR", BarcodeFormat::QrCode),
    ("VNBarcodeSymbologyUPCE", BarcodeFormat::UpcE),
];

/// The format and value for a Vision barcode. Vision reports UPC-A as EAN-13 with a
/// leading 0; such a code is by definition UPC-A, so it is reported as UPC-A with the
/// 12-digit value.
fn barcode_format_and_value(symbology: &str, payload: String) -> (BarcodeFormat, String) {
    let format = BARCODE_SYMBOLOGIES
        .iter()
        .find(|(name, _)| *name == symbology)
        .map_or(BarcodeFormat::Unknown, |(_, format)| *format);

    match payload.strip_prefix('0') {
        Some(upc) if format == BarcodeFormat::Ean13 && payload.len() == 13 => {
            (BarcodeFormat::UpcA, upc.to_string())
        }
        _ => (format, payload),
    }
}

/// The Vision symbologies that can produce `format`.
fn barcode_symbologies(format: BarcodeFormat) -> impl Iterator<Item = &'static str> {
    let produced_as = if format == BarcodeFormat::UpcA {
        BarcodeFormat::Ean13
    } else {
        format
    };
    BARCODE_SYMBOLOGIES
        .iter()
        .filter(move |(_, candidate)| *candidate == produced_as)
        .map(|(name, _)| *name)
}

/// Detect barcodes in an image using VNDetectBarcodesRequest.
///
/// `parsed_data` is always `None`: Vision decodes the payload text but does not interpret
/// it (as a URL, contact or Wi-Fi network, for example).
pub fn vision_detect_barcodes(image: ImageSource, options: BarcodeOptions) -> Result<Vec<Barcode>> {
    let image = load_image(image)?;
    let request = unsafe { VNDetectBarcodesRequest::new() };

    if !options.formats.is_empty() {
        // Setting a symbology this OS does not support makes the request fail.
        let supported: Vec<String> = unsafe { request.supportedSymbologiesAndReturnError() }
            .map(|symbologies| symbologies.iter().map(|name| name.to_string()).collect())
            .unwrap_or_default();
        let symbologies: Vec<Retained<NSString>> = options
            .formats
            .iter()
            .flat_map(|format| barcode_symbologies(*format))
            .filter(|name| supported.iter().any(|supported| supported == name))
            .map(NSString::from_str)
            .collect();

        if !symbologies.is_empty() {
            unsafe { request.setSymbologies(&NSArray::from_retained_slice(&symbologies)) };
        }
    }

    perform(&image, &request, "Barcode detection")?;

    Ok(observations::<VNBarcodeObservation>(&request)
        .iter()
        .filter_map(|observation| {
            let symbology = unsafe { observation.symbology() }.to_string();
            let payload = unsafe { observation.payloadStringValue() }
                .map(|payload| payload.to_string())
                .unwrap_or_default();
            let (format, raw_value) = barcode_format_and_value(&symbology, payload);

            (options.formats.is_empty() || options.formats.contains(&format)).then(|| Barcode {
                format,
                raw_value,
                bounding_box: top_left_box(unsafe { observation.boundingBox() }),
                parsed_data: None,
            })
        })
        .collect())
}

// MARK: Faces

/// Detect faces with Vision. Smile and eye state come from Core Image, because Vision has
/// no classifier for them, and are matched to Vision's faces by overlap.
pub fn vision_detect_faces(image: ImageSource, options: FaceOptions) -> Result<Vec<Face>> {
    let image = load_image(image)?;
    let handler = request_handler(&image);
    let rectangles = unsafe { VNDetectFaceRectanglesRequest::new() };
    perform_with(&handler, &rectangles, "Face detection")?;

    let mut faces = observations::<VNFaceObservation>(&rectangles);
    if options.detect_landmarks && !faces.is_empty() {
        // A landmarks request that finds the faces itself reports a roll and yaw of 0, so
        // it gets the faces, with their pose, from the rectangles request.
        let landmarks = unsafe { VNDetectFaceLandmarksRequest::new() };
        unsafe { landmarks.setInputFaceObservations(Some(&NSArray::from_retained_slice(&faces))) };
        perform_with(&handler, &landmarks, "Face landmark detection")?;
        faces = observations::<VNFaceObservation>(&landmarks);
    }
    let attribute_candidates = if options.classify_attributes && !faces.is_empty() {
        face_attributes(&image)
    } else {
        vec![]
    };

    Ok(faces
        .iter()
        .map(|observation| {
            let face_box = unsafe { observation.boundingBox() };

            Face {
                bounding_box: top_left_box(face_box),
                landmarks: options
                    .detect_landmarks
                    .then(|| unsafe { observation.landmarks() })
                    .flatten()
                    .map(|landmarks| face_landmarks(&landmarks, face_box)),
                attributes: options
                    .classify_attributes
                    .then(|| matching_attributes(face_box, &attribute_candidates))
                    .flatten(),
                roll_angle: unsafe { observation.roll() }.map(|roll| degrees(&roll)),
                yaw_angle: unsafe { observation.yaw() }.map(|yaw| degrees(&yaw)),
            }
        })
        .collect())
}

/// Landmark points converted from Vision's face-box space to the whole image (still
/// bottom-left origin).
fn image_points(
    region: Option<Retained<VNFaceLandmarkRegion2D>>,
    face_box: NSRect,
) -> Vec<NSPoint> {
    let Some(region) = region else {
        return vec![];
    };
    let count = unsafe { region.pointCount() };
    let points = unsafe { region.normalizedPoints() };
    if count == 0 || points.is_null() {
        return vec![];
    }

    unsafe { std::slice::from_raw_parts(points, count) }
        .iter()
        .map(|point| NSPoint {
            x: face_box.origin.x + point.x * face_box.size.width,
            y: face_box.origin.y + point.y * face_box.size.height,
        })
        .collect()
}

fn centroid(points: &[NSPoint]) -> Option<NSPoint> {
    if points.is_empty() {
        return None;
    }
    let count = points.len() as f64;
    let (x, y) = points.iter().fold((0.0, 0.0), |memo, point| {
        (memo.0 + point.x, memo.1 + point.y)
    });
    Some(NSPoint {
        x: x / count,
        y: y / count,
    })
}

fn face_landmarks(landmarks: &VNFaceLandmarks2D, face_box: NSRect) -> FaceLandmarks {
    let region_centre = |region| centroid(&image_points(region, face_box));
    let (left_eye, right_eye, nose, lips) = unsafe {
        (
            region_centre(landmarks.leftPupil()).or_else(|| region_centre(landmarks.leftEye())),
            region_centre(landmarks.rightPupil()).or_else(|| region_centre(landmarks.rightEye())),
            region_centre(landmarks.nose()),
            image_points(landmarks.outerLips(), face_box),
        )
    };
    let leftmost = lips.iter().min_by(|a, b| a.x.total_cmp(&b.x));
    let rightmost = lips.iter().max_by(|a, b| a.x.total_cmp(&b.x));

    FaceLandmarks {
        left_eye: left_eye.map(top_left_point),
        right_eye: right_eye.map(top_left_point),
        nose: nose.map(top_left_point),
        mouth_left: leftmost.copied().map(top_left_point),
        mouth_right: rightmost.copied().map(top_left_point),
    }
}

/// A face found by Core Image, with its bounds normalized like Vision's (bottom-left
/// origin, relative to the upright image).
struct FaceAttributeCandidate {
    bounds: NSRect,
    attributes: FaceAttributes,
}

/// Core Image reports yes/no flags, which are returned as probabilities of 0 or 1.
fn face_attributes(image: &LoadedImage) -> Vec<FaceAttributeCandidate> {
    unsafe {
        let upright = image
            .image
            .imageByApplyingOrientation(image.orientation as i32);
        let extent = upright.extent();
        if extent.size.width <= 0.0 || extent.size.height <= 0.0 {
            return vec![];
        }

        let accuracy: &AnyObject = CIDetectorAccuracyHigh;
        let detector_options =
            NSDictionary::<NSString, AnyObject>::from_slices(&[CIDetectorAccuracy], &[accuracy]);
        let Some(detector) = CIDetector::detectorOfType_context_options(
            CIDetectorTypeFace,
            None,
            Some(&detector_options),
        ) else {
            return vec![];
        };

        let enabled = NSNumber::numberWithBool(true);
        let feature_options = NSDictionary::<NSString, AnyObject>::from_slices(
            &[CIDetectorSmile, CIDetectorEyeBlink],
            &[&*enabled, &*enabled],
        );

        detector
            .featuresInImage_options(&upright, Some(&feature_options))
            .iter()
            .filter_map(|feature| feature.downcast::<CIFaceFeature>().ok())
            .map(|face| {
                let bounds = face.bounds();
                FaceAttributeCandidate {
                    bounds: NSRect::new(
                        NSPoint {
                            x: (bounds.origin.x - extent.origin.x) / extent.size.width,
                            y: (bounds.origin.y - extent.origin.y) / extent.size.height,
                        },
                        objc2_foundation::NSSize {
                            width: bounds.size.width / extent.size.width,
                            height: bounds.size.height / extent.size.height,
                        },
                    ),
                    attributes: FaceAttributes {
                        smiling_probability: Some(if face.hasSmile() { 1.0 } else { 0.0 }),
                        left_eye_open_probability: Some(if face.leftEyeClosed() {
                            0.0
                        } else {
                            1.0
                        }),
                        right_eye_open_probability: Some(if face.rightEyeClosed() {
                            0.0
                        } else {
                            1.0
                        }),
                    },
                }
            })
            .collect()
    }
}

/// Intersection over union of two rectangles.
fn overlap(a: NSRect, b: NSRect) -> f64 {
    let width =
        (a.origin.x + a.size.width).min(b.origin.x + b.size.width) - a.origin.x.max(b.origin.x);
    let height =
        (a.origin.y + a.size.height).min(b.origin.y + b.size.height) - a.origin.y.max(b.origin.y);
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }

    let intersection = width * height;
    let union = a.size.width * a.size.height + b.size.width * b.size.height - intersection;
    if union > 0.0 {
        intersection / union
    } else {
        0.0
    }
}

fn matching_attributes(
    face_box: NSRect,
    candidates: &[FaceAttributeCandidate],
) -> Option<FaceAttributes> {
    candidates
        .iter()
        .map(|candidate| (overlap(candidate.bounds, face_box), candidate))
        .filter(|(score, _)| *score >= MIN_FACE_MATCH_OVERLAP)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, candidate)| candidate.attributes.clone())
}

// MARK: Classification

/// Classify an image using VNClassifyImageRequest. Returns the most confident labels
/// first.
pub fn vision_classify_image(
    image: ImageSource,
    options: ClassificationOptions,
) -> Result<Vec<Classification>> {
    let image = load_image(image)?;
    let request = unsafe { VNClassifyImageRequest::new() };

    perform(&image, &request, "Image classification")?;

    let min_confidence = options
        .min_confidence
        .unwrap_or(DEFAULT_MIN_CLASSIFICATION_CONFIDENCE);
    let max_results = options.max_results.unwrap_or(DEFAULT_MAX_CLASSIFICATIONS) as usize;
    let mut classifications: Vec<Classification> =
        observations::<VNClassificationObservation>(&request)
            .iter()
            .map(|observation| Classification {
                identifier: unsafe { observation.identifier() }.to_string(),
                confidence: unsafe { observation.confidence() },
            })
            .filter(|classification| classification.confidence >= min_confidence)
            .collect();

    classifications.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
    classifications.truncate(max_results);

    Ok(classifications)
}

#[cfg(test)]
mod vision_tests {
    use super::*;

    #[test]
    fn barcode_formats_follow_the_ios_mapping() {
        assert_eq!(
            barcode_format_and_value("VNBarcodeSymbologyEAN13", "0036000291452".to_string()),
            (BarcodeFormat::UpcA, "036000291452".to_string())
        );
        assert_eq!(
            barcode_format_and_value("VNBarcodeSymbologyEAN13", "4006381333931".to_string()),
            (BarcodeFormat::Ean13, "4006381333931".to_string())
        );
        assert_eq!(
            barcode_format_and_value("VNBarcodeSymbologyGS1DataBar", "0101234".to_string()).0,
            BarcodeFormat::Unknown
        );
    }
}

// =============================================================================
// LLM - Language Model (FoundationModels)
// =============================================================================

use crate::models::{
    LlmAvailability, LlmGenerateOptions, LlmGenerateResult, LlmModelInfo, LlmRewriteOptions,
    LlmRewriteResult, LlmSessionId, LlmSessionOptions, LlmStreamEvent, LlmSummarizeOptions,
    LlmSummarizeResult,
};

pub use llm_ffi::{
    llm_check_availability, llm_create_session, llm_destroy_session, llm_generate,
    llm_generate_stream, llm_get_model_info, llm_session_send, llm_session_send_stream,
};

pub fn llm_summarize(options: LlmSummarizeOptions) -> Result<LlmSummarizeResult> {
    let prompt = format!(
        "Summarize the following text concisely:\n\n{}",
        options.text
    );
    let gen_options = LlmGenerateOptions::new(prompt)
        .system_prompt(
            "You are a text summarization assistant. Provide concise, accurate summaries.",
        )
        .temperature(0.3)
        .max_tokens(512);
    let result = llm_generate(gen_options)?;
    Ok(LlmSummarizeResult {
        summary: result.content,
        model: result.model,
    })
}

pub fn llm_rewrite(options: LlmRewriteOptions) -> Result<LlmRewriteResult> {
    let tone_instruction = match options.tone {
        Some(crate::models::LlmRewriteTone::Casual) => "in a casual, friendly tone",
        Some(crate::models::LlmRewriteTone::Formal) => "in a formal, professional tone",
        Some(crate::models::LlmRewriteTone::Professional) => "in a polished, professional tone",
        None => "improving clarity and style",
    };
    let prompt = format!(
        "Rewrite the following text {tone_instruction}:\n\n{}",
        options.text
    );
    let gen_options = LlmGenerateOptions::new(prompt)
        .system_prompt(
            "You are a text rewriting assistant. Rewrite the text as instructed, preserving the original meaning.",
        )
        .temperature(0.5)
        .max_tokens(1024);
    let result = llm_generate(gen_options)?;
    Ok(LlmRewriteResult {
        rewritten_text: result.content,
        model: result.model,
    })
}

#[cfg(has_swift_bridge)]
mod llm_ffi {
    use super::swift_json;
    use super::*;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_void};

    type StreamHandler = dyn FnMut(LlmStreamEvent) -> Result<()>;
    type StreamCallback = extern "C" fn(*mut c_void, *const c_char) -> i32;

    const CONTINUE_STREAM: i32 = 0;
    const STOP_STREAM: i32 = 1;

    struct StreamContext {
        on_event: Box<StreamHandler>,
        error: Option<Error>,
    }

    extern "C" {
        fn swift_llm_check_availability() -> *mut c_char;
        fn swift_llm_get_model_info() -> *mut c_char;
        fn swift_llm_generate(options_json: *const c_char) -> *mut c_char;
        fn swift_llm_generate_stream(
            options_json: *const c_char,
            context: *mut c_void,
            callback: StreamCallback,
        ) -> *mut c_char;
        fn swift_llm_create_session(options_json: *const c_char) -> *mut c_char;
        fn swift_llm_session_send(session_id: *const c_char, message: *const c_char)
            -> *mut c_char;
        fn swift_llm_session_send_stream(
            session_id: *const c_char,
            message: *const c_char,
            context: *mut c_void,
            callback: StreamCallback,
        ) -> *mut c_char;
        fn swift_llm_destroy_session(session_id: *const c_char) -> i32;
        fn swift_llm_free_string(ptr: *mut c_char);
    }

    fn generation_failed(message: String) -> Error {
        Error::LlmGenerationFailed { message }
    }

    fn take_string(ptr: *mut c_char) -> Option<String> {
        unsafe { swift_json::take_string(ptr, swift_llm_free_string) }
    }

    /// Parse a JSON string returned from Swift FFI, freeing the C string.
    fn parse_swift_json<T: serde::de::DeserializeOwned>(ptr: *mut c_char) -> Result<T> {
        let json = take_string(ptr)
            .ok_or_else(|| generation_failed("Swift FFI returned null".to_string()))?;
        swift_json::parse(&json, generation_failed)
    }

    fn to_json_c_string<T: serde::Serialize>(value: &T) -> Result<CString> {
        let json = serde_json::to_string(value)
            .map_err(|e| generation_failed(format!("Failed to serialize options: {e}")))?;
        CString::new(json).map_err(|e| Error::InvalidArgument {
            message: format!("Invalid options string: {e}"),
        })
    }

    fn to_c_string(value: String, what: &str) -> Result<CString> {
        CString::new(value).map_err(|e| Error::InvalidArgument {
            message: format!("Invalid {what}: {e}"),
        })
    }

    /// Called by Swift for each event, one call at a time (the bridge serializes them).
    /// Returns `STOP_STREAM` once the handler failed or the bridge sent an event this crate
    /// cannot parse; Swift then ends the generation and does not call again.
    extern "C" fn on_stream_event(ctx: *mut c_void, json: *const c_char) -> i32 {
        if json.is_null() || ctx.is_null() {
            return STOP_STREAM;
        }

        let context = unsafe { &mut *(ctx as *mut StreamContext) };
        if context.error.is_some() {
            return STOP_STREAM;
        }

        let json_str = unsafe { CStr::from_ptr(json).to_string_lossy() };
        let result = serde_json::from_str::<LlmStreamEvent>(&json_str)
            .map_err(|e| {
                generation_failed(format!(
                    "Swift bridge sent an invalid stream event ({e}): {json_str}"
                ))
            })
            .and_then(|event| (context.on_event)(event));

        match result {
            Ok(()) => CONTINUE_STREAM,
            Err(error) => {
                context.error = Some(error);
                STOP_STREAM
            }
        }
    }

    fn new_stream_context<F>(on_event: F) -> Box<StreamContext>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        Box::new(StreamContext {
            on_event: Box::new(on_event),
            error: None,
        })
    }

    fn run_stream<F>(
        on_event: F,
        start: impl FnOnce(*mut c_void, StreamCallback) -> *mut c_char,
    ) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let mut context = new_stream_context(on_event);
        let ctx = (&mut *context) as *mut StreamContext as *mut c_void;
        let failure = take_string(start(ctx, on_stream_event));
        finish_stream(&mut context, failure)
    }

    /// Turn the outcome of a streaming bridge call into the stream's result.
    ///
    /// A bridge failure is sent to the handler as an `Error` event and returned typed. A
    /// handler failure is returned as is, without another call to the handler.
    fn finish_stream(context: &mut StreamContext, failure: Option<String>) -> Result<()> {
        if let Some(error) = context.error.take() {
            return Err(error);
        }
        let Some(json) = failure else {
            return Ok(());
        };
        let error = swift_json::error_from(&json).unwrap_or_else(|| {
            generation_failed(format!("Swift bridge sent an invalid error: {json}"))
        });
        // The bridge failure is the cause; a handler that also fails to receive it must not
        // replace it.
        let _ = (context.on_event)(LlmStreamEvent::Error {
            message: error.to_string(),
        });
        Err(error)
    }

    pub fn llm_check_availability() -> Result<LlmAvailability> {
        parse_swift_json(unsafe { swift_llm_check_availability() })
    }

    pub fn llm_get_model_info() -> Result<LlmModelInfo> {
        parse_swift_json(unsafe { swift_llm_get_model_info() })
    }

    pub fn llm_generate(options: LlmGenerateOptions) -> Result<LlmGenerateResult> {
        let c_json = to_json_c_string(&options)?;
        parse_swift_json(unsafe { swift_llm_generate(c_json.as_ptr()) })
    }

    pub fn llm_generate_stream<F>(options: LlmGenerateOptions, on_event: F) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let c_json = to_json_c_string(&options)?;
        run_stream(on_event, |ctx, callback| unsafe {
            swift_llm_generate_stream(c_json.as_ptr(), ctx, callback)
        })
    }

    pub fn llm_create_session(options: LlmSessionOptions) -> Result<LlmSessionId> {
        let c_json = to_json_c_string(&options)?;
        parse_swift_json(unsafe { swift_llm_create_session(c_json.as_ptr()) })
    }

    pub fn llm_session_send(
        session_id: LlmSessionId,
        message: String,
    ) -> Result<LlmGenerateResult> {
        let c_session = to_c_string(session_id, "session ID")?;
        let c_message = to_c_string(message, "message")?;
        parse_swift_json(unsafe { swift_llm_session_send(c_session.as_ptr(), c_message.as_ptr()) })
    }

    pub fn llm_session_send_stream<F>(
        session_id: LlmSessionId,
        message: String,
        on_event: F,
    ) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let c_session = to_c_string(session_id, "session ID")?;
        let c_message = to_c_string(message, "message")?;
        run_stream(on_event, |ctx, callback| unsafe {
            swift_llm_session_send_stream(c_session.as_ptr(), c_message.as_ptr(), ctx, callback)
        })
    }

    pub fn llm_destroy_session(session_id: LlmSessionId) -> Result<()> {
        let c_session = to_c_string(session_id.clone(), "session ID")?;
        if unsafe { swift_llm_destroy_session(c_session.as_ptr()) } == 0 {
            Ok(())
        } else {
            Err(Error::LlmSessionNotFound { session_id })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        fn recording_context() -> (Box<StreamContext>, Rc<RefCell<Vec<LlmStreamEvent>>>) {
            let events = Rc::new(RefCell::new(Vec::new()));
            let sink = Rc::clone(&events);
            let context = new_stream_context(move |event| {
                sink.borrow_mut().push(event);
                Ok(())
            });
            (context, events)
        }

        #[test]
        fn invalid_stream_event_fails_the_stream() {
            let (mut context, events) = recording_context();
            let ctx = (&mut *context) as *mut StreamContext as *mut c_void;

            let status = on_stream_event(ctx, c"{\"type\":\"toolCall\",\"tool_call\":{}}".as_ptr());
            let result = finish_stream(&mut context, None);

            assert_eq!(status, STOP_STREAM);
            assert!(events.borrow().is_empty());
            assert!(
                matches!(result, Err(Error::LlmGenerationFailed { message }) if message.contains("invalid stream event"))
            );
        }

        #[test]
        fn bridge_failure_keeps_its_error_type() {
            let (mut context, events) = recording_context();
            let failure = r#"{"error":"Context window exceeded","code":"LLM_CONTEXT_EXCEEDED"}"#;

            let result = finish_stream(&mut context, Some(failure.to_string()));

            assert!(matches!(result, Err(Error::LlmContextExceeded { .. })));
            assert!(
                matches!(&events.borrow()[..], [LlmStreamEvent::Error { message }] if message.contains("Context window exceeded"))
            );
        }
    }
}

/// Used when the Swift bridge did not compile; see build.rs.
#[cfg(not(has_swift_bridge))]
mod llm_ffi {
    use super::*;

    const UNAVAILABLE_REASON: &str =
        "FoundationModels bridge not built (requires the macOS 26 SDK)";

    fn unavailable() -> Error {
        Error::LlmNotAvailable {
            reason: UNAVAILABLE_REASON.to_string(),
        }
    }

    pub fn llm_check_availability() -> Result<LlmAvailability> {
        Ok(LlmAvailability {
            available: false,
            reason: Some(UNAVAILABLE_REASON.to_string()),
        })
    }

    pub fn llm_get_model_info() -> Result<LlmModelInfo> {
        Err(unavailable())
    }

    pub fn llm_generate(_options: LlmGenerateOptions) -> Result<LlmGenerateResult> {
        Err(unavailable())
    }

    pub fn llm_generate_stream<F>(_options: LlmGenerateOptions, _on_event: F) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        Err(unavailable())
    }

    pub fn llm_create_session(_options: LlmSessionOptions) -> Result<LlmSessionId> {
        Err(unavailable())
    }

    pub fn llm_session_send(
        _session_id: LlmSessionId,
        _message: String,
    ) -> Result<LlmGenerateResult> {
        Err(unavailable())
    }

    pub fn llm_session_send_stream<F>(
        _session_id: LlmSessionId,
        _message: String,
        _on_event: F,
    ) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        Err(unavailable())
    }

    pub fn llm_destroy_session(_session_id: LlmSessionId) -> Result<()> {
        Err(unavailable())
    }
}
