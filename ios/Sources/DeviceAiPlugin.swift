import AVFoundation
import CoreImage
import CoreML
import NaturalLanguage
import Speech
import Tauri
import UIKit
import Vision
#if canImport(FoundationModels)
import FoundationModels
#endif
#if canImport(Translation)
import Translation
#endif

private struct DynamicCodingKeys: CodingKey {
    var stringValue: String
    init?(stringValue: String) { self.stringValue = stringValue }
    var intValue: Int? { return nil }
    init?(intValue: Int) { return nil }
}

private func decodeAnyArray(from container: inout UnkeyedDecodingContainer) throws -> [Any] {
    var result: [Any] = []
    while !container.isAtEnd {
        if let bool = try? container.decode(Bool.self) {
            result.append(bool)
        } else if let int = try? container.decode(Int.self) {
            result.append(int)
        } else if let double = try? container.decode(Double.self) {
            result.append(double)
        } else if let str = try? container.decode(String.self) {
            result.append(str)
        } else if let nested = try? container.nestedContainer(keyedBy: DynamicCodingKeys.self) {
            var dict: [String: Any] = [:]
            for nestedKey in nested.allKeys {
                dict[nestedKey.stringValue] = try decodeAnyValue(from: nested, key: nestedKey)
            }
            result.append(dict)
        } else if var nestedArr = try? container.nestedUnkeyedContainer() {
            result.append(try decodeAnyArray(from: &nestedArr))
        } else {
            _ = try? container.decodeNil()
            result.append(NSNull())
        }
    }
    return result
}

private func decodeAnyValue(from container: KeyedDecodingContainer<DynamicCodingKeys>, key: DynamicCodingKeys) throws -> Any {
    if let bool = try? container.decode(Bool.self, forKey: key) { return bool }
    if let int = try? container.decode(Int.self, forKey: key) { return int }
    if let double = try? container.decode(Double.self, forKey: key) { return double }
    if let str = try? container.decode(String.self, forKey: key) { return str }
    if let nested = try? container.nestedContainer(keyedBy: DynamicCodingKeys.self, forKey: key) {
        var result: [String: Any] = [:]
        for nestedKey in nested.allKeys {
            result[nestedKey.stringValue] = try decodeAnyValue(from: nested, key: nestedKey)
        }
        return result
    }
    if var nestedArr = try? container.nestedUnkeyedContainer(forKey: key) {
        return try decodeAnyArray(from: &nestedArr)
    }
    return NSNull()
}

struct AnyCodableDTO: Decodable {
    let rawJSON: String

    init(from decoder: Decoder) throws {
        if let single = try? decoder.singleValueContainer(), let str = try? single.decode(String.self) {
            rawJSON = str
            return
        }
        if let dict = try? decoder.container(keyedBy: DynamicCodingKeys.self) {
            var result: [String: Any] = [:]
            for key in dict.allKeys {
                result[key.stringValue] = try decodeAnyValue(from: dict, key: key)
            }
            if let data = try? JSONSerialization.data(withJSONObject: result, options: [.sortedKeys]),
               let str = String(data: data, encoding: .utf8) {
                rawJSON = str
                return
            }
        }
        rawJSON = "{}"
    }
}

// MARK: - Argument Types

/// Mirrors the Rust `AudioSource` enum, which serde writes as `"microphone"` or as a
/// single-key object such as `{"filePath": "..."}`.
enum AudioSourceArgs: Decodable {
    case microphone
    case base64(String)
    case bytes([UInt8])
    case filePath(String)

    private enum CodingKeys: String, CodingKey {
        case base64, bytes, filePath
    }

    init(from decoder: Decoder) throws {
        if let name = try? decoder.singleValueContainer().decode(String.self) {
            guard name == "microphone" else {
                throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Unknown audio source: \(name)"))
            }
            self = .microphone
            return
        }

        let container = try decoder.container(keyedBy: CodingKeys.self)
        if let base64 = try container.decodeIfPresent(String.self, forKey: .base64) {
            self = .base64(base64)
        } else if let bytes = try container.decodeIfPresent([UInt8].self, forKey: .bytes) {
            self = .bytes(bytes)
        } else if let path = try container.decodeIfPresent(String.self, forKey: .filePath) {
            self = .filePath(path)
        } else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Unknown audio source"))
        }
    }

    var isMicrophone: Bool {
        if case .microphone = self { return true }
        return false
    }
}

struct RecognitionOptionsArgs: Decodable {
    let language: String?
    let continuous: Bool?
    let interimResults: Bool?
    let audioSource: AudioSourceArgs?
}

struct SpeechRecognizeArgs: Decodable {
    let options: RecognitionOptionsArgs?
}

struct SpeechRecognizeStartArgs: Decodable {
    let options: RecognitionOptionsArgs?
    let onTranscript: Channel
}

struct SpeechRecognizeStopArgs: Decodable {
    let sessionId: String
}

struct SynthesisOptionsArgs: Decodable {
    let voice: String?
    let rate: Float?
    let pitch: Float?
    let volume: Float?
}

struct SpeechSynthesizeArgs: Decodable {
    let text: String
    let options: SynthesisOptionsArgs?
}

struct ImageSourceArgs: Decodable {
    let base64: String?
    let filePath: String?
    let bytes: [UInt8]?
}

struct OcrOptionsArgs: Decodable {
    let languages: [String]?
    let recognitionLevel: String?
}

struct VisionRecognizeTextArgs: Decodable {
    let image: ImageSourceArgs
    let options: OcrOptionsArgs?
}

struct BarcodeOptionsArgs: Decodable {
    let formats: [String]?
}

struct VisionDetectBarcodesArgs: Decodable {
    let image: ImageSourceArgs
    let options: BarcodeOptionsArgs?
}

struct FaceOptionsArgs: Decodable {
    let detectLandmarks: Bool?
    let classifyAttributes: Bool?
}

struct VisionDetectFacesArgs: Decodable {
    let image: ImageSourceArgs
    let options: FaceOptionsArgs?
}

struct ClassificationOptionsArgs: Decodable {
    let maxResults: Int?
    let minConfidence: Float?
}

struct VisionClassifyImageArgs: Decodable {
    let image: ImageSourceArgs
    let options: ClassificationOptionsArgs?
}

struct TextIdentifyLanguageArgs: Decodable {
    let text: String
}

struct TextCheckTranslationAvailabilityArgs: Decodable {
    let from: String
    let to: String
}

struct TranslationAvailabilityResult: Encodable {
    let status: String
    let sourceLanguage: String
    let targetLanguage: String
}

struct TextTranslateArgs: Decodable {
    let text: String
    let from: String
    let to: String
}

struct ToolArgs: Decodable {
    let type: String
    let name: String?
    let description: String?
}

struct LlmGenerateOptionsInner: Decodable {
    let prompt: String
    let images: [ImageSourceArgs]?
    let responseSchema: AnyCodableDTO?
    let modelTarget: String?
    let useCase: String?
    let tools: [ToolArgs]?
    let toolChoice: String?
    let maxToolCalls: Int?
    let systemPrompt: String?
    let temperature: Double?
    let maxTokens: Int?
    let topP: Double?
    let topK: Int?
    let seed: UInt64?
}

struct LlmGenerateArgs: Decodable {
    let options: LlmGenerateOptionsInner
}

struct LlmGenerateStreamArgs: Decodable {
    let options: LlmGenerateOptionsInner
    let onEvent: Channel
}

struct LlmSessionOptionsInner: Decodable {
    let modelTarget: String?
    let useCase: String?
    let tools: [ToolArgs]?
    let toolChoice: String?
    let maxToolCalls: Int?
    let systemPrompt: String?
    let temperature: Double?
    let maxTokens: Int?
}

struct LlmSessionOptionsArgs: Decodable {
    let options: LlmSessionOptionsInner?
}

struct LlmSessionSendArgs: Decodable {
    let sessionId: String
    let message: String
}

struct LlmSessionSendStreamArgs: Decodable {
    let sessionId: String
    let message: String
    let onEvent: Channel
}

struct LlmDestroySessionArgs: Decodable {
    let sessionId: String
}

struct LlmSummarizeOptionsInner: Decodable {
    let text: String
}

struct LlmSummarizeArgs: Decodable {
    let options: LlmSummarizeOptionsInner
}

struct LlmRewriteOptionsInner: Decodable {
    let text: String
    let tone: String?
}

struct LlmRewriteArgs: Decodable {
    let options: LlmRewriteOptionsInner
}

// MARK: - Response Types

struct FeatureStatus: Encodable {
    let available: Bool
    let onDevice: Bool
    let requiresPermission: Bool
    let supportedLanguages: [String]?

    static let unavailable = FeatureStatus(available: false, onDevice: false, requiresPermission: false, supportedLanguages: nil)

    static func onDevice(requiresPermission: Bool = false, supportedLanguages: [String]? = nil) -> FeatureStatus {
        return FeatureStatus(available: true, onDevice: true, requiresPermission: requiresPermission, supportedLanguages: supportedLanguages)
    }
}

struct Capabilities: Encodable {
    let speechRecognition: FeatureStatus
    let speechSynthesis: FeatureStatus
    let textRecognition: FeatureStatus
    let barcodeDetection: FeatureStatus
    let faceDetection: FeatureStatus
    let imageClassification: FeatureStatus
    let languageIdentification: FeatureStatus
    let translation: FeatureStatus
    let languageModel: FeatureStatus
}

struct RecognitionAlternative: Encodable {
    let text: String
    let confidence: Float?
}

struct RecognitionResult: Encodable {
    let text: String
    let confidence: Float?
    let isFinal: Bool
    let alternatives: [RecognitionAlternative]

    static let empty = RecognitionResult(text: "", confidence: nil, isFinal: true, alternatives: [])

    var hasText: Bool {
        return !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    func finalized() -> RecognitionResult {
        return RecognitionResult(text: text, confidence: confidence, isFinal: true, alternatives: alternatives)
    }
}

struct SpeechTranscriptEvent: Encodable {
    let sessionId: String
    let text: String
    let confidence: Float?
    let isFinal: Bool
    let alternatives: [RecognitionAlternative]
    let sessionEnded: Bool
}

struct Voice: Encodable {
    let id: String
    let name: String
    let language: String
    let isDefault: Bool
    let quality: String?
    let gender: String?
}

struct BoundingBox: Encodable, Equatable {
    let x: Float
    let y: Float
    let width: Float
    let height: Float
}

struct TextLine: Encodable {
    let text: String
    let boundingBox: BoundingBox
}

struct TextBlock: Encodable {
    let text: String
    let boundingBox: BoundingBox
    let lines: [TextLine]
    let confidence: Float?
}

struct TextRecognitionResult: Encodable {
    let text: String
    let blocks: [TextBlock]
}

struct Barcode: Encodable {
    let format: String
    let rawValue: String
    let boundingBox: BoundingBox
}

struct Point: Encodable, Equatable {
    let x: Float
    let y: Float
}

struct FaceLandmarks: Encodable {
    let leftEye: Point?
    let rightEye: Point?
    let nose: Point?
    let mouthLeft: Point?
    let mouthRight: Point?
}

struct FaceAttributes: Encodable {
    let smilingProbability: Float?
    let leftEyeOpenProbability: Float?
    let rightEyeOpenProbability: Float?
}

struct Face: Encodable {
    let boundingBox: BoundingBox
    let landmarks: FaceLandmarks?
    let attributes: FaceAttributes?
    let rollAngle: Float?
    let yawAngle: Float?
}

struct Classification: Encodable {
    let identifier: String
    let confidence: Float
}

struct LanguageIdentificationResult: Encodable {
    let language: String
    let confidence: Float
    let alternatives: [LanguageAlternative]
}

struct LanguageAlternative: Encodable {
    let language: String
    let confidence: Float
}

struct TranslationResult: Encodable {
    let translatedText: String
    let sourceLanguage: String
    let targetLanguage: String
}

// MARK: - Errors

/// An error with one of the codes that `device_ai::Error::from_code` knows.
struct PluginError: Error {
    let code: String
    let message: String
    let details: [String: String]?

    init(code: String, message: String, details: [String: String]? = nil) {
        self.code = code
        self.message = message
        self.details = details
    }

    /// Tauri drops the `data` argument of a native rejection, so the details travel inside
    /// the message as `{"message": ..., "details": {...}}`, which the Rust bridge parses.
    var wireMessage: String {
        guard let details, !details.isEmpty,
              let data = try? JSONEncoder().encode(ErrorEnvelope(message: message, details: details)),
              let json = String(data: data, encoding: .utf8) else {
            return message
        }
        return json
    }
}

private struct ErrorEnvelope: Encodable {
    let message: String
    let details: [String: String]
}

extension Tauri.Invoke {
    func reject(_ error: PluginError) {
        reject(error.wireMessage, code: error.code)
    }

    /// Decodes the arguments, or rejects with `INVALID_ARGUMENTS` and returns nil.
    func decodeArgs<T: Decodable>(_ type: T.Type) -> T? {
        do {
            return try parseArgs(type)
        } catch {
            reject(invalidArguments("Invalid arguments for \(command): \(error)"))
            return nil
        }
    }

    func settle<T: Encodable>(_ outcome: Result<T, PluginError>) {
        switch outcome {
        case .success(let result):
            resolve(result)
        case .failure(let error):
            reject(error)
        }
    }
}

func pluginError(from error: Error, code: String) -> PluginError {
    return (error as? PluginError) ?? PluginError(code: code, message: error.localizedDescription)
}

func invalidArguments(_ message: String, details: [String: String]? = nil) -> PluginError {
    return PluginError(code: "INVALID_ARGUMENTS", message: message, details: details)
}

func featureNotAvailable(_ feature: String) -> PluginError {
    return PluginError(
        code: "FEATURE_NOT_AVAILABLE",
        message: "Feature not available on this device: \(feature)",
        details: ["feature": feature]
    )
}

func permissionDenied(_ permission: String) -> PluginError {
    return PluginError(code: "PERMISSION_DENIED", message: "Permission denied: \(permission)", details: ["permission": permission])
}

func permissionRequired(_ permission: String) -> PluginError {
    return PluginError(code: "PERMISSION_REQUIRED", message: "Permission required: \(permission)", details: ["permission": permission])
}

func languageNotSupported(_ language: String, message: String) -> PluginError {
    return PluginError(code: "LANGUAGE_NOT_SUPPORTED", message: message, details: ["language": language])
}

func speechRecognitionFailed(_ message: String) -> PluginError {
    return PluginError(code: "SPEECH_RECOGNITION_FAILED", message: message)
}

func noSpeechDetected() -> PluginError {
    return PluginError(code: "NO_SPEECH_DETECTED", message: "No speech detected")
}

func imageProcessingFailed(_ message: String) -> PluginError {
    return PluginError(code: "IMAGE_PROCESSING_FAILED", message: message)
}

func invalidImageData() -> PluginError {
    return PluginError(code: "INVALID_IMAGE_DATA", message: "The image could not be decoded")
}

func llmNotAvailable(_ reason: String) -> PluginError {
    return PluginError(code: "LLM_NOT_AVAILABLE", message: "Language model not available: \(reason)", details: ["reason": reason])
}

func llmGenerationFailed(_ message: String) -> PluginError {
    return PluginError(code: "LLM_GENERATION_FAILED", message: message)
}

func llmSessionNotFound(_ sessionId: String) -> PluginError {
    return PluginError(
        code: "LLM_SESSION_NOT_FOUND",
        message: "Language model session not found: \(sessionId)",
        details: ["sessionId": sessionId]
    )
}

// MARK: - Speech Helpers

/// Timing constants for live speech recognition. They must equal SILENCE_LIMIT,
/// NO_SPEECH_LIMIT, HARD_CAP and FINAL_GRACE in `crates/device-ai/src/speech_live_ctrl.rs`.
private enum SpeechLiveConstants {
    static let silenceLimit: TimeInterval = 1.2
    static let noSpeechLimit: TimeInterval = 8
    static let hardCap: TimeInterval = 30
    static let finalGrace: TimeInterval = 10
    static let tick: TimeInterval = 0.5
}

private let maxRecognitionAlternatives = 3
private let microphoneTapBufferSize: AVAudioFrameCount = 1024
private let speechPermission = "speech_recognition"
private let microphonePermission = "microphone"

private func speechRecognizerBusy() -> PluginError {
    return PluginError(
        code: "SPEECH_RECOGNITION_FAILED",
        message: "Speech recognition is already listening to the microphone",
        details: ["reason": "busy"]
    )
}

private func isNoSpeechError(_ error: Error) -> Bool {
    let nsError = error as NSError
    return nsError.domain == "kAFAssistantErrorDomain" && nsError.code == 1110
}

/// Averages the segment confidences. Partial results report 0 for every segment, which
/// means the recognizer has not scored them yet, so they have no confidence.
private func transcriptionConfidence(_ transcription: SFTranscription) -> Float? {
    let segments = transcription.segments
    guard segments.contains(where: { segment in segment.confidence > 0 }) else { return nil }
    return segments.reduce(0) { memo, segment in memo + segment.confidence } / Float(segments.count)
}

private func recognitionResult(from result: SFSpeechRecognitionResult) -> RecognitionResult {
    let alternatives = result.transcriptions.dropFirst().prefix(maxRecognitionAlternatives).map { transcription in
        RecognitionAlternative(text: transcription.formattedString, confidence: transcriptionConfidence(transcription))
    }
    return RecognitionResult(
        text: result.bestTranscription.formattedString,
        confidence: transcriptionConfidence(result.bestTranscription),
        isFinal: result.isFinal,
        alternatives: Array(alternatives)
    )
}

private func makeSpeechRecognizer(language: String?) throws -> SFSpeechRecognizer {
    let languageCode = language ?? Locale.current.identifier
    guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: languageCode)) else {
        throw languageNotSupported(languageCode, message: "Speech recognition does not support language: \(languageCode)")
    }
    guard recognizer.isAvailable else {
        throw featureNotAvailable("speechRecognition")
    }
    return recognizer
}

private func requestMicrophoneAccess(_ completion: @escaping (Bool) -> Void) {
    if #available(iOS 17.0, *) {
        AVAudioApplication.requestRecordPermission(completionHandler: completion)
    } else {
        AVAudioSession.sharedInstance().requestRecordPermission(completion)
    }
}

/// Asks for speech recognition and, when needed, microphone access. Calls `completion` on
/// the main queue with nil when everything is granted.
private func authorizeSpeech(needsMicrophone: Bool, completion: @escaping (PluginError?) -> Void) {
    SFSpeechRecognizer.requestAuthorization { status in
        DispatchQueue.main.async {
            switch status {
            case .authorized:
                guard needsMicrophone else {
                    completion(nil)
                    return
                }
                requestMicrophoneAccess { granted in
                    DispatchQueue.main.async {
                        completion(granted ? nil : permissionDenied(microphonePermission))
                    }
                }
            case .notDetermined:
                completion(permissionRequired(speechPermission))
            case .denied, .restricted:
                completion(permissionDenied(speechPermission))
            @unknown default:
                completion(permissionDenied(speechPermission))
            }
        }
    }
}

/// Switches the shared audio session to recording and puts the previous configuration back
/// when the recording ends, so later playback (such as speech synthesis) is audible and
/// other apps are no longer ducked.
private final class RecordingAudioSession {
    private let previousCategory: AVAudioSession.Category
    private let previousMode: AVAudioSession.Mode
    private let previousOptions: AVAudioSession.CategoryOptions

    init() throws {
        let session = AVAudioSession.sharedInstance()
        previousCategory = session.category
        previousMode = session.mode
        previousOptions = session.categoryOptions

        do {
            try session.setCategory(.record, mode: .measurement, options: .duckOthers)
            try session.setActive(true, options: .notifyOthersOnDeactivation)
        } catch {
            try? session.setCategory(previousCategory, mode: previousMode, options: previousOptions)
            throw speechRecognitionFailed("Failed to configure the audio session: \(error.localizedDescription)")
        }
    }

    func end() {
        let session = AVAudioSession.sharedInstance()
        try? session.setActive(false, options: .notifyOthersOnDeactivation)
        try? session.setCategory(previousCategory, mode: previousMode, options: previousOptions)
    }
}

/// Hands microphone buffers from the audio thread to whichever request is current.
private final class AudioBufferSink: @unchecked Sendable {
    private let lock = NSLock()
    private var request: SFSpeechAudioBufferRecognitionRequest?

    func route(to request: SFSpeechAudioBufferRecognitionRequest?) {
        lock.lock()
        self.request = request
        lock.unlock()
    }

    func append(_ buffer: AVAudioPCMBuffer) {
        lock.lock()
        let target = request
        lock.unlock()
        target?.append(buffer)
    }
}

private final class MicrophoneCapture {
    private let engine = AVAudioEngine()
    private let audioSession: RecordingAudioSession
    private var isRunning = true

    init(sink: AudioBufferSink) throws {
        audioSession = try RecordingAudioSession()

        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)

        // A zero sample rate means there is no usable input, and installTap would raise an
        // Objective-C exception instead of returning an error.
        guard format.sampleRate > 0, format.channelCount > 0 else {
            audioSession.end()
            throw featureNotAvailable(microphonePermission)
        }

        input.installTap(onBus: 0, bufferSize: microphoneTapBufferSize, format: format) { buffer, _ in
            sink.append(buffer)
        }
        engine.prepare()

        do {
            try engine.start()
        } catch {
            input.removeTap(onBus: 0)
            audioSession.end()
            throw speechRecognitionFailed("Failed to start the audio engine: \(error.localizedDescription)")
        }
    }

    func stop() {
        guard isRunning else { return }
        isRunning = false
        engine.stop()
        engine.inputNode.removeTap(onBus: 0)
        audioSession.end()
    }
}

/// One microphone recognition, driven by the decision rules of `speech_live_ctrl.rs`.
///
/// Every method runs on the main queue, which is also where `SFSpeechRecognizer` delivers
/// task callbacks. Each utterance gets its own request and token, so a callback from an
/// earlier task can never settle or tear down a later one. A continuous recognition starts
/// a new utterance after each final result and ends after `noSpeechLimit` without speech
/// or at `hardCap`.
///
/// `onTranscript` receives `sessionEnded: true` exactly once, on the last transcript: the
/// final of the last utterance, or an empty final when the session ends with nothing new
/// recognized. Nothing is sent after it.
private final class LiveRecognition {
    let id: String

    private let recognizer: SFSpeechRecognizer
    private let continuous: Bool
    private let onTranscript: (RecognitionResult, Bool) -> Void
    private let onFinish: (Result<RecognitionResult, PluginError>) -> Void
    private let sink = AudioBufferSink()
    private var capture: MicrophoneCapture?
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var timer: Timer?
    private var utteranceToken = 0
    private var sessionStartedAt = Date()
    private var utteranceStartedAt = Date()
    private var lastChangeAt: Date?
    private var endAudioSentAt: Date?
    private var latest: RecognitionResult?
    private var finals: [RecognitionResult] = []
    private var isStopping = false
    private var isFinished = false
    private var sentLastTranscript = false

    init(
        id: String,
        recognizer: SFSpeechRecognizer,
        continuous: Bool,
        onTranscript: @escaping (RecognitionResult, Bool) -> Void,
        onFinish: @escaping (Result<RecognitionResult, PluginError>) -> Void
    ) {
        self.id = id
        self.recognizer = recognizer
        self.continuous = continuous
        self.onTranscript = onTranscript
        self.onFinish = onFinish
    }

    func start() throws {
        recognizer.queue = .main
        capture = try MicrophoneCapture(sink: sink)
        sessionStartedAt = Date()
        beginUtterance()
        timer = Timer.scheduledTimer(withTimeInterval: SpeechLiveConstants.tick, repeats: true) { [weak self] _ in
            self?.tick()
        }
    }

    /// Stops listening and finishes once the recognizer delivers the final result for what
    /// was heard, or after `finalGrace`.
    func stop() {
        guard !isFinished else { return }
        isStopping = true
        capture?.stop()

        if latest?.hasText == true {
            sendEndAudio(at: Date())
        } else {
            finish(.success(combinedResult()))
        }
    }

    private func beginUtterance() {
        let request = SFSpeechAudioBufferRecognitionRequest()
        // Partial results drive silence detection, even when the caller does not want them.
        request.shouldReportPartialResults = true

        utteranceToken += 1
        let token = utteranceToken
        self.request = request
        utteranceStartedAt = Date()
        lastChangeAt = nil
        endAudioSentAt = nil
        latest = nil
        sink.route(to: request)

        task = recognizer.recognitionTask(with: request) { [weak self] result, error in
            self?.handle(token: token, result: result, error: error)
        }
    }

    private func handle(token: Int, result: SFSpeechRecognitionResult?, error: Error?) {
        guard !isFinished, token == utteranceToken else { return }

        if let result = result {
            let current = recognitionResult(from: result)
            if current.text != latest?.text {
                lastChangeAt = Date()
            }
            latest = current

            if result.isFinal {
                completeUtterance(current)
                return
            }
            emit(current, sessionEnded: false)
        }

        if let error = error {
            fail(with: error)
        }
    }

    private func completeUtterance(_ result: RecognitionResult) {
        let final = result.finalized()
        task = nil

        let endsSession = !continuous || isStopping

        if final.hasText {
            finals.append(final)
            emit(final, sessionEnded: endsSession)
        }

        if !endsSession {
            beginUtterance()
        } else if finals.isEmpty && !isStopping {
            finish(.failure(noSpeechDetected()))
        } else {
            finish(.success(combinedResult()))
        }
    }

    private func fail(with error: Error) {
        if let latest = latest, latest.hasText {
            let final = latest.finalized()
            finals.append(final)
            emit(final, sessionEnded: true)
        }

        if !finals.isEmpty || isStopping {
            finish(.success(combinedResult()))
        } else if isNoSpeechError(error) {
            finish(.failure(noSpeechDetected()))
        } else {
            finish(.failure(speechRecognitionFailed(error.localizedDescription)))
        }
    }

    private func tick() {
        guard !isFinished else { return }
        let now = Date()

        if let sentAt = endAudioSentAt {
            guard now.timeIntervalSince(sentAt) >= SpeechLiveConstants.finalGrace else { return }
            if let latest = latest, latest.hasText {
                task?.cancel()
                completeUtterance(latest)
            } else if !finals.isEmpty || isStopping {
                finish(.success(combinedResult()))
            } else {
                finish(.failure(speechRecognitionFailed("Speech recognition timed out")))
            }
            return
        }

        let elapsed = now.timeIntervalSince(utteranceStartedAt)
        let haveText = latest?.hasText == true

        if haveText, let changedAt = lastChangeAt, now.timeIntervalSince(changedAt) >= SpeechLiveConstants.silenceLimit {
            sendEndAudio(at: now)
            return
        }

        if !haveText && elapsed >= SpeechLiveConstants.noSpeechLimit {
            finish(finals.isEmpty ? .failure(noSpeechDetected()) : .success(combinedResult()))
            return
        }

        // The cap applies to the whole session, so continuous speech or background noise
        // cannot keep the microphone open.
        if now.timeIntervalSince(sessionStartedAt) >= SpeechLiveConstants.hardCap {
            stop()
        }
    }

    private func sendEndAudio(at date: Date) {
        guard endAudioSentAt == nil else { return }
        sink.route(to: nil)
        request?.endAudio()
        endAudioSentAt = date
    }

    private func combinedResult() -> RecognitionResult {
        if finals.count == 1 {
            return finals[0]
        }
        guard !finals.isEmpty else { return .empty }

        let confidences = finals.compactMap { final in final.confidence }
        let confidence = confidences.isEmpty ? nil : confidences.reduce(0, +) / Float(confidences.count)
        return RecognitionResult(
            text: finals.map { final in final.text }.joined(separator: " "),
            confidence: confidence,
            isFinal: true,
            alternatives: []
        )
    }

    private func emit(_ result: RecognitionResult, sessionEnded: Bool) {
        guard !sentLastTranscript else { return }
        sentLastTranscript = sessionEnded
        onTranscript(result, sessionEnded)
    }

    private func finish(_ outcome: Result<RecognitionResult, PluginError>) {
        guard !isFinished else { return }
        isFinished = true
        emit(.empty, sessionEnded: true)
        timer?.invalidate()
        timer = nil
        task?.cancel()
        task = nil
        request = nil
        sink.route(to: nil)
        capture?.stop()
        capture = nil
        onFinish(outcome)
    }
}

private func sendTranscript(_ result: RecognitionResult, sessionEnded: Bool, sessionId: String, to channel: Channel) {
    try? channel.send(SpeechTranscriptEvent(
        sessionId: sessionId,
        text: result.text,
        confidence: result.confidence,
        isFinal: result.isFinal,
        alternatives: result.alternatives,
        sessionEnded: sessionEnded
    ))
}

// MARK: - Vision Helpers

struct LoadedImage {
    let cgImage: CGImage
    let orientation: CGImagePropertyOrientation
}

private func imageOrientation(_ orientation: UIImage.Orientation) -> CGImagePropertyOrientation {
    switch orientation {
    case .up: return .up
    case .upMirrored: return .upMirrored
    case .down: return .down
    case .downMirrored: return .downMirrored
    case .left: return .left
    case .leftMirrored: return .leftMirrored
    case .right: return .right
    case .rightMirrored: return .rightMirrored
    @unknown default: return .up
    }
}

private func loadImage(from source: ImageSourceArgs) -> LoadedImage? {
    let image: UIImage?
    if let base64 = source.base64 {
        image = Data(base64Encoded: base64).flatMap { data in UIImage(data: data) }
    } else if let filePath = source.filePath {
        image = UIImage(contentsOfFile: filePath)
    } else if let bytes = source.bytes {
        image = UIImage(data: Data(bytes))
    } else {
        image = nil
    }

    guard let image = image, let cgImage = image.cgImage else { return nil }
    return LoadedImage(cgImage: cgImage, orientation: imageOrientation(image.imageOrientation))
}

/// The simulator has no Neural Engine or usable GPU for Vision, and most requests fail
/// there with "Could not create inference context" unless they run on the CPU.
private func runOnCPUInSimulator(_ request: VNRequest) {
    #if targetEnvironment(simulator)
    if #available(iOS 17.0, *) {
        let stages = (try? request.supportedComputeStageDevices) ?? [:]
        for (stage, devices) in stages {
            let cpu = devices.first { device in
                if case .cpu = device { return true }
                return false
            }
            request.setComputeDevice(cpu, for: stage)
        }
    } else {
        request.usesCPUOnly = true
    }
    #endif
}

/// Revisions 3 and later of the barcode request use a model that finds nothing in the
/// simulator, so the simulator uses revision 2 (iOS 15), which decodes the same formats.
private func makeBarcodeRequest() -> VNDetectBarcodesRequest {
    let request = VNDetectBarcodesRequest()
    #if targetEnvironment(simulator)
    request.revision = VNDetectBarcodesRequestRevision2
    #endif
    return request
}

/// Runs Vision requests on an image. Vision reports results relative to the upright image
/// when it is given the EXIF orientation, so the coordinates match what the user sees.
private func performVision(_ requests: [VNRequest], on image: LoadedImage) throws {
    requests.forEach(runOnCPUInSimulator)
    try VNImageRequestHandler(cgImage: image.cgImage, orientation: image.orientation, options: [:]).perform(requests)
}

/// Converts a Vision rectangle (normalized, bottom-left origin) to the plugin's
/// normalized top-left origin.
func topLeftBoundingBox(fromVision rect: CGRect) -> BoundingBox {
    return BoundingBox(
        x: Float(rect.minX),
        y: Float(1 - rect.maxY),
        width: Float(rect.width),
        height: Float(rect.height)
    )
}

func topLeftPoint(fromVision point: CGPoint) -> Point {
    return Point(x: Float(point.x), y: Float(1 - point.y))
}

private func degrees(fromRadians radians: NSNumber) -> Float {
    return radians.floatValue * 180 / Float.pi
}

/// Converts landmark points, which Vision gives relative to the face box, to points
/// normalized to the whole image (still bottom-left origin).
private func imagePoints(of region: VNFaceLandmarkRegion2D?, faceBox: CGRect) -> [CGPoint] {
    guard let region = region else { return [] }
    return region.normalizedPoints.map { point in
        CGPoint(x: faceBox.minX + point.x * faceBox.width, y: faceBox.minY + point.y * faceBox.height)
    }
}

private func centroid(_ points: [CGPoint]) -> CGPoint? {
    guard !points.isEmpty else { return nil }
    let sum = points.reduce(CGPoint.zero) { memo, point in CGPoint(x: memo.x + point.x, y: memo.y + point.y) }
    return CGPoint(x: sum.x / CGFloat(points.count), y: sum.y / CGFloat(points.count))
}

private func faceLandmarks(_ landmarks: VNFaceLandmarks2D, faceBox: CGRect) -> FaceLandmarks {
    let leftEye = centroid(imagePoints(of: landmarks.leftPupil, faceBox: faceBox))
        ?? centroid(imagePoints(of: landmarks.leftEye, faceBox: faceBox))
    let rightEye = centroid(imagePoints(of: landmarks.rightPupil, faceBox: faceBox))
        ?? centroid(imagePoints(of: landmarks.rightEye, faceBox: faceBox))
    let lips = imagePoints(of: landmarks.outerLips, faceBox: faceBox)

    return FaceLandmarks(
        leftEye: leftEye.map { point in topLeftPoint(fromVision: point) },
        rightEye: rightEye.map { point in topLeftPoint(fromVision: point) },
        nose: centroid(imagePoints(of: landmarks.nose, faceBox: faceBox)).map { point in topLeftPoint(fromVision: point) },
        mouthLeft: lips.min { a, b in a.x < b.x }.map { point in topLeftPoint(fromVision: point) },
        mouthRight: lips.max { a, b in a.x < b.x }.map { point in topLeftPoint(fromVision: point) }
    )
}

private struct DetectedFaceAttributes {
    let bounds: CGRect
    let attributes: FaceAttributes
}

/// Minimum overlap (intersection over union) for a Core Image face to be treated as the
/// same face that Vision found.
private let minimumFaceMatchOverlap: CGFloat = 0.1

/// Vision has no smile or eye-state classifier, so these come from Core Image. Core Image
/// reports yes/no flags, which are returned as probabilities of 0 or 1.
private func detectFaceAttributes(in image: LoadedImage) -> [DetectedFaceAttributes] {
    let ciImage = CIImage(cgImage: image.cgImage).oriented(image.orientation)
    let extent = ciImage.extent
    guard extent.width > 0, extent.height > 0,
          let detector = CIDetector(ofType: CIDetectorTypeFace, context: nil, options: [CIDetectorAccuracy: CIDetectorAccuracyHigh]) else {
        return []
    }

    let features = detector.features(in: ciImage, options: [CIDetectorSmile: true, CIDetectorEyeBlink: true])
    return features.compactMap { feature in
        guard let face = feature as? CIFaceFeature else { return nil }
        let bounds = CGRect(
            x: (face.bounds.minX - extent.minX) / extent.width,
            y: (face.bounds.minY - extent.minY) / extent.height,
            width: face.bounds.width / extent.width,
            height: face.bounds.height / extent.height
        )
        return DetectedFaceAttributes(
            bounds: bounds,
            attributes: FaceAttributes(
                smilingProbability: face.hasSmile ? 1 : 0,
                leftEyeOpenProbability: face.leftEyeClosed ? 0 : 1,
                rightEyeOpenProbability: face.rightEyeClosed ? 0 : 1
            )
        )
    }
}

private func overlap(_ a: CGRect, _ b: CGRect) -> CGFloat {
    let intersection = a.intersection(b)
    guard !intersection.isNull else { return 0 }
    let intersectionArea = intersection.width * intersection.height
    let unionArea = a.width * a.height + b.width * b.height - intersectionArea
    return unionArea > 0 ? intersectionArea / unionArea : 0
}

private func matchingAttributes(for faceBox: CGRect, in candidates: [DetectedFaceAttributes]) -> FaceAttributes? {
    let best = candidates.max { a, b in overlap(a.bounds, faceBox) < overlap(b.bounds, faceBox) }
    guard let best = best, overlap(best.bounds, faceBox) >= minimumFaceMatchOverlap else { return nil }
    return best.attributes
}

/// Maps a Vision symbology to a Rust `BarcodeFormat` name. An EAN-13 code that starts with
/// 0 is by definition a UPC-A code, which Vision does not report separately.
func barcodeFormatAndValue(symbology: VNBarcodeSymbology, payload: String) -> (format: String, rawValue: String) {
    switch symbology {
    case .aztec: return ("aztec", payload)
    case .code39, .code39Checksum, .code39FullASCII, .code39FullASCIIChecksum: return ("code_39", payload)
    case .code93, .code93i: return ("code_93", payload)
    case .code128: return ("code_128", payload)
    case .dataMatrix: return ("data_matrix", payload)
    case .ean8: return ("ean_8", payload)
    case .ean13:
        if payload.count == 13 && payload.hasPrefix("0") {
            return ("upc_a", String(payload.dropFirst()))
        }
        return ("ean_13", payload)
    case .i2of5, .i2of5Checksum, .itf14: return ("itf", payload)
    case .pdf417, .microPDF417: return ("pdf417", payload)
    case .qr, .microQR: return ("qr_code", payload)
    case .upce: return ("upc_e", payload)
    case .codabar: return ("codabar", payload)
    default: return ("unknown", payload)
    }
}

func barcodeSymbologies(for format: String) -> [VNBarcodeSymbology] {
    switch format {
    case "aztec": return [.aztec]
    case "code_39": return [.code39, .code39Checksum, .code39FullASCII, .code39FullASCIIChecksum]
    case "code_93": return [.code93, .code93i]
    case "code_128": return [.code128]
    case "data_matrix": return [.dataMatrix]
    case "ean_8": return [.ean8]
    case "ean_13", "upc_a": return [.ean13]
    case "itf": return [.i2of5, .i2of5Checksum, .itf14]
    case "pdf417": return [.pdf417, .microPDF417]
    case "qr_code": return [.qr, .microQR]
    case "upc_e": return [.upce]
    case "codabar": return [.codabar]
    default: return []
    }
}

private func recognizedTextLines(in source: ImageSourceArgs) -> String {
    guard let image = loadImage(from: source) else { return "" }
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    guard (try? performVision([request], on: image)) != nil else { return "" }
    return (request.results ?? []).compactMap { observation in observation.topCandidates(1).first?.string }.joined(separator: "\n")
}

private func barcodePayloads(in source: ImageSourceArgs) -> String {
    guard let image = loadImage(from: source) else { return "" }
    let request = makeBarcodeRequest()
    guard (try? performVision([request], on: image)) != nil else { return "" }
    return (request.results ?? []).compactMap { observation in observation.payloadStringValue }.joined(separator: ", ")
}

// MARK: - Capabilities Helpers

private func translationCapability() async -> FeatureStatus {
    #if canImport(Translation)
    // Translating without the system UI needs TranslationSession(installedSource:target:).
    if #available(iOS 26.0, *) {
        let availability = LanguageAvailability()
        let languages = await availability.supportedLanguages
        guard let source = languages.first, let target = languages.first(where: { language in language != source }) else {
            return .unavailable
        }

        // The list can be non-empty while every pair is unsupported (the iOS Simulator does
        // this), so one pair is checked to match what textTranslate will do.
        guard await availability.status(from: source, to: target) != .unsupported else { return .unavailable }
        let identifiers = Set(languages.map { language in language.minimalIdentifier })
        return .onDevice(supportedLanguages: identifiers.sorted())
    }
    #endif
    return .unavailable
}

private func languageModelCapability() -> FeatureStatus {
    #if canImport(FoundationModels)
    if #available(iOS 26.0, *) {
        let model = SystemLanguageModel.default
        guard model.availability == .available else { return .unavailable }
        return .onDevice(supportedLanguages: model.supportedLanguages.map { language in language.minimalIdentifier }.sorted())
    }
    #endif
    return .unavailable
}

private func currentCapabilities() async -> Capabilities {
    let recognizer = SFSpeechRecognizer()
    // isAvailable is false for the first recognizer created in a process, before the
    // framework has connected to its service, so it cannot answer this at launch. A
    // recognizer existing for the locale is the stable answer; the calls themselves check
    // isAvailable.
    let speechRecognition = FeatureStatus(
        available: recognizer != nil,
        onDevice: recognizer?.supportsOnDeviceRecognition ?? false,
        requiresPermission: true,
        supportedLanguages: SFSpeechRecognizer.supportedLocales().map { locale in locale.identifier }.sorted()
    )
    let voiceLanguages = Set(AVSpeechSynthesisVoice.speechVoices().map { voice in voice.language })
    let textLanguages = try? VNRecognizeTextRequest().supportedRecognitionLanguages()

    return Capabilities(
        speechRecognition: speechRecognition,
        speechSynthesis: .onDevice(supportedLanguages: voiceLanguages.sorted()),
        textRecognition: .onDevice(supportedLanguages: textLanguages),
        barcodeDetection: .onDevice(),
        faceDetection: .onDevice(),
        imageClassification: .onDevice(),
        languageIdentification: .onDevice(),
        translation: await translationCapability(),
        languageModel: languageModelCapability()
    )
}

// MARK: - LLM Helpers

private let llmModelID = "apple-foundation-model"
private let requiredToolInstruction = "You must invoke at least one available tool before answering."

private enum BuiltInToolKind: String {
    case ocr
    case barcode
    case identifyLanguage = "identify_language"
    case currentDatetime = "current_datetime"
    case readClipboard = "read_clipboard"
    case deviceInfo = "device_info"

    var readsImages: Bool {
        return self == .ocr || self == .barcode
    }
}

private struct ResolvedTool {
    let kind: BuiltInToolKind
    let description: String?
}

/// Validates the requested tools. The model cannot see images, so images are accepted only
/// as input for the `ocr` and `barcode` tools.
private func resolveTools(_ tools: [ToolArgs]?, toolChoice: String?, imageCount: Int, acceptsImages: Bool) throws -> [ResolvedTool] {
    var resolved: [ResolvedTool] = []

    for tool in tools ?? [] {
        guard let kind = BuiltInToolKind(rawValue: tool.type) else {
            throw invalidArguments(
                "Unknown tool type '\(tool.type)'. The tool types are ocr, barcode, identify_language, "
                    + "current_datetime, read_clipboard and device_info.",
                details: ["toolName": tool.name ?? tool.type]
            )
        }

        if kind.readsImages && imageCount == 0 {
            let reason = acceptsImages ? "the request has no images" : "session messages cannot include images"
            throw invalidArguments("Tool '\(kind.rawValue)' reads images, but \(reason)", details: ["toolName": kind.rawValue])
        }

        if !resolved.contains(where: { existing in existing.kind == kind }) {
            resolved.append(ResolvedTool(kind: kind, description: tool.description))
        }
    }

    let active = toolChoice == "none" ? [] : resolved

    if imageCount > 0 && !active.contains(where: { tool in tool.kind.readsImages }) {
        throw invalidArguments("The on-device model does not accept images. Images can only be read by the 'ocr' and 'barcode' tools.")
    }

    if toolChoice == "required" && active.isEmpty {
        throw invalidArguments("toolChoice 'required' needs at least one tool")
    }

    return active
}

private func nonEmpty(_ text: String?) -> String? {
    guard let text = text, !text.isEmpty else { return nil }
    return text
}

private func augmentedPrompt(_ prompt: String, imageCount: Int, tools: [ResolvedTool], toolChoice: String?) -> String {
    var result = prompt
    if tools.contains(where: { tool in tool.kind.readsImages }) {
        result += "\n\n[Attached images available for perception tools: indices 0..<\(imageCount)]"
    }
    if toolChoice == "required" && !tools.isEmpty {
        result += "\n" + requiredToolInstruction
    }
    return result
}

private func sanitizeJSONOutput(_ raw: String) -> String {
    var trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.starts(with: "```") {
        if let firstNewline = trimmed.firstIndex(of: "\n") {
            trimmed = String(trimmed[firstNewline...]).trimmingCharacters(in: .whitespacesAndNewlines)
        }
        if trimmed.hasSuffix("```") {
            trimmed = String(trimmed.dropLast(3)).trimmingCharacters(in: .whitespacesAndNewlines)
        }
    }
    return trimmed
}

private func meaningfulSchema(_ schemaString: String?) -> String? {
    guard let schemaString = schemaString, !schemaString.isEmpty, schemaString != "{}" else { return nil }
    return schemaString
}

private func preparePromptWithSchema(prompt: String, schemaString: String) -> String {
    return """
\(prompt)

[SCHEMA REQUIREMENT]
Respond ONLY with a valid JSON object strictly conforming to the following JSON schema. Do NOT include markdown code fences, explanation, or commentary outside the JSON:
\(schemaString)
"""
}

/// Records the tool calls of one model turn and reports each one as it happens.
private final class ToolCallRecorder: @unchecked Sendable {
    private let lock = NSLock()
    private var calls: [[String: Any]] = []
    private var onCall: (([String: Any]) -> Void)?

    func begin(onCall: (([String: Any]) -> Void)?) {
        lock.lock()
        calls = []
        self.onCall = onCall
        lock.unlock()
    }

    /// Returns false, and records nothing, when the turn already used `limit` calls.
    func tryRecord(name: String, argumentsJSON: String, limit: Int?) -> Bool {
        let arguments = argumentsJSON.data(using: .utf8)
            .flatMap { data in try? JSONSerialization.jsonObject(with: data) } ?? [String: Any]()
        let call: [String: Any] = [
            "id": "call_\(UUID().uuidString.prefix(8))",
            "name": name,
            "arguments": arguments,
        ]

        lock.lock()
        if let limit = limit, calls.count >= limit {
            lock.unlock()
            return false
        }
        calls.append(call)
        let listener = onCall
        lock.unlock()

        listener?(call)
        return true
    }

    func snapshot() -> [[String: Any]] {
        lock.lock()
        defer { lock.unlock() }
        return calls
    }
}

/// Sends one `LlmStreamEvent` object. Typed as `JsonObject` so string-only events do not
/// select the throwing `Encodable` overload of `Channel.send`.
private func sendLlmEvent(_ event: JsonObject, to events: Channel?) {
    events?.send(event)
}

private func sendLlmError(_ error: PluginError, to events: Channel?) {
    sendLlmEvent(["type": "error", "message": error.message], to: events)
}

#if canImport(FoundationModels)
@available(iOS 26.0, *)
private func buildDynamicSchema(from dict: [String: Any], name: String) -> DynamicGenerationSchema? {
    let description = dict["description"] as? String

    if let anyOf = (dict["anyOf"] as? [[String: Any]]) ?? (dict["oneOf"] as? [[String: Any]]) {
        let choices = anyOf.enumerated().compactMap { idx, item in
            buildDynamicSchema(from: item, name: "\(name)_choice_\(idx)")
        }
        guard !choices.isEmpty else { return nil }
        return DynamicGenerationSchema(name: name, description: description, anyOf: choices)
    }

    if let enumValues = dict["enum"] as? [String], !enumValues.isEmpty {
        return DynamicGenerationSchema(name: name, description: description, anyOf: enumValues)
    }

    let typeName = (dict["type"] as? String)?.lowercased()
    switch typeName {
    case "object":
        let propertiesDict = dict["properties"] as? [String: [String: Any]] ?? [:]
        let requiredSet = Set(dict["required"] as? [String] ?? [])
        var properties: [DynamicGenerationSchema.Property] = []
        for propName in propertiesDict.keys.sorted() {
            guard let propSpec = propertiesDict[propName],
                  let propSchema = buildDynamicSchema(from: propSpec, name: "\(name)_\(propName)") else {
                continue
            }
            let propDesc = propSpec["description"] as? String
            let isOptional = !requiredSet.contains(propName)
            properties.append(DynamicGenerationSchema.Property(
                name: propName,
                description: propDesc,
                schema: propSchema,
                isOptional: isOptional
            ))
        }
        return DynamicGenerationSchema(name: name, description: description, properties: properties)
    case "array":
        let itemDict = dict["items"] as? [String: Any] ?? ["type": "string"]
        let itemSchema = buildDynamicSchema(from: itemDict, name: "\(name)_item")
            ?? DynamicGenerationSchema(type: String.self)
        let minItems = dict["minItems"] as? Int
        let maxItems = dict["maxItems"] as? Int
        return DynamicGenerationSchema(
            arrayOf: itemSchema,
            minimumElements: minItems,
            maximumElements: maxItems
        )
    case "integer":
        return DynamicGenerationSchema(type: Int.self)
    case "number":
        return DynamicGenerationSchema(type: Double.self)
    case "boolean":
        return DynamicGenerationSchema(type: Bool.self)
    case "string":
        return DynamicGenerationSchema(type: String.self)
    default:
        if dict["properties"] is [String: Any] {
            var objDict = dict
            objDict["type"] = "object"
            return buildDynamicSchema(from: objDict, name: name)
        }
        return nil
    }
}

@available(iOS 26.0, *)
private func buildGenerationSchema(from schemaString: String?) -> GenerationSchema? {
    guard let schemaString = meaningfulSchema(schemaString),
          let data = schemaString.data(using: .utf8),
          let dict = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
          let root = buildDynamicSchema(from: dict, name: dict["title"] as? String ?? "Response") else {
        return nil
    }
    return try? GenerationSchema(root: root, dependencies: [])
}

@available(iOS 26.0, *)
private struct BuiltInTool: FoundationModels.Tool {
    let name: String
    let description: String
    let parameters: GenerationSchema
    let recorder: ToolCallRecorder
    let maxCalls: Int?
    let run: @Sendable (GeneratedContent) async -> String

    func call(arguments: GeneratedContent) async throws -> String {
        guard recorder.tryRecord(name: name, argumentsJSON: arguments.jsonString, limit: maxCalls) else {
            return "Tool call limit reached."
        }
        return await run(arguments)
    }
}

@available(iOS 26.0, *)
private func toolParameters(name: String, description: String, properties: [DynamicGenerationSchema.Property]) throws -> GenerationSchema {
    let root = DynamicGenerationSchema(name: "\(name)_args", description: description, properties: properties)
    return try GenerationSchema(root: root, dependencies: [])
}

@available(iOS 26.0, *)
private func imageIndexParameter(imageCount: Int) -> DynamicGenerationSchema.Property {
    return DynamicGenerationSchema.Property(
        name: "imageIndex",
        description: "Zero-based index of the attached image to inspect (0 to \(max(0, imageCount - 1))).",
        schema: DynamicGenerationSchema(type: Int.self),
        isOptional: false
    )
}

@available(iOS 26.0, *)
private func readImage(
    _ arguments: GeneratedContent,
    images: [ImageSourceArgs],
    emptyMessage: String,
    read: (ImageSourceArgs) -> String
) -> String {
    let index = (try? arguments.value(Int.self, forProperty: "imageIndex")) ?? 0
    guard images.indices.contains(index) else {
        return "Invalid imageIndex \(index). Available range: 0..<\(images.count)."
    }
    let output = read(images[index])
    return output.isEmpty ? emptyMessage : output
}

private func deviceInfoSummary() -> String {
    let info = ProcessInfo.processInfo
    let memoryGB = String(format: "%.1f GB", Double(info.physicalMemory) / 1_073_741_824.0)
    let thermal: String
    switch info.thermalState {
    case .nominal: thermal = "nominal"
    case .fair: thermal = "fair"
    case .serious: thermal = "serious"
    case .critical: thermal = "critical"
    @unknown default: thermal = "unknown"
    }
    return "os=\(info.operatingSystemVersionString), cpuCores=\(info.processorCount), memory=\(memoryGB), "
        + "thermalState=\(thermal), lowPowerMode=\(info.isLowPowerModeEnabled)"
}

private let maxClipboardCharacters = 4000

@available(iOS 26.0, *)
private func buildTools(
    _ tools: [ResolvedTool],
    images: [ImageSourceArgs],
    maxToolCalls: Int?,
    recorder: ToolCallRecorder
) throws -> [any FoundationModels.Tool] {
    return try tools.map { tool in
        let name = tool.kind.rawValue
        let description: String
        let properties: [DynamicGenerationSchema.Property]
        let run: @Sendable (GeneratedContent) async -> String

        switch tool.kind {
        case .ocr:
            description = tool.description ?? "Recognize printed and handwritten text in an attached image by imageIndex."
            properties = [imageIndexParameter(imageCount: images.count)]
            run = { arguments in
                readImage(arguments, images: images, emptyMessage: "No text detected.", read: recognizedTextLines)
            }
        case .barcode:
            description = tool.description ?? "Detect and decode 1D/2D barcodes or QR codes in an attached image by imageIndex."
            properties = [imageIndexParameter(imageCount: images.count)]
            run = { arguments in
                readImage(arguments, images: images, emptyMessage: "No barcodes detected.", read: barcodePayloads)
            }
        case .identifyLanguage:
            description = tool.description ?? "Identify the dominant language (BCP-47 tag) of a text snippet."
            properties = [DynamicGenerationSchema.Property(
                name: "text",
                description: "The text snippet whose language should be identified.",
                schema: DynamicGenerationSchema(type: String.self),
                isOptional: false
            )]
            run = { arguments in
                let recognizer = NLLanguageRecognizer()
                recognizer.processString((try? arguments.value(String.self, forProperty: "text")) ?? "")
                guard let dominant = recognizer.dominantLanguage else { return "Unable to determine language." }
                let confidence = recognizer.languageHypotheses(withMaximum: 1)[dominant] ?? 0.0
                return "language=\(dominant.rawValue), confidence=\(String(format: "%.2f", confidence))"
            }
        case .currentDatetime:
            description = tool.description ?? "Get the current local date, time, timezone, and user locale."
            properties = []
            run = { _ in
                let formatter = ISO8601DateFormatter()
                formatter.timeZone = TimeZone.current
                formatter.formatOptions = [.withInternetDateTime, .withTimeZone]
                return "iso8601=\(formatter.string(from: Date())), timezone=\(TimeZone.current.identifier), locale=\(Locale.current.identifier)"
            }
        case .readClipboard:
            description = tool.description ?? "Read the current plain-text contents of the system clipboard."
            properties = []
            run = { _ in
                let text = (await MainActor.run { UIPasteboard.general.string } ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                if text.isEmpty {
                    return "Clipboard is empty or does not contain plain text."
                }
                if text.count > maxClipboardCharacters {
                    return String(text.prefix(maxClipboardCharacters)) + "\n...[truncated]"
                }
                return text
            }
        case .deviceInfo:
            description = tool.description ?? "Get OS version, CPU count, memory, thermal state, and low-power mode status."
            properties = []
            run = { _ in deviceInfoSummary() }
        }

        return BuiltInTool(
            name: name,
            description: description,
            parameters: try toolParameters(name: name, description: description, properties: properties),
            recorder: recorder,
            maxCalls: maxToolCalls,
            run: run
        )
    }
}

@available(iOS 26.0, *)
private func makeSystemLanguageModel(modelTarget: String?, useCase: String?) throws -> SystemLanguageModel {
    var isContentTagging = useCase == "contentTagging"

    switch modelTarget {
    case nil, "system":
        break
    case "content-tagging":
        isContentTagging = true
    case let other?:
        throw invalidArguments("Unknown model target '\(other)'. Use 'system' or 'content-tagging'.")
    }

    let model = SystemLanguageModel(useCase: isContentTagging ? .contentTagging : .general, guardrails: .default)
    if case .unavailable(let reason) = model.availability {
        throw llmNotAvailable(String(describing: reason))
    }
    return model
}

@available(iOS 26.0, *)
private func samplingMode(topP: Double?, topK: Int?, seed: UInt64?) throws -> GenerationOptions.SamplingMode? {
    switch (topP, topK) {
    case (.some, .some):
        throw invalidArguments("topP and topK cannot be combined; FoundationModels samples with one or the other")
    case (.some(let probability), nil):
        guard probability > 0 && probability <= 1 else { throw invalidArguments("topP must be greater than 0 and at most 1") }
        return .random(probabilityThreshold: probability, seed: seed)
    case (nil, .some(let k)):
        guard k > 0 else { throw invalidArguments("topK must be greater than 0") }
        return .random(top: k, seed: seed)
    case (nil, nil):
        // A probability threshold of 1 samples from the whole distribution, which is the
        // default behaviour, but makes the seed apply.
        return seed.map { value in .random(probabilityThreshold: 1, seed: value) }
    }
}

@available(iOS 26.0, *)
private func mapGenerationError(_ error: LanguageModelSession.GenerationError) -> PluginError {
    let message = error.localizedDescription
    switch error {
    case .exceededContextWindowSize:
        return PluginError(code: "LLM_CONTEXT_EXCEEDED", message: message, details: ["reason": message])
    case .guardrailViolation, .refusal:
        return PluginError(code: "LLM_CONTENT_FILTERED", message: message)
    case .assetsUnavailable:
        return llmNotAvailable(message)
    default:
        return llmGenerationFailed(message)
    }
}

private func mapLlmError(_ error: Error) -> PluginError {
    if let pluginError = error as? PluginError {
        return pluginError
    }
    if #available(iOS 26.0, *) {
        if let generationError = error as? LanguageModelSession.GenerationError {
            return mapGenerationError(generationError)
        }
        if let toolError = error as? LanguageModelSession.ToolCallError {
            let message = toolError.localizedDescription
            return PluginError(
                code: "LLM_TOOL_EXECUTION_FAILED",
                message: message,
                details: ["toolName": toolError.tool.name, "reason": message]
            )
        }
    }
    return llmGenerationFailed(error.localizedDescription)
}

private struct LlmUsage {
    let promptTokens: Int
    let completionTokens: Int

    var json: [String: Any] {
        return [
            "promptTokens": promptTokens,
            "completionTokens": completionTokens,
            "totalTokens": promptTokens + completionTokens,
        ]
    }
}

/// Counts tokens with the model's own tokenizer. The prompt count covers the whole
/// transcript (instructions, history, tool calls and outputs), which is what the model read.
@available(iOS 26.0, *)
private func llmUsage(model: SystemLanguageModel, session: LanguageModelSession, completion: String) async -> LlmUsage? {
    guard #available(iOS 26.4, *) else { return nil }
    guard let total = try? await model.tokenCount(for: session.transcript),
          let completionTokens = try? await model.tokenCount(for: completion) else {
        return nil
    }
    return LlmUsage(promptTokens: max(0, total - completionTokens), completionTokens: completionTokens)
}

@available(iOS 26.0, *)
private final class LlmSessionEntry {
    let session: LanguageModelSession
    let model: SystemLanguageModel
    let options: GenerationOptions
    let recorder: ToolCallRecorder
    let requiresTool: Bool

    init(session: LanguageModelSession, model: SystemLanguageModel, options: GenerationOptions, recorder: ToolCallRecorder, requiresTool: Bool) {
        self.session = session
        self.model = model
        self.options = options
        self.recorder = recorder
        self.requiresTool = requiresTool
    }
}

@available(iOS 26.0, *)
private struct LlmTurn {
    let session: LanguageModelSession
    let model: SystemLanguageModel
    let prompt: String
    let responseSchema: String?
    let options: GenerationOptions
    let recorder: ToolCallRecorder
}

/// Runs one model turn and returns the `LlmGenerateResult` object. With `events`, it also
/// sends `LlmStreamEvent` objects: text deltas as they are generated, each tool call, and a
/// final `done` event.
@available(iOS 26.0, *)
private func runLlmTurn(_ turn: LlmTurn, events: Channel?) async throws -> [String: Any] {
    turn.recorder.begin(onCall: events.map { channel in
        { call in sendLlmEvent(["type": "toolCall", "toolCall": call], to: channel) }
    })

    let content: String
    if let schema = buildGenerationSchema(from: turn.responseSchema) {
        let response = try await turn.session.respond(to: turn.prompt, schema: schema, options: turn.options)
        content = response.content.jsonString
        sendLlmEvent(["type": "delta", "content": content], to: events)
    } else if let schemaString = meaningfulSchema(turn.responseSchema) {
        let prompt = preparePromptWithSchema(prompt: turn.prompt, schemaString: schemaString)
        content = sanitizeJSONOutput(try await turn.session.respond(to: prompt, options: turn.options).content)
        sendLlmEvent(["type": "delta", "content": content], to: events)
    } else if let events = events {
        var streamed = ""
        for try await snapshot in turn.session.streamResponse(to: turn.prompt, options: turn.options) {
            let text = snapshot.content
            if text.hasPrefix(streamed) && text.count > streamed.count {
                sendLlmEvent(["type": "delta", "content": String(text.dropFirst(streamed.count))], to: events)
            }
            streamed = text
        }
        content = streamed
    } else {
        content = try await turn.session.respond(to: turn.prompt, options: turn.options).content
    }

    let usage = await llmUsage(model: turn.model, session: turn.session, completion: content)
    var finishReason = "stop"
    if let limit = turn.options.maximumResponseTokens, let usage = usage, usage.completionTokens >= limit {
        finishReason = "length"
    }

    var result: [String: Any] = [
        "content": content,
        "model": llmModelID,
        "finishReason": finishReason,
        "toolCalls": turn.recorder.snapshot(),
    ]
    var done: [String: Any] = ["type": "done", "content": content, "finishReason": finishReason]
    if let usage = usage {
        result["usage"] = usage.json
        done["usage"] = usage.json
    }
    sendLlmEvent(done, to: events)
    return result
}
#else
private func mapLlmError(_ error: Error) -> PluginError {
    return (error as? PluginError) ?? llmGenerationFailed(error.localizedDescription)
}
#endif

// MARK: - Plugin Implementation

class DeviceAiPlugin: Plugin {
    private let speechSynthesizer = AVSpeechSynthesizer()

    // Speech state is only touched on the main queue.
    private var liveRecognition: LiveRecognition?
    private var pendingStreamStops: [String: [Invoke]] = [:]
    private var finishedStreams: [String: Result<RecognitionResult, PluginError>] = [:]
    private var fileRecognitionTasks: [String: SFSpeechRecognitionTask] = [:]

    // LLM sessions are only touched on Tauri's serial IPC queue.
    private var llmSessions: [String: AnyObject] = [:]

    // MARK: - Capabilities

    @objc public func getCapabilities(_ invoke: Invoke) {
        Task {
            invoke.resolve(await currentCapabilities())
        }
    }

    // MARK: - Speech Recognition

    @objc public func speechRecognize(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(SpeechRecognizeArgs.self) else { return }
        let options = args.options

        DispatchQueue.main.async { [weak self] in
            guard let self = self else { return }

            let recognizer: SFSpeechRecognizer
            do {
                recognizer = try makeSpeechRecognizer(language: options?.language)
            } catch {
                invoke.reject(pluginError(from: error, code: "SPEECH_RECOGNITION_FAILED"))
                return
            }

            switch options?.audioSource {
            case .none, .some(.microphone):
                self.recognizeFromMicrophone(recognizer: recognizer, continuous: options?.continuous ?? false, invoke: invoke)
            case .some(.filePath(let path)):
                guard FileManager.default.isReadableFile(atPath: path) else {
                    invoke.reject(invalidArguments("Audio file not found or not readable: \(path)"))
                    return
                }
                self.recognizeFile(at: URL(fileURLWithPath: path), removeWhenDone: false, recognizer: recognizer, invoke: invoke)
            case .some(.base64(let encoded)):
                guard let data = Data(base64Encoded: encoded) else {
                    invoke.reject(invalidArguments("audioSource.base64 is not valid base64"))
                    return
                }
                self.recognizeAudioData(data, recognizer: recognizer, invoke: invoke)
            case .some(.bytes(let bytes)):
                self.recognizeAudioData(Data(bytes), recognizer: recognizer, invoke: invoke)
            }
        }
    }

    private func recognizeFromMicrophone(recognizer: SFSpeechRecognizer, continuous: Bool, invoke: Invoke) {
        authorizeSpeech(needsMicrophone: true) { [weak self] error in
            guard let self = self else { return }
            if let error = error {
                invoke.reject(error)
                return
            }
            guard self.liveRecognition == nil else {
                invoke.reject(speechRecognizerBusy())
                return
            }

            let live = LiveRecognition(
                id: UUID().uuidString,
                recognizer: recognizer,
                continuous: continuous,
                onTranscript: { _, _ in },
                onFinish: { [weak self] outcome in
                    self?.liveRecognition = nil
                    invoke.settle(outcome)
                }
            )
            self.startLiveRecognition(live, invoke: invoke)
        }
    }

    private func startLiveRecognition(_ live: LiveRecognition, invoke: Invoke, onStarted: () -> Void = {}) {
        do {
            try live.start()
            liveRecognition = live
            onStarted()
        } catch {
            invoke.reject(pluginError(from: error, code: "SPEECH_RECOGNITION_FAILED"))
        }
    }

    private func recognizeAudioData(_ data: Data, recognizer: SFSpeechRecognizer, invoke: Invoke) {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("speech-\(UUID().uuidString).wav")
        do {
            try data.write(to: url)
        } catch {
            invoke.reject(speechRecognitionFailed("Failed to write the audio to a temporary file: \(error.localizedDescription)"))
            return
        }
        recognizeFile(at: url, removeWhenDone: true, recognizer: recognizer, invoke: invoke)
    }

    private func recognizeFile(at url: URL, removeWhenDone: Bool, recognizer: SFSpeechRecognizer, invoke: Invoke) {
        let cleanUp = {
            if removeWhenDone {
                try? FileManager.default.removeItem(at: url)
            }
        }

        authorizeSpeech(needsMicrophone: false) { [weak self] error in
            guard let self = self else { return }
            if let error = error {
                cleanUp()
                invoke.reject(error)
                return
            }

            let request = SFSpeechURLRecognitionRequest(url: url)
            request.shouldReportPartialResults = false
            recognizer.queue = .main
            let taskID = UUID().uuidString

            self.fileRecognitionTasks[taskID] = recognizer.recognitionTask(with: request) { [weak self] result, error in
                guard let self = self, self.fileRecognitionTasks[taskID] != nil else { return }

                if let result = result, result.isFinal {
                    let recognized = recognitionResult(from: result)
                    if recognized.hasText {
                        invoke.resolve(recognized)
                    } else {
                        invoke.reject(noSpeechDetected())
                    }
                } else if let error = error {
                    invoke.reject(isNoSpeechError(error) ? noSpeechDetected() : speechRecognitionFailed(error.localizedDescription))
                } else {
                    return
                }

                self.fileRecognitionTasks[taskID] = nil
                cleanUp()
            }
        }
    }

    @objc public func speechRecognizeStart(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(SpeechRecognizeStartArgs.self) else { return }
        let options = args.options
        let channel = args.onTranscript

        if let source = options?.audioSource, !source.isMicrophone {
            invoke.reject(invalidArguments("speechRecognizeStart only listens to the microphone. Use speechRecognize for audio files."))
            return
        }

        DispatchQueue.main.async { [weak self] in
            let recognizer: SFSpeechRecognizer
            do {
                recognizer = try makeSpeechRecognizer(language: options?.language)
            } catch {
                invoke.reject(pluginError(from: error, code: "SPEECH_RECOGNITION_FAILED"))
                return
            }

            authorizeSpeech(needsMicrophone: true) { error in
                guard let self = self else { return }
                if let error = error {
                    invoke.reject(error)
                    return
                }
                guard self.liveRecognition == nil else {
                    invoke.reject(speechRecognizerBusy())
                    return
                }

                let sessionId = UUID().uuidString
                let wantsInterimResults = options?.interimResults ?? false
                let live = LiveRecognition(
                    id: sessionId,
                    recognizer: recognizer,
                    continuous: options?.continuous ?? false,
                    onTranscript: { result, sessionEnded in
                        guard result.isFinal || wantsInterimResults else { return }
                        sendTranscript(result, sessionEnded: sessionEnded, sessionId: sessionId, to: channel)
                    },
                    onFinish: { [weak self] outcome in
                        self?.finishStream(sessionId: sessionId, outcome: outcome)
                    }
                )
                self.startLiveRecognition(live, invoke: invoke) {
                    invoke.resolve(sessionId)
                }
            }
        }
    }

    /// Hands a streaming session's outcome to `speechRecognizeStop`. The channel has
    /// already received the event with `sessionEnded: true`.
    private func finishStream(sessionId: String, outcome: Result<RecognitionResult, PluginError>) {
        liveRecognition = nil

        if let waiting = pendingStreamStops.removeValue(forKey: sessionId) {
            waiting.forEach { invoke in invoke.settle(outcome) }
        } else {
            finishedStreams[sessionId] = outcome
        }
    }

    @objc public func speechRecognizeStop(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(SpeechRecognizeStopArgs.self) else { return }
        let sessionId = args.sessionId

        DispatchQueue.main.async { [weak self] in
            guard let self = self else { return }

            if let outcome = self.finishedStreams.removeValue(forKey: sessionId) {
                invoke.settle(outcome)
                return
            }

            guard let live = self.liveRecognition, live.id == sessionId else {
                invoke.reject(PluginError(
                    code: "INVALID_SESSION_ID",
                    message: "Speech session not found: \(sessionId)",
                    details: ["sessionId": sessionId]
                ))
                return
            }

            self.pendingStreamStops[sessionId, default: []].append(invoke)
            live.stop()
        }
    }

    // MARK: - Speech Synthesis

    @objc public func speechSynthesize(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(SpeechSynthesizeArgs.self) else { return }

        let utterance = AVSpeechUtterance(string: args.text)

        if let voiceId = args.options?.voice {
            guard let voice = AVSpeechSynthesisVoice(identifier: voiceId) else {
                invoke.reject(invalidArguments("Unknown voice: \(voiceId)"))
                return
            }
            utterance.voice = voice
        }

        if let rate = args.options?.rate {
            utterance.rate = rate * AVSpeechUtteranceDefaultSpeechRate
        }

        if let pitch = args.options?.pitch {
            utterance.pitchMultiplier = pitch
        }

        if let volume = args.options?.volume {
            utterance.volume = volume
        }

        // Flush any in-flight utterance so rapid consecutive calls don't accumulate a
        // playback queue, like Android's TextToSpeech.QUEUE_FLUSH.
        speechSynthesizer.stopSpeaking(at: .immediate)
        speechSynthesizer.speak(utterance)
        invoke.resolve()
    }

    private func voiceQuality(_ voice: AVSpeechSynthesisVoice) -> String {
        if #available(iOS 16.0, *), voice.quality == .premium {
            return "premium"
        }
        return voice.quality == .enhanced ? "enhanced" : "default"
    }

    private func voiceGender(_ voice: AVSpeechSynthesisVoice) -> String? {
        switch voice.gender {
        case .male: return "male"
        case .female: return "female"
        default: return nil
        }
    }

    @objc public func speechGetVoices(_ invoke: Invoke) {
        let defaultVoiceID = AVSpeechSynthesisVoice(language: AVSpeechSynthesisVoice.currentLanguageCode())?.identifier
        let voices = AVSpeechSynthesisVoice.speechVoices().map { voice in
            Voice(
                id: voice.identifier,
                name: voice.name,
                language: voice.language,
                isDefault: voice.identifier == defaultVoiceID,
                quality: voiceQuality(voice),
                gender: voiceGender(voice)
            )
        }

        invoke.resolve(voices)
    }

    // MARK: - Vision

    @objc public func visionRecognizeText(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(VisionRecognizeTextArgs.self) else { return }
        guard let image = loadImage(from: args.image) else {
            invoke.reject(invalidImageData())
            return
        }

        let request = VNRecognizeTextRequest()
        request.recognitionLevel = args.options?.recognitionLevel == "fast" ? .fast : .accurate
        if let languages = args.options?.languages, !languages.isEmpty {
            request.recognitionLanguages = languages
        }

        do {
            try performVision([request], on: image)
        } catch {
            invoke.reject(imageProcessingFailed(error.localizedDescription))
            return
        }

        let blocks: [TextBlock] = (request.results ?? []).compactMap { observation in
            guard let candidate = observation.topCandidates(1).first else { return nil }
            let boundingBox = topLeftBoundingBox(fromVision: observation.boundingBox)
            return TextBlock(
                text: candidate.string,
                boundingBox: boundingBox,
                lines: [TextLine(text: candidate.string, boundingBox: boundingBox)],
                confidence: candidate.confidence
            )
        }

        invoke.resolve(TextRecognitionResult(text: blocks.map { block in block.text }.joined(separator: "\n"), blocks: blocks))
    }

    @objc public func visionDetectBarcodes(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(VisionDetectBarcodesArgs.self) else { return }
        guard let image = loadImage(from: args.image) else {
            invoke.reject(invalidImageData())
            return
        }

        let requestedFormats = Set(args.options?.formats ?? [])
        let request = makeBarcodeRequest()
        let symbologies = requestedFormats.flatMap(barcodeSymbologies)
        if !symbologies.isEmpty {
            request.symbologies = symbologies
        }

        do {
            try performVision([request], on: image)
        } catch {
            invoke.reject(imageProcessingFailed(error.localizedDescription))
            return
        }

        let barcodes: [Barcode] = (request.results ?? []).compactMap { observation in
            let decoded = barcodeFormatAndValue(symbology: observation.symbology, payload: observation.payloadStringValue ?? "")
            guard requestedFormats.isEmpty || requestedFormats.contains(decoded.format) else { return nil }
            return Barcode(
                format: decoded.format,
                rawValue: decoded.rawValue,
                boundingBox: topLeftBoundingBox(fromVision: observation.boundingBox)
            )
        }

        invoke.resolve(barcodes)
    }

    @objc public func visionDetectFaces(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(VisionDetectFacesArgs.self) else { return }
        guard let image = loadImage(from: args.image) else {
            invoke.reject(invalidImageData())
            return
        }

        let detectLandmarks = args.options?.detectLandmarks ?? false
        let classifyAttributes = args.options?.classifyAttributes ?? false
        let rectanglesRequest = VNDetectFaceRectanglesRequest()
        let landmarksRequest = VNDetectFaceLandmarksRequest()

        do {
            try performVision([rectanglesRequest], on: image)
            if detectLandmarks {
                // Run on its own, the landmarks request reports roll and yaw as 0. Feeding it
                // the rectangle observations keeps the box and angles identical either way.
                landmarksRequest.inputFaceObservations = rectanglesRequest.results ?? []
                try performVision([landmarksRequest], on: image)
            }
        } catch {
            invoke.reject(imageProcessingFailed(error.localizedDescription))
            return
        }

        let observations = (detectLandmarks ? landmarksRequest.results : rectanglesRequest.results) ?? []
        let attributeCandidates = classifyAttributes && !observations.isEmpty ? detectFaceAttributes(in: image) : []

        let faces: [Face] = observations.map { observation in
            let faceBox = observation.boundingBox
            return Face(
                boundingBox: topLeftBoundingBox(fromVision: faceBox),
                landmarks: detectLandmarks ? observation.landmarks.map { landmarks in faceLandmarks(landmarks, faceBox: faceBox) } : nil,
                attributes: classifyAttributes ? matchingAttributes(for: faceBox, in: attributeCandidates) : nil,
                rollAngle: observation.roll.map { roll in degrees(fromRadians: roll) },
                yawAngle: observation.yaw.map { yaw in degrees(fromRadians: yaw) }
            )
        }

        invoke.resolve(faces)
    }

    @objc public func visionClassifyImage(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(VisionClassifyImageArgs.self) else { return }
        guard let image = loadImage(from: args.image) else {
            invoke.reject(invalidImageData())
            return
        }

        let request = VNClassifyImageRequest()
        do {
            try performVision([request], on: image)
        } catch {
            invoke.reject(imageProcessingFailed(error.localizedDescription))
            return
        }

        let maxResults = args.options?.maxResults ?? 10
        let minConfidence = args.options?.minConfidence ?? 0.1
        let classifications: [Classification] = (request.results ?? [])
            .filter { observation in observation.confidence >= minConfidence }
            .sorted { a, b in a.confidence > b.confidence }
            .prefix(maxResults)
            .map { observation in Classification(identifier: observation.identifier, confidence: observation.confidence) }

        invoke.resolve(classifications)
    }

    // MARK: - Text Processing

    @objc public func textIdentifyLanguage(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(TextIdentifyLanguageArgs.self) else { return }

        let recognizer = NLLanguageRecognizer()
        recognizer.processString(args.text)

        guard let dominant = recognizer.dominantLanguage else {
            invoke.reject(PluginError(code: "TEXT_PROCESSING_FAILED", message: "Could not identify the language of the text"))
            return
        }

        let hypotheses = recognizer.languageHypotheses(withMaximum: 5)
        let alternatives = hypotheses
            .filter { language, _ in language != dominant }
            .map { language, confidence in LanguageAlternative(language: language.rawValue, confidence: Float(confidence)) }
            .sorted { a, b in a.confidence > b.confidence }

        invoke.resolve(LanguageIdentificationResult(
            language: dominant.rawValue,
            confidence: Float(hypotheses[dominant] ?? 1.0),
            alternatives: alternatives
        ))
    }

    @objc public func textCheckTranslationAvailability(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(TextCheckTranslationAvailabilityArgs.self) else { return }

        #if canImport(Translation)
        // textTranslate needs TranslationSession(installedSource:target:), which is iOS 26+,
        // so earlier versions report every pair as unsupported.
        if #available(iOS 26.0, *) {
            Task {
                let status = await LanguageAvailability().status(
                    from: Locale.Language(identifier: args.from),
                    to: Locale.Language(identifier: args.to)
                )
                let statusName: String
                switch status {
                case .installed: statusName = "installed"
                case .supported: statusName = "supported"
                case .unsupported: statusName = "unsupported"
                @unknown default: statusName = "unsupported"
                }
                invoke.resolve(TranslationAvailabilityResult(status: statusName, sourceLanguage: args.from, targetLanguage: args.to))
            }
            return
        }
        #endif

        invoke.resolve(TranslationAvailabilityResult(status: "unsupported", sourceLanguage: args.from, targetLanguage: args.to))
    }

    @objc public func textTranslate(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(TextTranslateArgs.self) else { return }

        if args.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            invoke.resolve(TranslationResult(translatedText: "", sourceLanguage: args.from, targetLanguage: args.to))
            return
        }

        #if canImport(Translation)
        if #available(iOS 26.0, *) {
            Task {
                invoke.settle(await translate(args))
            }
            return
        }
        #endif

        invoke.reject(featureNotAvailable("translation (requires iOS 26 or later)"))
    }

    #if canImport(Translation)
    @available(iOS 26.0, *)
    private func translate(_ args: TextTranslateArgs) async -> Result<TranslationResult, PluginError> {
        let source = Locale.Language(identifier: args.from)
        let target = Locale.Language(identifier: args.to)
        let pairDetails = ["sourceLanguage": args.from, "targetLanguage": args.to]

        if await LanguageAvailability().status(from: source, to: target) == .unsupported {
            return .failure(languageNotSupported(args.to, message: "Translation from '\(args.from)' to '\(args.to)' is not supported on this device"))
        }

        do {
            let response = try await TranslationSession(installedSource: source, target: target).translate(args.text)
            return .success(TranslationResult(translatedText: response.targetText, sourceLanguage: args.from, targetLanguage: args.to))
        } catch TranslationError.notInstalled {
            return .failure(PluginError(
                code: "MODEL_NOT_INSTALLED",
                message: "The translation model for '\(args.from)' to '\(args.to)' is not installed on this device",
                details: pairDetails.merging(["modelType": "translation"]) { current, _ in current }
            ))
        } catch TranslationError.unsupportedSourceLanguage {
            return .failure(languageNotSupported(args.from, message: "Source language '\(args.from)' is not supported for translation"))
        } catch TranslationError.unsupportedTargetLanguage {
            return .failure(languageNotSupported(args.to, message: "Target language '\(args.to)' is not supported for translation"))
        } catch TranslationError.unsupportedLanguagePairing {
            return .failure(languageNotSupported(args.to, message: "Translation from '\(args.from)' to '\(args.to)' is not supported"))
        } catch {
            return .failure(PluginError(code: "TRANSLATION_FAILED", message: "Translation failed: \(error.localizedDescription)"))
        }
    }
    #endif

    // MARK: - LLM (FoundationModels)

    @objc public func llmCheckAvailability(_ invoke: Invoke) {
        #if canImport(FoundationModels)
        if #available(iOS 26.0, *) {
            switch SystemLanguageModel.default.availability {
            case .available:
                invoke.resolve(["available": true])
            case .unavailable(let reason):
                invoke.resolve(["available": false, "reason": String(describing: reason)])
            }
            return
        }
        invoke.resolve(["available": false, "reason": "Requires iOS 26 or later"])
        #else
        invoke.resolve(["available": false, "reason": "FoundationModels not available (requires iOS 26 SDK)"])
        #endif
    }

    @objc public func llmGetModelInfo(_ invoke: Invoke) {
        #if canImport(FoundationModels)
        guard #available(iOS 26.0, *) else {
            invoke.reject(llmNotAvailable("Requires iOS 26 or later"))
            return
        }

        let generalContext = SystemLanguageModel.default.contextSize
        let taggingContext = SystemLanguageModel(useCase: .contentTagging).contextSize
        invoke.resolve([
            "id": llmModelID,
            "name": "Apple Foundation Model",
            "provider": "apple-foundationmodels",
            "contextWindow": generalContext,
            "onDevice": true,
            "capabilities": [
                "streaming": true,
                "systemPrompts": true,
                "temperatureControl": true,
                "maxTokensControl": true,
                "seedSupport": true,
                "topPSupport": true,
                "topKSupport": true,
                "summarize": true,
                "rewrite": true,
                "structuredOutput": true,
                "toolCalling": true,
            ] as [String: Any],
            "availableTargets": [
                [
                    "id": "system",
                    "name": "Apple Foundation Models (On-Device)",
                    "contextWindow": generalContext,
                    "onDevice": true,
                ],
                [
                    "id": "content-tagging",
                    "name": "Apple Foundation Models (Content Tagging)",
                    "contextWindow": taggingContext,
                    "onDevice": true,
                ],
            ] as [[String: Any]],
        ] as [String: Any])
        #else
        invoke.reject(llmNotAvailable("FoundationModels not available (requires iOS 26 SDK)"))
        #endif
    }

    @objc public func llmGenerate(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmGenerateArgs.self) else { return }
        startGeneration(args.options, events: nil, invoke: invoke)
    }

    @objc public func llmGenerateStream(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmGenerateStreamArgs.self) else { return }
        startGeneration(args.options, events: args.onEvent, invoke: invoke)
    }

    private func failLlm(_ error: Error, events: Channel?, invoke: Invoke) {
        let mapped = mapLlmError(error)
        sendLlmError(mapped, to: events)
        invoke.reject(mapped)
    }

    private func startGeneration(_ options: LlmGenerateOptionsInner, events: Channel?, invoke: Invoke) {
        #if canImport(FoundationModels)
        guard #available(iOS 26.0, *) else {
            failLlm(llmNotAvailable("Requires iOS 26 or later"), events: events, invoke: invoke)
            return
        }

        do {
            let images = options.images ?? []
            let model = try makeSystemLanguageModel(modelTarget: options.modelTarget, useCase: options.useCase)
            let tools = try resolveTools(options.tools, toolChoice: options.toolChoice, imageCount: images.count, acceptsImages: true)
            let recorder = ToolCallRecorder()
            let session = LanguageModelSession(
                model: model,
                tools: try buildTools(tools, images: images, maxToolCalls: options.maxToolCalls, recorder: recorder),
                instructions: nonEmpty(options.systemPrompt)
            )
            let generationOptions = GenerationOptions(
                sampling: try samplingMode(topP: options.topP, topK: options.topK, seed: options.seed),
                temperature: options.temperature,
                maximumResponseTokens: options.maxTokens
            )
            let turn = LlmTurn(
                session: session,
                model: model,
                prompt: augmentedPrompt(options.prompt, imageCount: images.count, tools: tools, toolChoice: options.toolChoice),
                responseSchema: options.responseSchema?.rawJSON,
                options: generationOptions,
                recorder: recorder
            )
            runTurn(turn, events: events, invoke: invoke)
        } catch {
            failLlm(error, events: events, invoke: invoke)
        }
        #else
        failLlm(llmNotAvailable("FoundationModels not available (requires iOS 26 SDK)"), events: events, invoke: invoke)
        #endif
    }

    #if canImport(FoundationModels)
    @available(iOS 26.0, *)
    private func runTurn(_ turn: LlmTurn, events: Channel?, invoke: Invoke) {
        Task {
            do {
                invoke.resolve(try await runLlmTurn(turn, events: events))
            } catch {
                self.failLlm(error, events: events, invoke: invoke)
            }
        }
    }
    #endif

    @objc public func llmCreateSession(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmSessionOptionsArgs.self) else { return }

        #if canImport(FoundationModels)
        guard #available(iOS 26.0, *) else {
            invoke.reject(llmNotAvailable("Requires iOS 26 or later"))
            return
        }

        do {
            let options = args.options
            let model = try makeSystemLanguageModel(modelTarget: options?.modelTarget, useCase: options?.useCase)
            let tools = try resolveTools(options?.tools, toolChoice: options?.toolChoice, imageCount: 0, acceptsImages: false)
            let recorder = ToolCallRecorder()
            let session = LanguageModelSession(
                model: model,
                tools: try buildTools(tools, images: [], maxToolCalls: options?.maxToolCalls, recorder: recorder),
                instructions: nonEmpty(options?.systemPrompt)
            )
            let sessionId = UUID().uuidString

            llmSessions[sessionId] = LlmSessionEntry(
                session: session,
                model: model,
                options: GenerationOptions(temperature: options?.temperature, maximumResponseTokens: options?.maxTokens),
                recorder: recorder,
                requiresTool: options?.toolChoice == "required" && !tools.isEmpty
            )
            invoke.resolve(sessionId)
        } catch {
            invoke.reject(mapLlmError(error))
        }
        #else
        invoke.reject(llmNotAvailable("FoundationModels not available (requires iOS 26 SDK)"))
        #endif
    }

    @objc public func llmSessionSend(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmSessionSendArgs.self) else { return }
        sendSessionMessage(sessionId: args.sessionId, message: args.message, events: nil, invoke: invoke)
    }

    @objc public func llmSessionSendStream(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmSessionSendStreamArgs.self) else { return }
        sendSessionMessage(sessionId: args.sessionId, message: args.message, events: args.onEvent, invoke: invoke)
    }

    private func sendSessionMessage(sessionId: String, message: String, events: Channel?, invoke: Invoke) {
        #if canImport(FoundationModels)
        guard #available(iOS 26.0, *) else {
            failLlm(llmNotAvailable("Requires iOS 26 or later"), events: events, invoke: invoke)
            return
        }
        guard let entry = llmSessions[sessionId] as? LlmSessionEntry else {
            failLlm(llmSessionNotFound(sessionId), events: events, invoke: invoke)
            return
        }

        let turn = LlmTurn(
            session: entry.session,
            model: entry.model,
            prompt: entry.requiresTool ? message + "\n" + requiredToolInstruction : message,
            responseSchema: nil,
            options: entry.options,
            recorder: entry.recorder
        )
        runTurn(turn, events: events, invoke: invoke)
        #else
        failLlm(llmNotAvailable("FoundationModels not available (requires iOS 26 SDK)"), events: events, invoke: invoke)
        #endif
    }

    @objc public func llmDestroySession(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmDestroySessionArgs.self) else { return }

        guard llmSessions.removeValue(forKey: args.sessionId) != nil else {
            invoke.reject(llmSessionNotFound(args.sessionId))
            return
        }
        invoke.resolve()
    }

    @objc public func llmSummarize(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmSummarizeArgs.self) else { return }
        respondOnce(
            prompt: "Summarize the following text concisely:\n\n\(args.options.text)",
            resultKey: "summary",
            invoke: invoke
        )
    }

    @objc public func llmRewrite(_ invoke: Invoke) {
        guard let args = invoke.decodeArgs(LlmRewriteArgs.self) else { return }
        let tone = args.options.tone ?? "professional"
        respondOnce(
            prompt: "Rewrite the following text in a \(tone) tone. Return only the rewritten text:\n\n\(args.options.text)",
            resultKey: "rewrittenText",
            invoke: invoke
        )
    }

    private func respondOnce(prompt: String, resultKey: String, invoke: Invoke) {
        #if canImport(FoundationModels)
        guard #available(iOS 26.0, *) else {
            invoke.reject(llmNotAvailable("Requires iOS 26 or later"))
            return
        }

        do {
            let model = try makeSystemLanguageModel(modelTarget: nil, useCase: nil)
            Task {
                do {
                    let response = try await LanguageModelSession(model: model).respond(to: prompt)
                    invoke.resolve([resultKey: response.content, "model": llmModelID])
                } catch {
                    invoke.reject(mapLlmError(error))
                }
            }
        } catch {
            invoke.reject(mapLlmError(error))
        }
        #else
        invoke.reject(llmNotAvailable("FoundationModels not available (requires iOS 26 SDK)"))
        #endif
    }
}

@_cdecl("init_plugin_device_ai_apis")
func initPlugin() -> Plugin {
    return DeviceAiPlugin()
}
