//! macOS-specific implementations using Apple frameworks.
//!
//! This module provides real implementations of device AI capabilities for macOS
//! using Apple's Vision, NaturalLanguage, and AppKit frameworks via objc2 bindings.

use crate::models::{
    Barcode, BarcodeFormat, BarcodeOptions, BoundingBox, Classification, ClassificationOptions,
    Face, FaceLandmarks, FaceOptions, ImageSource, LanguageAlternative, LanguageIdentification,
    OcrOptions, Point, RecognitionLevel, SynthesisOptions, TextBlock, TextLine,
    TextRecognitionResult, Translation, Voice, VoiceGender, VoiceQuality,
};
use crate::speech_live_ctrl::{self, LiveAction};
use crate::{Error, Result};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send, AnyThread};
use objc2_foundation::{NSData, NSDictionary, NSError, NSNumber, NSString};

// =============================================================================
// Helper: Decode image data
// =============================================================================

/// Decode base64 image data to raw bytes
fn decode_image_source(image: &ImageSource) -> Result<Vec<u8>> {
    match image {
        ImageSource::Base64(data) => {
            // Remove data URI prefix if present
            let base64_data = if data.contains(',') {
                data.split(',').next_back().unwrap_or(data)
            } else {
                data.as_str()
            };

            use base64::Engine;
            base64::engine::general_purpose::STANDARD
                .decode(base64_data)
                .map_err(|e| Error::ImageProcessingFailed {
                    message: format!("Failed to decode base64 image: {e}"),
                })
        }
        ImageSource::Bytes(bytes) => Ok(bytes.clone()),
        ImageSource::FilePath(path) => {
            std::fs::read(path).map_err(|e| Error::ImageProcessingFailed {
                message: format!("Failed to read image file: {e}"),
            })
        }
    }
}

// =============================================================================
// Helper: Extract confidence from SFTranscription segments
// =============================================================================

/// Average confidence of an `SFTranscription`'s segments.
///
/// Speech reports 0.0 for every segment of a partial result, which means "no score yet",
/// so an all-zero transcription has no confidence.
unsafe fn extract_transcription_confidence(transcription: *mut AnyObject) -> Option<f32> {
    if transcription.is_null() {
        return None;
    }

    let segments: *mut AnyObject = msg_send![transcription, segments];
    if segments.is_null() {
        return None;
    }

    let count: usize = msg_send![segments, count];
    if count == 0 {
        return None;
    }

    let mut total_confidence: f32 = 0.0;
    for i in 0..count {
        let segment: *mut AnyObject = msg_send![segments, objectAtIndex: i];
        if !segment.is_null() {
            let conf: f32 = msg_send![segment, confidence];
            total_confidence += conf;
        }
    }

    (total_confidence > 0.0).then(|| total_confidence / count as f32)
}

// =============================================================================
// Language Identification
// =============================================================================

/// Identify the language of the given text using NLLanguageRecognizer.
pub fn text_identify_language(text: &str) -> Result<LanguageIdentification> {
    use objc2_natural_language::NLLanguageRecognizer;

    // Create the language recognizer
    let recognizer = unsafe { NLLanguageRecognizer::new() };

    // Create NSString from the input text
    let ns_text = NSString::from_str(text);

    // Process the text
    unsafe {
        recognizer.processString(&ns_text);
    }

    // Get the dominant language
    let dominant_language = unsafe { recognizer.dominantLanguage() };

    let language = match dominant_language {
        Some(lang) => lang.to_string(),
        None => {
            return Err(Error::TextProcessingFailed {
                message: "Could not identify language".to_string(),
            });
        }
    };

    // Get hypothesis with confidence
    let hypotheses = unsafe { recognizer.languageHypothesesWithMaximum(5) };

    // Get all keys and build alternatives list
    let all_keys = hypotheses.allKeys();
    let mut primary_confidence = 1.0f32;
    let mut alternatives: Vec<LanguageAlternative> = Vec::new();

    for key in all_keys.iter() {
        let lang_code = key.to_string();
        if let Some(value) = hypotheses.objectForKey(&*key) {
            let confidence = value.doubleValue() as f32;
            if lang_code == language {
                primary_confidence = confidence;
            } else {
                alternatives.push(LanguageAlternative {
                    language: lang_code,
                    confidence,
                });
            }
        }
    }

    // Sort alternatives by confidence descending
    alternatives.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Reset the recognizer for future use
    unsafe {
        recognizer.reset();
    }

    Ok(LanguageIdentification {
        language,
        confidence: primary_confidence,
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

use block2::StackBlock;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Recognize speech from the microphone (one-shot).
pub fn speech_recognize(
    options: crate::models::RecognitionOptions,
) -> Result<crate::models::RecognitionResult> {
    // Check if we're using an audio file or microphone
    match &options.audio_source {
        Some(crate::models::AudioSource::Base64(data)) => {
            speech_recognize_from_file_data(decode_audio_base64(data)?, &options)
        }
        Some(crate::models::AudioSource::Bytes(bytes)) => {
            speech_recognize_from_file_data(bytes.clone(), &options)
        }
        Some(crate::models::AudioSource::FilePath(path)) => {
            let data = std::fs::read(path).map_err(|e| Error::SpeechRecognitionFailed {
                message: format!("Failed to read audio file: {e}"),
            })?;
            speech_recognize_from_file_data(data, &options)
        }
        Some(crate::models::AudioSource::Microphone) | None => {
            speech_recognize_from_microphone(options)
        }
    }
}

/// Decode base64 audio data
fn decode_audio_base64(data: &str) -> Result<Vec<u8>> {
    // Remove data URI prefix if present
    let base64_data = if data.contains(',') {
        data.split(',').next_back().unwrap_or(data)
    } else {
        data
    };

    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(base64_data)
        .map_err(|e| Error::SpeechRecognitionFailed {
            message: format!("Failed to decode base64 audio: {e}"),
        })
}

unsafe fn create_available_speech_recognizer(
    options: &crate::models::RecognitionOptions,
) -> Result<*mut AnyObject> {
    let locale_str = options.language.as_deref().unwrap_or("en-US");
    let locale_ns = NSString::from_str(locale_str);

    let locale: *mut AnyObject = msg_send![class!(NSLocale), alloc];
    let locale: *mut AnyObject = msg_send![locale, initWithLocaleIdentifier: &*locale_ns];

    let recognizer: *mut AnyObject = msg_send![class!(SFSpeechRecognizer), alloc];
    let recognizer: *mut AnyObject = msg_send![recognizer, initWithLocale: locale];

    if recognizer.is_null() {
        return Err(Error::SpeechRecognitionFailed {
            message: "Failed to create speech recognizer".to_string(),
        });
    }

    let is_available: bool = msg_send![recognizer, isAvailable];
    if !is_available {
        return Err(Error::SpeechRecognitionFailed {
            message: "Speech recognizer not available".to_string(),
        });
    }

    // 0 = notDetermined, 1 = denied, 2 = restricted, 3 = authorized.
    let auth_status: isize = msg_send![class!(SFSpeechRecognizer), authorizationStatus];
    if auth_status == 1 || auth_status == 2 {
        return Err(Error::PermissionDenied {
            permission: "speech_recognition".to_string(),
        });
    }
    if auth_status == 0 {
        request_speech_authorization()?;
    }

    Ok(recognizer)
}

/// Prompts the user for speech-recognition permission when the status is
/// `notDetermined` and waits (bounded) for the answer.
///
/// The authorization handler runs on an arbitrary queue; its result is
/// relayed through a condvar. If the prompt never resolves (e.g. headless
/// launch), the bounded wait turns into an honest permission error instead
/// of a hang.
unsafe fn request_speech_authorization() -> Result<()> {
    const AUTH_TIMEOUT: Duration = Duration::from_secs(10);

    let status_data = Arc::new((Mutex::new(None::<isize>), Condvar::new()));
    let status_clone = status_data.clone();

    let block = StackBlock::new(move |status: isize| {
        let (lock, cvar) = &*status_clone;
        let mut data = lock.lock().unwrap_or_else(|e| e.into_inner());
        *data = Some(status);
        cvar.notify_one();
    });
    let block = block.copy();

    let _: () = msg_send![class!(SFSpeechRecognizer), requestAuthorization: &*block];

    let (lock, cvar) = &*status_data;
    let data = lock.lock().unwrap_or_else(|e| e.into_inner());
    let (data, timeout) = cvar
        .wait_timeout(data, AUTH_TIMEOUT)
        .unwrap_or_else(|e| e.into_inner());

    if timeout.timed_out() {
        return Err(Error::PermissionDenied {
            permission: "speech_recognition (authorization prompt timed out)".to_string(),
        });
    }

    // 3 = authorized; anything else after a prompt is a denial of some form.
    // `data` derefs to `Option<isize>` (None = spurious wakeup before the
    // handler ran — treat as denied).
    if *data == Some(3) {
        Ok(())
    } else {
        Err(Error::PermissionDenied {
            permission: "speech_recognition".to_string(),
        })
    }
}

/// Recognize speech from an audio file
fn speech_recognize_from_file_data(
    audio_data: Vec<u8>,
    options: &crate::models::RecognitionOptions,
) -> Result<crate::models::RecognitionResult> {
    unsafe {
        let recognizer = create_available_speech_recognizer(options)?;

        // Create NSURL for the audio data (we need to write to a temp file)
        let temp_dir = std::env::temp_dir();
        let temp_path = temp_dir.join(format!("speech_recognition_{}.wav", uuid::Uuid::new_v4()));
        std::fs::write(&temp_path, &audio_data).map_err(|e| Error::SpeechRecognitionFailed {
            message: format!("Failed to write temp audio file: {e}"),
        })?;

        let path_str = temp_path
            .to_str()
            .ok_or_else(|| Error::SpeechRecognitionFailed {
                message: "Invalid temp file path".to_string(),
            })?;
        let path_ns = NSString::from_str(path_str);
        let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*path_ns];

        // Create recognition request from URL
        let request: *mut AnyObject = msg_send![class!(SFSpeechURLRecognitionRequest), alloc];
        let request: *mut AnyObject = msg_send![request, initWithURL: url];

        if request.is_null() {
            let _ = std::fs::remove_file(&temp_path);
            return Err(Error::SpeechRecognitionFailed {
                message: "Failed to create recognition request".to_string(),
            });
        }

        let _: () = msg_send![request, setShouldReportPartialResults: false];

        // Shared result storage
        let result_data = Arc::new((
            Mutex::new(None::<Result<crate::models::RecognitionResult>>),
            Condvar::new(),
        ));
        let result_data_clone = result_data.clone();

        // Create completion block
        let block = StackBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
            let (lock, cvar) = &*result_data_clone;

            if !error.is_null() {
                // Get error description
                let desc: *mut AnyObject = msg_send![error, localizedDescription];
                let ns_str: &NSString = &*(desc as *const NSString);
                let error_msg = ns_str.to_string();

                let mut data = lock.lock().unwrap_or_else(|e| e.into_inner());
                *data = Some(Err(crate::Error::SpeechRecognitionFailed {
                    message: format!("Recognition error: {error_msg}"),
                }));
                cvar.notify_one();
                return;
            }

            if !result.is_null() {
                let is_final: bool = msg_send![result, isFinal];

                // Only process final results
                if is_final {
                    let best_transcription: *mut AnyObject = msg_send![result, bestTranscription];
                    if !best_transcription.is_null() {
                        let formatted_string: *mut AnyObject =
                            msg_send![best_transcription, formattedString];
                        if !formatted_string.is_null() {
                            let ns_str: &NSString = &*(formatted_string as *const NSString);
                            let text = ns_str.to_string();
                            let confidence = extract_transcription_confidence(best_transcription);

                            let mut data = lock.lock().unwrap_or_else(|e| e.into_inner());
                            *data = Some(Ok(crate::models::RecognitionResult {
                                text,
                                confidence,
                                is_final: true,
                                alternatives: vec![],
                            }));
                            cvar.notify_one();
                        }
                    }
                }
            }
        });
        let block = block.copy();

        // Start recognition task
        let task: *mut AnyObject =
            msg_send![recognizer, recognitionTaskWithRequest: request, resultHandler: &*block];

        if task.is_null() {
            let _ = std::fs::remove_file(&temp_path);
            return Err(Error::SpeechRecognitionFailed {
                message: "Failed to start recognition task".to_string(),
            });
        }

        // Wait for result with timeout (30 seconds for file processing)
        let (lock, cvar) = &*result_data;
        let result = {
            let data = lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut wait_result = cvar
                .wait_timeout(data, Duration::from_secs(30))
                .unwrap_or_else(|e| e.into_inner());

            if wait_result.1.timed_out() {
                let _ = std::fs::remove_file(&temp_path);
                return Err(Error::SpeechRecognitionFailed {
                    message: "Speech recognition timed out - no response from recognizer"
                        .to_string(),
                });
            }

            wait_result.0.take()
        };

        // Clean up temp file
        let _ = std::fs::remove_file(&temp_path);

        match result {
            Some(Ok(res)) => Ok(res),
            Some(Err(e)) => Err(e),
            None => Err(Error::SpeechRecognitionFailed {
                message: "No speech recognized in audio file".to_string(),
            }),
        }
    }
}

/// Shared mutable state of a live recognition session.
///
/// The recognition handler (arbitrary queue) updates `best`/`final_result`
/// and notifies; the session loop on the caller's thread reads snapshots
/// and drives [`crate::speech_live_ctrl`] decisions.
#[derive(Default)]
struct LiveSession {
    /// Best accumulated transcription so far (partial or final).
    best: Option<crate::models::RecognitionResult>,
    /// Final result delivered by the recognizer (isFinal = true).
    final_result: Option<crate::models::RecognitionResult>,
    /// Fatal recognizer error (handler delivers `error != nil`).
    error: Option<crate::Error>,
    /// Instant of the last recognition result (partial included).
    last_change: Option<std::time::Instant>,
}

impl LiveSession {
    /// Builds a state-machine snapshot. `last_change` is converted from a
    /// wall-clock instant to "elapsed at arrival" (the machine's scale).
    fn snapshot(
        &self,
        now: std::time::Instant,
        started: std::time::Instant,
    ) -> speech_live_ctrl::LiveState {
        speech_live_ctrl::LiveState {
            have_text: self
                .best
                .as_ref()
                .is_some_and(|r| !r.text.trim().is_empty()),
            last_change: self
                .last_change
                .map(|t| t.saturating_duration_since(started)),
            // `elapsed` is time since session start.
            elapsed: now.saturating_duration_since(started),
            end_audio_sent: false,
            end_audio_at: None,
        }
    }
}

/// Recognize speech from microphone (live input)
fn speech_recognize_from_microphone(
    options: crate::models::RecognitionOptions,
) -> Result<crate::models::RecognitionResult> {
    /// Tick of the session decision loop.
    const TICK: Duration = Duration::from_millis(200);

    unsafe {
        let recognizer = create_available_speech_recognizer(&options)?;

        // Create audio engine and request
        let audio_engine: *mut AnyObject = msg_send![class!(AVAudioEngine), new];
        let input_node: *mut AnyObject = msg_send![audio_engine, inputNode];

        let request: *mut AnyObject = msg_send![class!(SFSpeechAudioBufferRecognitionRequest), new];
        // Partial results are required: with `false` the recognizer only
        // reports a final result after `endAudio`, so silence detection
        // (which is what sends `endAudio`) would never fire.
        let _: () = msg_send![request, setShouldReportPartialResults: true];

        // Configure audio session
        let session: *mut AnyObject = msg_send![class!(AVAudioSession), sharedInstance];
        let category = NSString::from_str("AVAudioSessionCategoryRecord");
        let mode = NSString::from_str("AVAudioSessionModeMeasurement");
        let mut session_error: *mut NSError = std::ptr::null_mut();
        let _: bool = msg_send![session, setCategory: &*category, mode: &*mode, options: 0usize, error: &mut session_error];
        let _: bool =
            msg_send![session, setActive: true, withOptions: 0usize, error: &mut session_error];

        // Shared result storage
        let session_state = Arc::new((Mutex::new(LiveSession::default()), Condvar::new()));
        let state_clone = session_state.clone();

        // Create completion block
        let block = StackBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
            let (lock, cvar) = &*state_clone;

            if !error.is_null() {
                let desc: *mut AnyObject = msg_send![error, localizedDescription];
                let ns_str: &NSString = &*(desc as *const NSString);
                let error_msg = ns_str.to_string();

                let mut data = lock.lock().unwrap_or_else(|e| e.into_inner());
                data.error = Some(crate::Error::SpeechRecognitionFailed {
                    message: format!("Recognition error: {error_msg}"),
                });
                cvar.notify_one();
                return;
            }

            if !result.is_null() {
                let best_transcription: *mut AnyObject = msg_send![result, bestTranscription];
                if best_transcription.is_null() {
                    return;
                }
                let formatted_string: *mut AnyObject =
                    msg_send![best_transcription, formattedString];
                if formatted_string.is_null() {
                    return;
                }
                let ns_str: &NSString = &*(formatted_string as *const NSString);
                let text = ns_str.to_string();

                let is_final: bool = msg_send![result, isFinal];
                let confidence = extract_transcription_confidence(best_transcription);
                let now = std::time::Instant::now();

                let mut data = lock.lock().unwrap_or_else(|e| e.into_inner());
                let recognized = crate::models::RecognitionResult {
                    text,
                    confidence,
                    is_final,
                    alternatives: vec![],
                };
                if is_final {
                    data.final_result = Some(recognized);
                } else {
                    data.best = Some(recognized);
                    data.last_change = Some(now);
                }
                cvar.notify_one();
            }
        });
        let block = block.copy();

        // Start recognition task
        let task: *mut AnyObject =
            msg_send![recognizer, recognitionTaskWithRequest: request, resultHandler: &*block];

        if task.is_null() {
            return Err(Error::SpeechRecognitionFailed {
                message: "Failed to start recognition task".to_string(),
            });
        }

        // Install tap on audio input
        let recording_format: *mut AnyObject = msg_send![input_node, outputFormatForBus: 0usize];
        let tap_block = StackBlock::new(move |buffer: *mut AnyObject, _when: *mut AnyObject| {
            let _: () = msg_send![request, appendAudioPCMBuffer: buffer];
        });
        let tap_block = tap_block.copy();

        let _: () = msg_send![input_node, installTapOnBus: 0usize, bufferSize: 1024u32, format: recording_format, block: &*tap_block];

        // Start audio engine
        let mut engine_error: *mut NSError = std::ptr::null_mut();
        let started: bool = msg_send![audio_engine, startAndReturnError: &mut engine_error];

        if !started {
            return Err(Error::SpeechRecognitionFailed {
                message: "Failed to start audio engine".to_string(),
            });
        }

        let started_at = std::time::Instant::now();
        let mut end_audio_sent = false;
        let mut end_audio_at: Option<std::time::Instant> = None;

        // Session decision loop: wake on every handler callback or TICK,
        // evaluate the state machine, send `endAudio` on end-of-utterance,
        // and finish as soon as a final result, an error, or a cancellation
        // boundary is reached.
        let outcome = 'session: loop {
            let (lock, cvar) = &*session_state;
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());

            loop {
                let now = std::time::Instant::now();

                // Fatal error from the handler → surface it as-is.
                if let Some(err) = data_take_error(&mut guard) {
                    break 'session Err(err);
                }
                // Final result delivered → done.
                if let Some(final_result) = guard.final_result.clone() {
                    break 'session Ok(final_result);
                }

                // Snapshot for the state machine. `last_change`/`end_audio_at`
                // are converted to the machine's "elapsed" scale.
                let mut snapshot = guard.snapshot(now, started_at);
                snapshot.end_audio_sent = end_audio_sent;
                snapshot.end_audio_at =
                    end_audio_at.map(|t| t.saturating_duration_since(started_at));

                match speech_live_ctrl::next_action(&snapshot) {
                    LiveAction::Continue => {
                        // The loop re-checks after each handler wakeup; fall
                        // through to the timed wait below.
                        break;
                    }
                    LiveAction::EndAudio => {
                        drop(guard);
                        let _: () = msg_send![request, endAudio];
                        end_audio_sent = true;
                        end_audio_at = Some(std::time::Instant::now());
                        // Re-acquire and continue waiting for the final result.
                        guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    }
                    LiveAction::CancelNoSpeech => {
                        break 'session Err(crate::Error::NoSpeechDetected);
                    }
                    LiveAction::CancelTimeout => {
                        // Grace expired after endAudio: prefer the best
                        // accumulated text over dropping the user's input.
                        match guard.best.clone() {
                            Some(best) if !best.text.trim().is_empty() => {
                                break 'session Ok(best);
                            }
                            _ => {
                                break 'session Err(Error::SpeechRecognitionFailed {
                                    message: "Speech recognition timed out".to_string(),
                                });
                            }
                        }
                    }
                }
            }

            // Timed wait: returns early on every handler notification.
            // The guard is dropped before the next outer iteration re-locks —
            // the outer `lock.lock()` would otherwise deadlock against this
            // still-held guard (std Mutex is not reentrant).
            let (guard2, _timeout) = cvar
                .wait_timeout(guard, TICK)
                .unwrap_or_else(|e| e.into_inner());
            drop(guard2);
        };

        // Cleanup: stop the engine, remove the tap, ensure `endAudio` was
        // delivered (harmless on early exits — the task is finishing anyway),
        // and deactivate the audio session.
        let _: () = msg_send![audio_engine, stop];
        let _: () = msg_send![input_node, removeTapOnBus: 0usize];
        if !end_audio_sent {
            let _: () = msg_send![request, endAudio];
        }
        let mut deactivate_error: *mut NSError = std::ptr::null_mut();
        let _: bool =
            msg_send![session, setActive: false, withOptions: 0usize, error: &mut deactivate_error];

        outcome
    }
}

/// Takes the session error if the handler delivered one.
fn data_take_error(session: &mut LiveSession) -> Option<crate::Error> {
    session.error.take()
}

// MARK: - Streaming Speech Recognition

struct StreamingSpeechSession {
    audio_engine: usize,
    input_node: usize,
    request: usize,
    task: usize,
    latest_result: Arc<Mutex<Option<crate::models::RecognitionResult>>>,
}

unsafe impl Send for StreamingSpeechSession {}
unsafe impl Sync for StreamingSpeechSession {}

static STREAMING_SESSIONS: std::sync::OnceLock<
    Mutex<std::collections::HashMap<String, StreamingSpeechSession>>,
> = std::sync::OnceLock::new();

fn get_streaming_sessions(
) -> &'static Mutex<std::collections::HashMap<String, StreamingSpeechSession>> {
    STREAMING_SESSIONS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

pub type SpeechTranscriptCallback =
    Arc<dyn Fn(crate::models::SpeechTranscriptEvent) + Send + Sync + 'static>;
static TRANSCRIPT_CALLBACK: std::sync::OnceLock<
    std::sync::RwLock<Option<SpeechTranscriptCallback>>,
> = std::sync::OnceLock::new();

fn get_transcript_callback() -> &'static std::sync::RwLock<Option<SpeechTranscriptCallback>> {
    TRANSCRIPT_CALLBACK.get_or_init(|| std::sync::RwLock::new(None))
}

/// Set a global callback to receive streaming speech transcript deltas.
pub fn set_speech_transcript_callback(callback: Option<SpeechTranscriptCallback>) {
    let mut lock = get_transcript_callback().write().unwrap();
    *lock = callback;
}

/// Start streaming speech recognition.
pub fn speech_recognize_start(
    options: crate::models::RecognitionOptions,
) -> Result<crate::models::SpeechSessionId> {
    unsafe {
        let recognizer = create_available_speech_recognizer(&options)?;

        let audio_engine: *mut AnyObject = msg_send![class!(AVAudioEngine), new];
        let input_node: *mut AnyObject = msg_send![audio_engine, inputNode];

        let request: *mut AnyObject = msg_send![class!(SFSpeechAudioBufferRecognitionRequest), new];
        let _: () = msg_send![request, setShouldReportPartialResults: true];

        let session: *mut AnyObject = msg_send![class!(AVAudioSession), sharedInstance];
        let category = NSString::from_str("AVAudioSessionCategoryRecord");
        let mode = NSString::from_str("AVAudioSessionModeMeasurement");
        let mut session_error: *mut NSError = std::ptr::null_mut();
        let _: bool = msg_send![session, setCategory: &*category, mode: &*mode, options: 0usize, error: &mut session_error];
        let _: bool =
            msg_send![session, setActive: true, withOptions: 0usize, error: &mut session_error];

        let session_id = uuid::Uuid::new_v4().to_string();
        let latest_result = Arc::new(Mutex::new(None));
        let latest_clone = latest_result.clone();
        let session_id_clone = session_id.clone();

        let block =
            block2::StackBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
                if !error.is_null() {
                    return;
                }
                if !result.is_null() {
                    let best_transcription: *mut AnyObject = msg_send![result, bestTranscription];
                    if best_transcription.is_null() {
                        return;
                    }
                    let formatted_string: *mut AnyObject =
                        msg_send![best_transcription, formattedString];
                    if formatted_string.is_null() {
                        return;
                    }
                    let ns_str: &NSString = &*(formatted_string as *const NSString);
                    let text = ns_str.to_string();

                    let is_final: bool = msg_send![result, isFinal];
                    let confidence = extract_transcription_confidence(best_transcription);

                    let recognition_result = crate::models::RecognitionResult {
                        text: text.clone(),
                        confidence,
                        is_final,
                        alternatives: vec![],
                    };

                    {
                        let mut lock = latest_clone.lock().unwrap_or_else(|e| e.into_inner());
                        *lock = Some(recognition_result);
                    }

                    if let Some(cb) = &*get_transcript_callback().read().unwrap() {
                        cb(crate::models::SpeechTranscriptEvent {
                            session_id: session_id_clone.clone(),
                            text,
                            confidence,
                            is_final,
                            alternatives: vec![],
                        });
                    }
                }
            });
        let block = block.copy();

        let task: *mut AnyObject =
            msg_send![recognizer, recognitionTaskWithRequest: request, resultHandler: &*block];
        if task.is_null() {
            return Err(Error::SpeechRecognitionFailed {
                message: "Failed to start recognition task".to_string(),
            });
        }

        let recording_format: *mut AnyObject = msg_send![input_node, outputFormatForBus: 0usize];
        let tap_block =
            block2::StackBlock::new(move |buffer: *mut AnyObject, _when: *mut AnyObject| {
                let _: () = msg_send![request, appendAudioPCMBuffer: buffer];
            });
        let tap_block = tap_block.copy();

        let _: () = msg_send![input_node, installTapOnBus: 0usize, bufferSize: 1024u32, format: recording_format, block: &*tap_block];

        let mut engine_error: *mut NSError = std::ptr::null_mut();
        let started: bool = msg_send![audio_engine, startAndReturnError: &mut engine_error];
        if !started {
            return Err(Error::SpeechRecognitionFailed {
                message: "Failed to start audio engine".to_string(),
            });
        }

        let _: *mut AnyObject = msg_send![audio_engine, retain];
        let _: *mut AnyObject = msg_send![input_node, retain];
        let _: *mut AnyObject = msg_send![request, retain];
        let _: *mut AnyObject = msg_send![task, retain];

        let streaming_session = StreamingSpeechSession {
            audio_engine: audio_engine as usize,
            input_node: input_node as usize,
            request: request as usize,
            task: task as usize,
            latest_result,
        };

        let mut sessions = get_streaming_sessions().lock().unwrap();
        sessions.insert(session_id.clone(), streaming_session);

        Ok(session_id)
    }
}

/// Stop streaming speech recognition and retrieve final transcription result.
pub fn speech_recognize_stop(
    session_id: crate::models::SpeechSessionId,
) -> Result<crate::models::RecognitionResult> {
    let session = {
        let mut sessions = get_streaming_sessions().lock().unwrap();
        sessions.remove(&session_id)
    };

    let session = match session {
        Some(s) => s,
        None => {
            return Err(Error::SpeechRecognitionFailed {
                message: format!("Speech session not found: {session_id}"),
            });
        }
    };

    unsafe {
        let audio_engine = session.audio_engine as *mut AnyObject;
        let input_node = session.input_node as *mut AnyObject;
        let request = session.request as *mut AnyObject;
        let task = session.task as *mut AnyObject;

        let _: () = msg_send![audio_engine, stop];
        let _: () = msg_send![input_node, removeTapOnBus: 0usize];
        let _: () = msg_send![request, endAudio];
        let _: () = msg_send![task, cancel];

        let _: () = msg_send![audio_engine, release];
        let _: () = msg_send![input_node, release];
        let _: () = msg_send![request, release];
        let _: () = msg_send![task, release];
    }

    let result = {
        let lock = session
            .latest_result
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        lock.clone().unwrap_or(crate::models::RecognitionResult {
            text: String::new(),
            confidence: None,
            is_final: true,
            alternatives: vec![],
        })
    };

    Ok(result)
}

// =============================================================================
// Speech Synthesis
// =============================================================================

/// Synthesize and speak text using NSSpeechSynthesizer.
pub fn speech_synthesize(text: &str, options: SynthesisOptions) -> Result<()> {
    unsafe {
        // Create NSSpeechSynthesizer
        let synthesizer: *mut AnyObject = msg_send![class!(NSSpeechSynthesizer), alloc];

        // Initialize with voice if specified
        let synthesizer: *mut AnyObject = if let Some(ref voice_id) = options.voice {
            let voice_str = NSString::from_str(voice_id);
            msg_send![synthesizer, initWithVoice: &*voice_str]
        } else {
            msg_send![synthesizer, init]
        };

        if synthesizer.is_null() {
            return Err(Error::SpeechSynthesisFailed {
                message: "Failed to create speech synthesizer".to_string(),
            });
        }

        // Set rate if specified (normal rate is about 180-200 words/min)
        if let Some(rate) = options.rate {
            // NSSpeechSynthesizer rate is words per minute, normalize around 175
            let words_per_minute: f32 = 175.0 * rate;
            let _: () = msg_send![synthesizer, setRate: words_per_minute];
        }

        // Set volume if specified
        if let Some(volume) = options.volume {
            let _: () = msg_send![synthesizer, setVolume: volume];
        }

        // Speak the text
        let ns_text = NSString::from_str(text);
        let success: bool = msg_send![synthesizer, startSpeakingString: &*ns_text];

        if !success {
            return Err(Error::SpeechSynthesisFailed {
                message: "Failed to start speaking".to_string(),
            });
        }

        // Wait for speech to complete
        loop {
            let is_speaking: bool = msg_send![synthesizer, isSpeaking];
            if !is_speaking {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        Ok(())
    }
}

/// Get available voices for speech synthesis.
pub fn speech_get_voices() -> Result<Vec<Voice>> {
    unsafe {
        // Get available voice identifiers
        let voice_ids: *mut AnyObject = msg_send![class!(NSSpeechSynthesizer), availableVoices];

        if voice_ids.is_null() {
            return Err(Error::SpeechSynthesisFailed {
                message: "Failed to get available voices".to_string(),
            });
        }

        let count: usize = msg_send![voice_ids, count];
        let mut voices = Vec::with_capacity(count);

        for i in 0..count {
            let voice_id: *mut AnyObject = msg_send![voice_ids, objectAtIndex: i];

            // Get voice attributes
            let attrs: *mut AnyObject =
                msg_send![class!(NSSpeechSynthesizer), attributesForVoice: voice_id];

            if attrs.is_null() {
                continue;
            }

            // Get voice name
            let name_key = NSString::from_str("VoiceName");
            let name: *mut AnyObject = msg_send![attrs, objectForKey: &*name_key];
            let name_str = if !name.is_null() {
                let s: *const AnyObject = name;
                let ns_str: &NSString = &*(s as *const NSString);
                ns_str.to_string()
            } else {
                "Unknown".to_string()
            };

            // Get language
            let lang_key = NSString::from_str("VoiceLocaleIdentifier");
            let lang: *mut AnyObject = msg_send![attrs, objectForKey: &*lang_key];
            let lang_str = if !lang.is_null() {
                let s: *const AnyObject = lang;
                let ns_str: &NSString = &*(s as *const NSString);
                ns_str.to_string()
            } else {
                "en-US".to_string()
            };

            // Get voice identifier as string
            let id_ns_str: &NSString = &*(voice_id as *const NSString);
            let id_str = id_ns_str.to_string();

            // Determine gender from voice name (heuristic)
            let gender = if name_str.to_lowercase().contains("female")
                || name_str.contains("Samantha")
                || name_str.contains("Victoria")
                || name_str.contains("Karen")
                || name_str.contains("Fiona")
            {
                Some(VoiceGender::Female)
            } else if name_str.to_lowercase().contains("male")
                || name_str.contains("Alex")
                || name_str.contains("Daniel")
                || name_str.contains("Fred")
            {
                Some(VoiceGender::Male)
            } else {
                None
            };

            // Check quality (premium voices have "Premium" or "Enhanced" in identifier)
            let quality = if id_str.contains("premium") || id_str.contains("Premium") {
                Some(VoiceQuality::Premium)
            } else if id_str.contains("enhanced") || id_str.contains("Enhanced") {
                Some(VoiceQuality::Enhanced)
            } else {
                Some(VoiceQuality::Default)
            };

            voices.push(Voice {
                id: id_str,
                name: name_str,
                language: lang_str,
                is_default: i == 0, // First voice is typically default
                quality,
                gender,
            });
        }

        Ok(voices)
    }
}

// =============================================================================
// Vision - Text Recognition (OCR)
// =============================================================================

/// Recognize text in an image using VNRecognizeTextRequest.
pub fn vision_recognize_text(
    image: ImageSource,
    options: OcrOptions,
) -> Result<TextRecognitionResult> {
    let data = decode_image_source(&image)?;

    use objc2_vision::{
        VNImageRequestHandler, VNRecognizeTextRequest, VNRequestTextRecognitionLevel,
    };

    unsafe {
        // Create NSData
        let ns_data = NSData::with_bytes(&data);

        // Create VNImageRequestHandler with empty options dictionary
        let empty_dict = objc2_foundation::NSDictionary::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &ns_data,
            &empty_dict,
        );

        // Create VNRecognizeTextRequest
        let request = VNRecognizeTextRequest::new();

        // Set recognition level
        let level = match options.recognition_level {
            Some(RecognitionLevel::Fast) => VNRequestTextRecognitionLevel::Fast,
            Some(RecognitionLevel::Accurate) | None => VNRequestTextRecognitionLevel::Accurate,
        };
        request.setRecognitionLevel(level);

        // Set languages if specified
        if !options.languages.is_empty() {
            let languages: Vec<Retained<NSString>> = options
                .languages
                .iter()
                .map(|l| NSString::from_str(l))
                .collect();
            let ns_array = objc2_foundation::NSArray::from_retained_slice(&languages);
            request.setRecognitionLanguages(&ns_array);
        }

        // Perform request — upcast VNRecognizeTextRequest -> VNImageBasedRequest -> VNRequest
        let request_as_vn: Retained<objc2_vision::VNRequest> =
            Retained::into_super(Retained::into_super(request.clone()));
        let requests = objc2_foundation::NSArray::from_retained_slice(&[request_as_vn]);

        handler
            .performRequests_error(&requests)
            .map_err(|e| Error::ImageProcessingFailed {
                message: format!("Text recognition failed: {e}"),
            })?;

        // Get results
        let results = request
            .results()
            .ok_or_else(|| Error::ImageProcessingFailed {
                message: "No results returned from request".to_string(),
            })?;

        let mut all_text = String::new();
        let mut blocks = Vec::new();

        for observation_obj in results {
            let observation = observation_obj
                .downcast::<objc2_vision::VNRecognizedTextObservation>()
                .ok()
                .ok_or_else(|| Error::ImageProcessingFailed {
                    message: "Failed to cast result to VNRecognizedTextObservation".to_string(),
                })?;

            let candidates = observation.topCandidates(1);
            if candidates.count() > 0 {
                let candidate = candidates.objectAtIndex(0);
                let text_ns: Retained<NSString> = candidate.string();
                let text_string = text_ns.to_string();
                let confidence = candidate.confidence();

                let bbox = observation.boundingBox();
                let width = bbox.size.width;
                let height = bbox.size.height;
                let x = bbox.origin.x;
                // Vision: bottom-left origin, normalized.
                // Tauri: top-left origin, normalized.
                // Flip Y.
                let y = 1.0 - bbox.origin.y - height;

                let bounding_box = BoundingBox {
                    x: x as f32,
                    y: y as f32,
                    width: width as f32,
                    height: height as f32,
                };

                // VNRecognizedText doesn't expose boundingBox directly easier than observation
                // observation is VNRecognizedTextObservation which has boundingBox
                // But we iterating over results which IS `Retained<VNRecognizedTextObservation>`

                if !all_text.is_empty() {
                    all_text.push('\n');
                }
                all_text.push_str(&text_string);

                blocks.push(TextBlock {
                    text: text_string.clone(),
                    bounding_box, // Placeholder as calculating from recognized text path is complex
                    lines: vec![TextLine {
                        text: text_string,
                        bounding_box,
                    }],
                    confidence: Some(confidence),
                });
            }
        }

        Ok(TextRecognitionResult {
            text: all_text,
            blocks,
        })
    }
}

// =============================================================================
// Vision - Barcode Detection
// =============================================================================

/// Detect barcodes in an image using VNDetectBarcodesRequest.
pub fn vision_detect_barcodes(
    image: ImageSource,
    _options: BarcodeOptions,
) -> Result<Vec<Barcode>> {
    let data = decode_image_source(&image)?;

    use objc2_vision::{VNDetectBarcodesRequest, VNImageRequestHandler};

    unsafe {
        let ns_data = NSData::with_bytes(&data);

        let empty_dict = objc2_foundation::NSDictionary::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &ns_data,
            &empty_dict,
        );

        let request = VNDetectBarcodesRequest::new();

        // Upcast VNDetectBarcodesRequest -> VNImageBasedRequest -> VNRequest
        let request_as_vn: Retained<objc2_vision::VNRequest> =
            Retained::into_super(Retained::into_super(request.clone()));
        let requests = objc2_foundation::NSArray::from_retained_slice(&[request_as_vn]);

        handler
            .performRequests_error(&requests)
            .map_err(|e| Error::ImageProcessingFailed {
                message: format!("Barcode detection failed: {e}"),
            })?;

        let results = request
            .results()
            .ok_or_else(|| Error::ImageProcessingFailed {
                message: "No results returned".to_string(),
            })?;

        let mut barcodes = Vec::new();

        for observation_obj in results {
            let observation = observation_obj
                .downcast::<objc2_vision::VNBarcodeObservation>()
                .ok()
                .ok_or_else(|| Error::ImageProcessingFailed {
                    message: "Failed to cast result to VNBarcodeObservation".to_string(),
                })?;

            let payload = observation.payloadStringValue();
            let raw_value = payload.map(|s| s.to_string()).unwrap_or_default();

            // Symbology
            let symbology = observation.symbology();
            let symbology_str = symbology.to_string();

            let format = match symbology_str.as_str() {
                s if s.contains("QR") => BarcodeFormat::QrCode,
                s if s.contains("EAN13") || s.contains("EAN-13") => BarcodeFormat::Ean13,
                s if s.contains("EAN8") || s.contains("EAN-8") => BarcodeFormat::Ean8,
                s if s.contains("Code128") => BarcodeFormat::Code128,
                s if s.contains("Code39") => BarcodeFormat::Code39,
                s if s.contains("Code93") => BarcodeFormat::Code93,
                s if s.contains("Codabar") => BarcodeFormat::Codabar,
                s if s.contains("ITF") || s.contains("I2of5") => BarcodeFormat::Itf,
                s if s.contains("UPCE") => BarcodeFormat::UpcE,
                s if s.contains("PDF417") => BarcodeFormat::Pdf417,
                s if s.contains("Aztec") => BarcodeFormat::Aztec,
                s if s.contains("DataMatrix") => BarcodeFormat::DataMatrix,
                _ => BarcodeFormat::QrCode, // Default
            };

            let bbox = observation.boundingBox();
            // Vision: bottom-left origin, normalized.
            // Tauri: top-left origin, normalized.
            // Flip Y.
            let width = bbox.size.width;
            let height = bbox.size.height;
            let x = bbox.origin.x;
            // y = 1 - origin_y - height
            let y = 1.0 - bbox.origin.y - height;

            let bounding_box = BoundingBox {
                x: x as f32,
                y: y as f32,
                width: width as f32,
                height: height as f32,
            };

            barcodes.push(Barcode {
                format,
                raw_value,
                bounding_box,
                parsed_data: None,
            });
        }

        Ok(barcodes)
    }
}

// =============================================================================
// Vision - Face Detection
// =============================================================================

/// Detect faces using CoreImage (CIDetector) for attributes support.
fn detect_faces_ci(data: &[u8], options: FaceOptions) -> Result<Vec<Face>> {
    use objc2_core_image::{CIDetector, CIFaceFeature, CIImage};

    unsafe {
        let ns_data = NSData::with_bytes(data);

        // Wrap execution in objc2::exception::catch for maximum safety
        let result = objc2::exception::catch(|| {
            let ci_image =
                CIImage::imageWithData(&ns_data).ok_or_else(|| Error::ImageProcessingFailed {
                    message: "Failed to create CIImage".to_string(),
                })?;

            // Get image extent
            let extent = ci_image.extent();
            let image_width = extent.size.width as f32;
            let image_height = extent.size.height as f32;

            // Create CIDetector
            let type_face = NSString::from_str("CIDetectorTypeFace");
            let accuracy_key = NSString::from_str("CIDetectorAccuracy");
            let accuracy_high = NSString::from_str("CIDetectorAccuracyHigh");

            let keys = [&*accuracy_key];
            let accuracy_high_any: Retained<AnyObject> =
                Retained::into_super(Retained::into_super(accuracy_high));
            let objs = [&*accuracy_high_any];
            let opts = NSDictionary::<NSString, AnyObject>::from_slices(&keys, &objs);

            let detector = CIDetector::detectorOfType_context_options(
                &type_face,
                None, // No context
                Some(&*opts),
            )
            .ok_or_else(|| Error::ImageProcessingFailed {
                message: "Failed to create CIDetector".to_string(),
            })?;

            // Detect features
            let smile_key = NSString::from_str("CIDetectorSmile");
            let blink_key = NSString::from_str("CIDetectorEyeBlink");
            let orientation_key = NSString::from_str("CIDetectorImageOrientation");

            // Orientation 1 is standard (TopLeft)
            let orientation_val = NSNumber::numberWithInt(1);

            let mut feat_keys = vec![orientation_key];
            // NSNumber -> NSValue -> NSObject -> AnyObject
            let mut feat_objs: Vec<Retained<AnyObject>> = vec![Retained::into_super(
                Retained::into_super(Retained::into_super(orientation_val)),
            )];

            let true_val = NSNumber::numberWithBool(true);

            if options.classify_attributes {
                feat_keys.push(smile_key);
                feat_objs.push(Retained::into_super(Retained::into_super(
                    Retained::into_super(true_val.clone()),
                )));
                feat_keys.push(blink_key);
                feat_objs.push(Retained::into_super(Retained::into_super(
                    Retained::into_super(true_val),
                )));
            }

            let feat_keys_ref: Vec<&NSString> = feat_keys.iter().map(|k| &**k).collect();
            let feat_objs_ref: Vec<&AnyObject> = feat_objs.iter().map(|o| &**o).collect();

            let feat_opts =
                NSDictionary::<NSString, AnyObject>::from_slices(&feat_keys_ref, &feat_objs_ref);

            let features = detector.featuresInImage_options(&ci_image, Some(&feat_opts));
            let mut faces = Vec::new();

            for i in 0..features.count() {
                let feature_obj = features.objectAtIndex(i);

                // Downcast to CIFaceFeature
                let feature = feature_obj.downcast::<CIFaceFeature>().map_err(|_| {
                    Error::ImageProcessingFailed {
                        message: "Failed to cast feature to CIFaceFeature".to_string(),
                    }
                })?;

                // Bounds
                let bounds = feature.bounds();

                // Normalize bounds (CI coordinates are bottom-left)
                // Vision/Tauri expects top-left origin, normalized 0-1
                let x = bounds.origin.x as f32 / image_width;
                let w = bounds.size.width as f32 / image_width;
                let h = bounds.size.height as f32 / image_height;
                // Flip Y: (height - y - h) / height
                let y = (image_height - (bounds.origin.y as f32 + bounds.size.height as f32))
                    / image_height;

                let bounding_box = BoundingBox {
                    x,
                    y,
                    width: w,
                    height: h,
                };

                // Attributes
                let attributes = if options.classify_attributes {
                    let has_smile = feature.hasSmile();
                    let left_closed = feature.leftEyeClosed();
                    let right_closed = feature.rightEyeClosed();

                    Some(crate::models::FaceAttributes {
                        smiling_probability: Some(if has_smile { 1.0 } else { 0.0 }),
                        left_eye_open_probability: Some(if left_closed { 0.0 } else { 1.0 }),
                        right_eye_open_probability: Some(if right_closed { 0.0 } else { 1.0 }),
                    })
                } else {
                    None
                };

                // Angle
                let angle = if feature.hasFaceAngle() {
                    feature.faceAngle()
                } else {
                    0.0
                };

                // Landmarks
                let landmarks = if options.detect_landmarks {
                    let left_eye = if feature.hasLeftEyePosition() {
                        let p = feature.leftEyePosition();
                        Some(Point {
                            x: p.x as f32 / image_width,
                            y: (image_height - p.y as f32) / image_height,
                        })
                    } else {
                        None
                    };

                    let right_eye = if feature.hasRightEyePosition() {
                        let p = feature.rightEyePosition();
                        Some(Point {
                            x: p.x as f32 / image_width,
                            y: (image_height - p.y as f32) / image_height,
                        })
                    } else {
                        None
                    };

                    let mouth = if feature.hasMouthPosition() {
                        let p = feature.mouthPosition();
                        Some(Point {
                            x: p.x as f32 / image_width,
                            y: (image_height - p.y as f32) / image_height,
                        })
                    } else {
                        None
                    };

                    Some(FaceLandmarks {
                        left_eye,
                        right_eye,
                        nose: None,
                        mouth_left: mouth,
                        mouth_right: None,
                    })
                } else {
                    None
                };

                faces.push(Face {
                    bounding_box,
                    landmarks,
                    attributes,
                    roll_angle: Some(angle),
                    yaw_angle: None,
                });
            }

            Ok(faces)
        });

        match result {
            Ok(res) => res,
            Err(exception) => Err(Error::ImageProcessingFailed {
                message: format!("Objective-C exception during face detection: {exception:?}"),
            }),
        }
    }
}

/// Detect faces in an image using VNDetectFaceRectanglesRequest or CIDetector.
pub fn vision_detect_faces(image: ImageSource, options: FaceOptions) -> Result<Vec<Face>> {
    let data = decode_image_source(&image)?;

    // Use CIDetector if attributes are requested, as Vision framework doesn't support
    // smile/blink detection in the standard request.
    if options.classify_attributes {
        // We still use msg_send for CoreImage as objc2-core-image might not be full featured yet
        // or we need to switch context. But let's check imports.
        // Actually implementing performRequests_error handles the crash by catching the exception automatically in objc2.
        return detect_faces_ci_safe(&data, options);
    }

    use objc2_vision::{
        VNDetectFaceLandmarksRequest, VNDetectFaceRectanglesRequest, VNImageRequestHandler,
    };

    unsafe {
        let ns_data = NSData::with_bytes(&data);
        let empty_dict = objc2_foundation::NSDictionary::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &ns_data,
            &empty_dict,
        );

        // We use either Landmarks request or Rectangles request.
        // Both inherit from VNImageBasedRequest -> VNRequest.
        // We need to store them as generic retained request to put in array.

        // However, they return different result types (VNFaceObservation).

        let request: Retained<objc2_vision::VNRequest>;

        let landmarks_req;
        let rects_req;

        if options.detect_landmarks {
            landmarks_req = VNDetectFaceLandmarksRequest::new();
            request = Retained::into_super(Retained::into_super(landmarks_req.clone()));
        } else {
            rects_req = VNDetectFaceRectanglesRequest::new();
            request = Retained::into_super(Retained::into_super(rects_req.clone()));
        }

        let requests =
            objc2_foundation::NSArray::from_retained_slice(std::slice::from_ref(&request));

        handler
            .performRequests_error(&requests)
            .map_err(|e| Error::ImageProcessingFailed {
                message: format!("Face detection failed: {e}"),
            })?;

        // Retrieve results from the specific request objects we created
        // We need to downcast or just access the original variables if we kept them.
        // Since we moved them or cloned them...
        // Actually, 'results' is a method on VNRequest.

        let results = request
            .results()
            .ok_or_else(|| Error::ImageProcessingFailed {
                message: "No results returned".to_string(),
            })?;

        let mut faces = Vec::new();

        for observation_obj in results {
            // Downcast to VNFaceObservation
            let observation = observation_obj
                .downcast::<objc2_vision::VNFaceObservation>()
                .ok()
                .ok_or_else(|| Error::ImageProcessingFailed {
                    message: "Failed to cast result to VNFaceObservation".to_string(),
                })?;

            let bbox = observation.boundingBox();
            let width = bbox.size.width;
            let height = bbox.size.height;
            let x = bbox.origin.x;
            let y = 1.0 - bbox.origin.y - height;

            let bounding_box = BoundingBox {
                x: x as f32,
                y: y as f32,
                width: width as f32,
                height: height as f32,
            };

            let roll_angle = observation
                .roll()
                .map(|n| n.doubleValue() as f32 * 180.0 / std::f32::consts::PI);
            let yaw_angle = observation
                .yaw()
                .map(|n| n.doubleValue() as f32 * 180.0 / std::f32::consts::PI);

            let landmarks = if options.detect_landmarks {
                observation
                    .landmarks()
                    .map(|lm| extract_face_landmarks(&lm))
            } else {
                None
            };

            faces.push(Face {
                bounding_box,
                landmarks,
                attributes: None,
                roll_angle,
                yaw_angle,
            });
        }

        Ok(faces)
    }
}

/// Extract face landmark points from VNFaceLandmarks2D into our FaceLandmarks model.
/// Computes the centroid of each region's normalized points for single-point fields.
fn extract_face_landmarks(lm: &objc2_vision::VNFaceLandmarks2D) -> FaceLandmarks {
    unsafe {
        let left_eye = region_centroid(lm.leftEye().as_deref());
        let right_eye = region_centroid(lm.rightEye().as_deref());
        let nose = region_centroid(lm.nose().as_deref());

        // For mouth corners, get the leftmost and rightmost points of outer lips
        let (mouth_left, mouth_right) = outer_lip_corners(lm.outerLips().as_deref());

        FaceLandmarks {
            left_eye,
            right_eye,
            nose,
            mouth_left,
            mouth_right,
        }
    }
}

/// Compute the centroid of a VNFaceLandmarkRegion2D's normalized points.
unsafe fn region_centroid(region: Option<&objc2_vision::VNFaceLandmarkRegion2D>) -> Option<Point> {
    let region = region?;
    let count = region.pointCount();
    if count == 0 {
        return None;
    }
    let points = region.normalizedPoints();
    let mut sum_x: f64 = 0.0;
    let mut sum_y: f64 = 0.0;
    for i in 0..count {
        let p = *points.add(i);
        sum_x += p.x;
        sum_y += p.y;
    }
    Some(Point {
        x: (sum_x / count as f64) as f32,
        y: (sum_y / count as f64) as f32,
    })
}

/// Extract leftmost and rightmost points from the outer lips region as mouth corners.
unsafe fn outer_lip_corners(
    region: Option<&objc2_vision::VNFaceLandmarkRegion2D>,
) -> (Option<Point>, Option<Point>) {
    let Some(region) = region else {
        return (None, None);
    };
    let count = region.pointCount();
    if count == 0 {
        return (None, None);
    }
    let points = region.normalizedPoints();

    let mut min_x = f64::MAX;
    let mut max_x = f64::MIN;
    let mut left_point = *points;
    let mut right_point = *points;

    for i in 0..count {
        let p = *points.add(i);
        if p.x < min_x {
            min_x = p.x;
            left_point = p;
        }
        if p.x > max_x {
            max_x = p.x;
            right_point = p;
        }
    }

    (
        Some(Point {
            x: left_point.x as f32,
            y: left_point.y as f32,
        }),
        Some(Point {
            x: right_point.x as f32,
            y: right_point.y as f32,
        }),
    )
}

/// Helper for CIDetector using objc2 catch_unwind capability implicitly via proper bindings?
/// No, objc2 msg_send! doesn't catch exceptions by default unless configured.
/// But using manual exception handling with `objc2::exception::catch`.
fn detect_faces_ci_safe(data: &[u8], options: FaceOptions) -> Result<Vec<Face>> {
    let result = std::panic::catch_unwind(|| detect_faces_ci(data, options));

    match result {
        Ok(r) => r,
        Err(_) => Err(Error::ImageProcessingFailed {
            message: "Crash during CoreImage face detection".to_string(),
        }),
    }
}

// =============================================================================
// Vision - Image Classification
// =============================================================================

/// Classify an image using VNClassifyImageRequest.
pub fn vision_classify_image(
    image: ImageSource,
    options: ClassificationOptions,
) -> Result<Vec<Classification>> {
    let data = decode_image_source(&image)?;

    use objc2_vision::{VNClassifyImageRequest, VNImageRequestHandler};

    unsafe {
        let ns_data = NSData::with_bytes(&data);

        let empty_dict = objc2_foundation::NSDictionary::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &ns_data,
            &empty_dict,
        );

        let request = VNClassifyImageRequest::new();

        // Upcast VNClassifyImageRequest -> VNImageBasedRequest -> VNRequest
        let request_as_vn: Retained<objc2_vision::VNRequest> =
            Retained::into_super(Retained::into_super(request.clone()));
        let requests = objc2_foundation::NSArray::from_retained_slice(&[request_as_vn]);

        handler
            .performRequests_error(&requests)
            .map_err(|e| Error::ImageProcessingFailed {
                message: format!("Image classification failed: {e}"),
            })?;

        let results = request
            .results()
            .ok_or_else(|| Error::ImageProcessingFailed {
                message: "No results returned".to_string(),
            })?;

        let max_results = options.max_results.unwrap_or(10) as usize;
        let min_confidence = options.min_confidence.unwrap_or(0.0);

        let mut classifications = Vec::new();

        for observation_obj in results {
            let observation = observation_obj
                .downcast::<objc2_vision::VNClassificationObservation>()
                .ok()
                .ok_or_else(|| Error::ImageProcessingFailed {
                    message: "Failed to cast result to VNClassificationObservation".to_string(),
                })?;

            let identifier = observation.identifier().to_string();
            let confidence = observation.confidence();

            if confidence >= min_confidence {
                classifications.push(Classification {
                    identifier,
                    confidence,
                });
            }

            if classifications.len() >= max_results {
                break;
            }
        }

        // Sort by confidence descending
        classifications.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        Ok(classifications)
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
