//! Speech recognition with Speech and AVFoundation, and speech synthesis with AVFAudio.

use super::decode_base64;
use crate::models::{
    AudioSource, FeatureStatus, RecognitionAlternative, RecognitionOptions, RecognitionResult,
    SpeechSessionId, SpeechTranscriptEvent, SynthesisOptions, Voice, VoiceGender, VoiceQuality,
};
use crate::speech_live_ctrl::{self, LiveAction, LiveState};
use crate::{Error, Result};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, AnyThread};
use objc2_foundation::{NSArray, NSBundle, NSError, NSLocale, NSOperationQueue, NSString, NSURL};

use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus, SFSpeechURLRecognitionRequest,
    SFTranscription,
};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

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
