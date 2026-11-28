// Swift FFI bridge for FoundationModels (macOS 26+).
//
// Provides C-compatible functions via @_cdecl that are called from Rust.
// All complex data is exchanged as JSON strings to avoid fragile C struct matching.
// Returned strings are allocated via strdup() and must be freed by calling
// swift_llm_free_string().
//
// FoundationModels takes text prompts only. Images in the generate options are never
// shown to the model; they are the input of the `ocr` and `barcode` tools.

import Foundation
import FoundationModels
import NaturalLanguage
import Vision
import AppKit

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

private struct AnyCodableDTO: Decodable {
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

private struct ImageSourceDTO: Decodable {
    let base64: String?
    let bytes: [UInt8]?
    let filePath: String?
}

private func getImageData(from dto: ImageSourceDTO) -> Data? {
    if let base64 = dto.base64 {
        let cleaned: String
        if base64.starts(with: "data:") {
            if let commaIndex = base64.firstIndex(of: ",") {
                cleaned = String(base64[base64.index(after: commaIndex)...])
            } else {
                cleaned = base64
            }
        } else {
            cleaned = base64
        }
        return Data(base64Encoded: cleaned)
    } else if let bytes = dto.bytes {
        return Data(bytes)
    } else if let filePath = dto.filePath {
        return try? Data(contentsOf: URL(fileURLWithPath: filePath))
    }
    return nil
}

/// An error a tool reports to the model's caller. FoundationModels wraps it in
/// `LanguageModelSession.ToolCallError`, which `bridgeError(from:)` maps to
/// `LLM_TOOL_EXECUTION_FAILED`.
private struct ToolFailure: LocalizedError {
    let message: String

    var errorDescription: String? { message }
}

private func cgImage(from data: Data) throws -> CGImage {
    guard let image = NSImage(data: data),
          let cgImage = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
        throw ToolFailure(message: "The attached image could not be decoded")
    }
    return cgImage
}

private func executeOCR(on data: Data) throws -> String {
    let requestHandler = VNImageRequestHandler(cgImage: try cgImage(from: data), options: [:])
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    try requestHandler.perform([request])
    let observations = request.results ?? []
    return observations.compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
}

private func executeBarcode(on data: Data) throws -> String {
    let requestHandler = VNImageRequestHandler(cgImage: try cgImage(from: data), options: [:])
    let request = VNDetectBarcodesRequest()
    try requestHandler.perform([request])
    let observations = request.results ?? []
    return observations.compactMap { $0.payloadStringValue }.joined(separator: ", ")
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

private func preparePromptWithSchema(prompt: String, schemaString: String?) -> String {
    guard let schemaString, !schemaString.isEmpty, schemaString != "{}" else { return prompt }
    return """
\(prompt)

[SCHEMA REQUIREMENT]
Respond ONLY with a valid JSON object strictly conforming to the following JSON schema. Do NOT include markdown code fences, explanation, or commentary outside the JSON:
\(schemaString)
"""
}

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

private func buildGenerationSchema(from schemaString: String?) -> GenerationSchema? {
    guard let schemaString, !schemaString.isEmpty, schemaString != "{}",
          let data = schemaString.data(using: .utf8),
          let dict = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
          let root = buildDynamicSchema(from: dict, name: dict["title"] as? String ?? "Response") else {
        return nil
    }
    return try? GenerationSchema(root: root, dependencies: [])
}

// MARK: - Errors

/// An error with a code from the Rust `Error::code()` list. Rust rebuilds the typed error
/// with `Error::from_code`.
private struct BridgeError: Error {
    let code: String
    let message: String
    var details: [String: String]? = nil

    static func invalidArguments(_ message: String) -> BridgeError {
        BridgeError(code: "INVALID_ARGUMENTS", message: message)
    }

    static func sessionNotFound(_ sessionID: String) -> BridgeError {
        BridgeError(
            code: "LLM_SESSION_NOT_FOUND",
            message: "Session not found: \(sessionID)",
            details: ["sessionId": sessionID]
        )
    }
}

private struct ErrorEnvelopeDTO: Encodable {
    let error: String
    let code: String
    let details: [String: String]?
}

private func bridgeError(from error: Error) -> BridgeError {
    if let error = error as? BridgeError {
        return error
    }
    if let error = error as? LanguageModelSession.ToolCallError {
        return BridgeError(
            code: "LLM_TOOL_EXECUTION_FAILED",
            message: error.underlyingError.localizedDescription,
            details: ["toolName": error.tool.name]
        )
    }
    guard let error = error as? LanguageModelSession.GenerationError else {
        return BridgeError(code: "LLM_GENERATION_FAILED", message: error.localizedDescription)
    }
    let code: String
    switch error {
    case .exceededContextWindowSize:
        code = "LLM_CONTEXT_EXCEEDED"
    case .guardrailViolation, .refusal:
        code = "LLM_CONTENT_FILTERED"
    case .assetsUnavailable:
        code = "LLM_NOT_AVAILABLE"
    case .unsupportedGuide:
        code = "INVALID_ARGUMENTS"
    case .unsupportedLanguageOrLocale, .decodingFailure, .rateLimited, .concurrentRequests:
        code = "LLM_GENERATION_FAILED"
    @unknown default:
        code = "LLM_GENERATION_FAILED"
    }
    return BridgeError(code: code, message: error.localizedDescription)
}

// MARK: - JSON

private let encodingFailureJSON = "{\"error\":\"JSON encoding failed\",\"code\":\"PLATFORM_ERROR\"}"

/// Return a JSON-encoded C string. Caller must free via swift_llm_free_string.
private func jsonCString<T: Encodable>(_ value: T) -> UnsafeMutablePointer<CChar> {
    guard let data = try? JSONEncoder().encode(value),
          let str = String(data: data, encoding: .utf8) else {
        return strdup(encodingFailureJSON)
    }
    return strdup(str)
}

private func errorCString(_ error: Error) -> UnsafeMutablePointer<CChar> {
    let bridged = bridgeError(from: error)
    return jsonCString(ErrorEnvelopeDTO(error: bridged.message, code: bridged.code, details: bridged.details))
}

private func decodeOptions<T: Decodable>(_ ptr: UnsafePointer<CChar>) throws -> T {
    do {
        return try JSONDecoder().decode(T.self, from: Data(String(cString: ptr).utf8))
    } catch {
        throw BridgeError.invalidArguments("Failed to parse options: \(error)")
    }
}

// MARK: - Session Storage

private struct StoredSession: @unchecked Sendable {
    let session: LanguageModelSession
    let options: GenerationOptions
    let recorder: ToolCallRecorder
}

/// Thread-safe storage for multi-turn sessions.
///
/// A session answers one message at a time. `acquire` enforces that before the session's
/// tool recorder is reset, so a second request cannot take over the tool events of a
/// response that is still running.
private final class SessionStore: @unchecked Sendable {
    static let shared = SessionStore()
    private var sessions: [String: StoredSession] = [:]
    private var busy: Set<String> = []
    private let lock = NSLock()

    func store(_ session: StoredSession, id: String) {
        lock.lock()
        defer { lock.unlock() }
        sessions[id] = session
    }

    func acquire(_ id: String) throws -> StoredSession {
        lock.lock()
        defer { lock.unlock() }
        guard let session = sessions[id] else {
            throw BridgeError.sessionNotFound(id)
        }
        guard !busy.contains(id) else {
            throw BridgeError(
                code: "LLM_GENERATION_FAILED",
                message: "Session \(id) is still responding to an earlier message"
            )
        }
        busy.insert(id)
        return session
    }

    func release(_ id: String) {
        lock.lock()
        defer { lock.unlock() }
        busy.remove(id)
    }

    func remove(_ id: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        busy.remove(id)
        return sessions.removeValue(forKey: id) != nil
    }
}

// MARK: - Streaming

public typealias StreamCallback = @convention(c) (
    UnsafeMutableRawPointer,   // context (Rust-owned, passed back opaquely)
    UnsafePointer<CChar>       // JSON event string
) -> Int32                     // 0 to continue, anything else to stop

/// Delivers stream events to Rust one at a time.
///
/// FoundationModels may run tool calls concurrently with each other and with the text
/// stream, while Rust holds a single `&mut` handler, so every callback runs under one lock.
/// After the handler asks to stop, or after `close()`, no callback runs again: the Rust
/// context is freed once the FFI function returns.
private final class StreamEmitter: @unchecked Sendable {
    private let lock = NSLock()
    private let context: UnsafeMutableRawPointer
    private let callback: StreamCallback
    private var isOpen = true
    private(set) var isStoppedByHandler = false

    init(context: UnsafeMutableRawPointer, callback: @escaping StreamCallback) {
        self.context = context
        self.callback = callback
    }

    /// Throws `CancellationError` when the stream must end, which unwinds the generation.
    func emit<T: Encodable>(_ event: T) throws {
        lock.lock()
        defer { lock.unlock() }
        guard isOpen else {
            throw CancellationError()
        }
        let json = (try? JSONEncoder().encode(event)).flatMap { String(data: $0, encoding: .utf8) }
            ?? encodingFailureJSON
        if json.withCString({ callback(context, $0) }) != 0 {
            isOpen = false
            isStoppedByHandler = true
            throw CancellationError()
        }
    }

    func close() {
        lock.lock()
        defer { lock.unlock() }
        isOpen = false
    }
}

// MARK: - Tools

/// Records tool calls for one response and forwards them to the stream, if any.
private final class ToolCallRecorder: @unchecked Sendable {
    private let lock = NSLock()
    private let maxCalls: Int?
    private var calls: [ToolCallDTO] = []
    private var emitter: StreamEmitter?

    init(maxCalls: Int?) {
        self.maxCalls = maxCalls
    }

    func begin(emitter: StreamEmitter?) {
        lock.lock()
        defer { lock.unlock() }
        calls = []
        self.emitter = emitter
    }

    /// Returns false when the call limit is reached and the tool must not run.
    func record(name: String, arguments: [String: String]) throws -> Bool {
        lock.lock()
        if let maxCalls, calls.count >= maxCalls {
            lock.unlock()
            return false
        }
        let call = ToolCallDTO(id: "call_\(UUID().uuidString.prefix(8))", name: name, arguments: arguments)
        calls.append(call)
        let emitter = self.emitter
        lock.unlock()
        try emitter?.emit(StreamToolCallDTO(toolCall: call))
        return true
    }

    func snapshot() -> [ToolCallDTO] {
        lock.lock()
        defer { lock.unlock() }
        return calls
    }
}

private let toolCallLimitMessage = "Tool call limit reached."

private func argumentsSchema(name: String, description: String, properties: [DynamicGenerationSchema.Property]) -> GenerationSchema {
    let root = DynamicGenerationSchema(name: "\(name)_args", description: description, properties: properties)
    // The schema is built from constant properties, so a failure is a programming error.
    return try! GenerationSchema(root: root, dependencies: [])
}

/// Native FoundationModels Tool for OCR and barcode perception on attached images.
private struct ImagePerceptionTool: FoundationModels.Tool {
    enum Mode {
        case ocr
        case barcode
    }

    let name: String
    let description: String
    let imageDataList: [Data]
    let mode: Mode
    let recorder: ToolCallRecorder

    var parameters: GenerationSchema {
        argumentsSchema(name: name, description: description, properties: [
            DynamicGenerationSchema.Property(
                name: "imageIndex",
                description: "Zero-based index of the attached image to inspect (0 to \(max(0, imageDataList.count - 1))).",
                schema: DynamicGenerationSchema(type: Int.self),
                isOptional: false
            ),
        ])
    }

    func call(arguments: GeneratedContent) async throws -> String {
        let idx = (try? arguments.value(Int.self, forProperty: "imageIndex")) ?? 0
        guard idx >= 0, idx < imageDataList.count else {
            return "Invalid imageIndex \(idx). Available range: 0..<\(imageDataList.count)."
        }
        guard try recorder.record(name: name, arguments: ["imageIndex": String(idx)]) else {
            return toolCallLimitMessage
        }
        switch mode {
        case .ocr:
            let text = try executeOCR(on: imageDataList[idx])
            return text.isEmpty ? "No text detected." : text
        case .barcode:
            let codes = try executeBarcode(on: imageDataList[idx])
            return codes.isEmpty ? "No barcodes detected." : codes
        }
    }
}

/// Native FoundationModels Tool for identifying the dominant language of text.
private struct IdentifyLanguageTool: FoundationModels.Tool {
    let name: String
    let description: String
    let recorder: ToolCallRecorder

    var parameters: GenerationSchema {
        argumentsSchema(name: name, description: description, properties: [
            DynamicGenerationSchema.Property(
                name: "text",
                description: "The text snippet whose language should be identified.",
                schema: DynamicGenerationSchema(type: String.self),
                isOptional: false
            ),
        ])
    }

    func call(arguments: GeneratedContent) async throws -> String {
        let text = (try? arguments.value(String.self, forProperty: "text")) ?? ""
        guard try recorder.record(name: name, arguments: ["textLength": String(text.count)]) else {
            return toolCallLimitMessage
        }
        let recognizer = NLLanguageRecognizer()
        recognizer.processString(text)
        guard let dominant = recognizer.dominantLanguage else {
            return "Unable to determine language."
        }
        let confidence = recognizer.languageHypotheses(withMaximum: 1)[dominant] ?? 0.0
        return "language=\(dominant.rawValue), confidence=\(String(format: "%.2f", confidence))"
    }
}

/// Native FoundationModels Tool for retrieving current local date, time, timezone, and locale.
private struct CurrentDateTimeTool: FoundationModels.Tool {
    let name: String
    let description: String
    let recorder: ToolCallRecorder

    var parameters: GenerationSchema {
        argumentsSchema(name: name, description: description, properties: [])
    }

    func call(arguments: GeneratedContent) async throws -> String {
        guard try recorder.record(name: name, arguments: [:]) else {
            return toolCallLimitMessage
        }
        let formatter = ISO8601DateFormatter()
        formatter.timeZone = TimeZone.current
        formatter.formatOptions = [.withInternetDateTime, .withTimeZone]
        let iso = formatter.string(from: Date())
        return "iso8601=\(iso), timezone=\(TimeZone.current.identifier), locale=\(Locale.current.identifier)"
    }
}

/// Native FoundationModels Tool for reading plain text from the macOS clipboard.
private struct ReadClipboardTool: FoundationModels.Tool {
    private static let maxChars = 4000

    let name: String
    let description: String
    let recorder: ToolCallRecorder

    var parameters: GenerationSchema {
        argumentsSchema(name: name, description: description, properties: [])
    }

    func call(arguments: GeneratedContent) async throws -> String {
        let rawText = NSPasteboard.general.string(forType: .string) ?? ""
        let trimmed = rawText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard try recorder.record(name: name, arguments: ["charCount": String(trimmed.count)]) else {
            return toolCallLimitMessage
        }
        if trimmed.isEmpty {
            return "Clipboard is empty or does not contain plain text."
        }
        if trimmed.count > Self.maxChars {
            return String(trimmed.prefix(Self.maxChars)) + "\n...[truncated]"
        }
        return trimmed
    }
}

/// Native FoundationModels Tool for inspecting local device and OS diagnostics.
private struct DeviceInfoTool: FoundationModels.Tool {
    private static let bytesPerGB = 1_073_741_824.0

    let name: String
    let description: String
    let recorder: ToolCallRecorder

    var parameters: GenerationSchema {
        argumentsSchema(name: name, description: description, properties: [])
    }

    func call(arguments: GeneratedContent) async throws -> String {
        guard try recorder.record(name: name, arguments: [:]) else {
            return toolCallLimitMessage
        }
        let info = ProcessInfo.processInfo
        let memoryGB = String(format: "%.1f GB", Double(info.physicalMemory) / Self.bytesPerGB)
        let thermal: String
        switch info.thermalState {
        case .nominal: thermal = "nominal"
        case .fair: thermal = "fair"
        case .serious: thermal = "serious"
        case .critical: thermal = "critical"
        @unknown default: thermal = "unknown"
        }
        return "os=\(info.operatingSystemVersionString), cpuCores=\(info.processorCount), memory=\(memoryGB), thermalState=\(thermal), lowPowerMode=\(info.isLowPowerModeEnabled)"
    }
}

/// Build the tools a request asks for.
///
/// Throws `INVALID_ARGUMENTS` for anything the bridge cannot execute: a tool type that is
/// not built in (including `custom`), a tool with `parameters`, a tool listed twice, and
/// images that no `ocr` or `barcode` tool reads. `ocr` and `barcode` are left out when
/// there are no images, because they have nothing to inspect.
private func buildTools(
    from toolDTOs: [ToolDTO]?,
    toolChoice: String?,
    images: [ImageSourceDTO]?,
    recorder: ToolCallRecorder
) throws -> [any FoundationModels.Tool] {
    let imageDataList = try (images ?? []).enumerated().map { index, image in
        guard let data = getImageData(from: image) else {
            throw BridgeError.invalidArguments("Image \(index) could not be read")
        }
        return data
    }
    let requested = toolChoice == "none" ? [] : (toolDTOs ?? [])

    var result: [any FoundationModels.Tool] = []
    var seenTypes: Set<String> = []
    for tool in requested {
        guard !seenTypes.contains(tool.type) else {
            throw BridgeError.invalidArguments("Tool '\(tool.type)' is listed more than once")
        }
        seenTypes.insert(tool.type)
        guard tool.parameters == nil else {
            throw BridgeError.invalidArguments(
                "Tool '\(tool.name ?? tool.type)' has parameters, but only built-in tools without parameters are supported"
            )
        }
        let name = tool.name ?? tool.type
        switch tool.type {
        case "ocr" where !imageDataList.isEmpty:
            result.append(ImagePerceptionTool(
                name: name,
                description: tool.description ?? "Recognize printed and handwritten text in an attached image by imageIndex.",
                imageDataList: imageDataList,
                mode: .ocr,
                recorder: recorder
            ))
        case "barcode" where !imageDataList.isEmpty:
            result.append(ImagePerceptionTool(
                name: name,
                description: tool.description ?? "Detect and decode 1D/2D barcodes or QR codes in an attached image by imageIndex.",
                imageDataList: imageDataList,
                mode: .barcode,
                recorder: recorder
            ))
        case "ocr", "barcode":
            continue
        case "identify_language":
            result.append(IdentifyLanguageTool(
                name: name,
                description: tool.description ?? "Identify the dominant language (BCP-47 tag) of a text snippet.",
                recorder: recorder
            ))
        case "current_datetime":
            result.append(CurrentDateTimeTool(
                name: name,
                description: tool.description ?? "Get the current local date, time, timezone, and user locale.",
                recorder: recorder
            ))
        case "read_clipboard":
            result.append(ReadClipboardTool(
                name: name,
                description: tool.description ?? "Read the current plain-text contents of the system clipboard.",
                recorder: recorder
            ))
        case "device_info":
            result.append(DeviceInfoTool(
                name: name,
                description: tool.description ?? "Get OS version, CPU count, memory, thermal state, and low-power mode status.",
                recorder: recorder
            ))
        default:
            throw BridgeError.invalidArguments(
                "Tool '\(tool.name ?? tool.type)' of type '\(tool.type)' is not supported; only built-in tools can run"
            )
        }
    }

    if !imageDataList.isEmpty && !result.contains(where: { $0 is ImagePerceptionTool }) {
        throw BridgeError.invalidArguments(
            "Images are only read by the ocr and barcode tools; enable one of them to use images"
        )
    }
    if toolChoice == "required" && result.isEmpty {
        throw BridgeError.invalidArguments("toolChoice is 'required' but no tool is available")
    }
    return result
}

// MARK: - Model and Session Setup

private let privateCloudComputeTarget = "private-cloud-compute"

/// FoundationModels exposes no API to choose a Private Cloud Compute model, so the
/// `private-cloud-compute` target is rejected instead of silently running on-device.
private func makeSystemLanguageModel(modelTarget: String?, useCase: String?) throws -> SystemLanguageModel {
    let isContentTagging: Bool
    switch modelTarget?.lowercased() {
    case nil, "system":
        isContentTagging = false
    case "content-tagging", "contenttagging":
        isContentTagging = true
    case privateCloudComputeTarget:
        throw BridgeError.invalidArguments(
            "Model target '\(privateCloudComputeTarget)' is not available: FoundationModels on this OS only runs on-device models"
        )
    case let other?:
        throw BridgeError.invalidArguments("Unknown model target '\(other)'")
    }
    let resolvedUseCase: SystemLanguageModel.UseCase =
        (isContentTagging || useCase?.lowercased() == "contenttagging") ? .contentTagging : .general
    return SystemLanguageModel(useCase: resolvedUseCase, guardrails: .default)
}

/// Sampling with a seed but no top-p or top-k considers every token, as unseeded sampling does.
private let fullProbabilityMass = 1.0

private func makeGenerationOptions(
    temperature: Double?,
    maxTokens: Int?,
    topP: Double? = nil,
    topK: Int? = nil,
    seed: UInt64? = nil
) throws -> GenerationOptions {
    let sampling: GenerationOptions.SamplingMode?
    switch (topP, topK) {
    case (.some, .some):
        throw BridgeError.invalidArguments("Set topP or topK, not both")
    case let (topP?, nil):
        guard topP > 0, topP <= 1 else {
            throw BridgeError.invalidArguments("topP must be greater than 0 and at most 1")
        }
        sampling = .random(probabilityThreshold: topP, seed: seed)
    case let (nil, topK?):
        guard topK > 0 else {
            throw BridgeError.invalidArguments("topK must be at least 1")
        }
        sampling = .random(top: topK, seed: seed)
    case (nil, nil):
        sampling = seed.map { .random(probabilityThreshold: fullProbabilityMass, seed: $0) }
    }
    return GenerationOptions(sampling: sampling, temperature: temperature, maximumResponseTokens: maxTokens)
}

/// FoundationModels has no tool-choice setting, so `required` is an instruction to the
/// model, not a guarantee.
private func makeInstructions(systemPrompt: String?, toolChoice: String?, tools: [any FoundationModels.Tool]) -> String? {
    var parts: [String] = []
    if let systemPrompt, !systemPrompt.isEmpty {
        parts.append(systemPrompt)
    }
    if toolChoice == "required" && !tools.isEmpty {
        parts.append("You must call at least one of the available tools before answering.")
    }
    return parts.isEmpty ? nil : parts.joined(separator: "\n\n")
}

private func makeSession(
    model: SystemLanguageModel,
    tools: [any FoundationModels.Tool],
    systemPrompt: String?,
    toolChoice: String?
) -> LanguageModelSession {
    LanguageModelSession(
        model: model,
        tools: tools,
        instructions: makeInstructions(systemPrompt: systemPrompt, toolChoice: toolChoice, tools: tools).map { Instructions($0) }
    )
}

/// A single-shot generation, ready to run.
private struct PreparedGeneration: @unchecked Sendable {
    let session: LanguageModelSession
    let prompt: String
    let schema: GenerationSchema?
    let wantsJSON: Bool
    let options: GenerationOptions
    let recorder: ToolCallRecorder
}

private func prepareGeneration(_ opts: GenerateOptionsDTO) throws -> PreparedGeneration {
    let recorder = ToolCallRecorder(maxCalls: opts.maxToolCalls)
    let tools = try buildTools(from: opts.tools, toolChoice: opts.toolChoice, images: opts.images, recorder: recorder)
    let model = try makeSystemLanguageModel(modelTarget: opts.modelTarget, useCase: opts.useCase)
    let options = try makeGenerationOptions(
        temperature: opts.temperature,
        maxTokens: opts.maxTokens,
        topP: opts.topP,
        topK: opts.topK,
        seed: opts.seed
    )

    var prompt = opts.prompt
    if let imageCount = opts.images?.count, imageCount > 0 {
        prompt += "\n\n[Attached images available for perception tools: indices 0..<\(imageCount)]"
    }
    let schemaString = opts.responseSchema?.rawJSON
    let schema = buildGenerationSchema(from: schemaString)
    if schema == nil {
        prompt = preparePromptWithSchema(prompt: prompt, schemaString: schemaString)
    }

    return PreparedGeneration(
        session: makeSession(model: model, tools: tools, systemPrompt: opts.systemPrompt, toolChoice: opts.toolChoice),
        prompt: prompt,
        schema: schema,
        wantsJSON: opts.responseSchema != nil,
        options: options,
        recorder: recorder
    )
}

private func respond(_ request: PreparedGeneration) async throws -> String {
    if let schema = request.schema {
        let response = try await request.session.respond(to: request.prompt, schema: schema, options: request.options)
        return response.content.jsonString
    }
    let response = try await request.session.respond(to: request.prompt, options: request.options)
    return request.wantsJSON ? sanitizeJSONOutput(response.content) : response.content
}

/// Stream plain text as deltas, then send `done` with the full content.
///
/// Snapshots of a structured response are complete JSON documents whose key order can
/// change, so no suffix of one is a continuation of the previous one. A request with a
/// response schema therefore sends no deltas, only `done`.
private func streamResponse(
    session: LanguageModelSession,
    prompt: String,
    options: GenerationOptions,
    emitter: StreamEmitter
) async throws {
    var emitted = ""
    var latest = ""
    for try await snapshot in session.streamResponse(to: prompt, options: options) {
        latest = snapshot.content
        if latest.count > emitted.count, latest.hasPrefix(emitted) {
            try emitter.emit(StreamDeltaDTO(content: String(latest.dropFirst(emitted.count))))
            emitted = latest
        }
    }
    try emitter.emit(StreamDoneDTO(content: latest, finishReason: "stop"))
}

/// Run an async block synchronously by blocking the calling thread.
private func runBlocking<T>(_ body: @escaping @Sendable () async throws -> T) throws -> T {
    let semaphore = DispatchSemaphore(value: 0)
    nonisolated(unsafe) var result: Swift.Result<T, Error>?
    Task {
        do {
            let value = try await body()
            result = .success(value)
        } catch {
            result = .failure(error)
        }
        semaphore.signal()
    }
    semaphore.wait()
    return try result!.get()
}

/// Run a stream and return nil on success or an error envelope.
///
/// When the Rust handler stopped the stream, Rust already holds the handler's error, so
/// nothing is returned for it.
private func runStream(
    context: UnsafeMutableRawPointer,
    callback: @escaping StreamCallback,
    _ body: @escaping @Sendable (StreamEmitter) async throws -> Void
) -> UnsafeMutablePointer<CChar>? {
    let emitter = StreamEmitter(context: context, callback: callback)
    defer { emitter.close() }
    do {
        try runBlocking { try await body(emitter) }
        return nil
    } catch {
        return emitter.isStoppedByHandler ? nil : errorCString(error)
    }
}

// MARK: - JSON DTOs (matching Rust camelCase serde)

private struct ToolDTO: Decodable {
    let type: String
    let name: String?
    let description: String?
    let parameters: AnyCodableDTO?
}

private struct ToolCallDTO: Encodable {
    let id: String
    let name: String
    let arguments: [String: String]
}

private struct GenerateOptionsDTO: Decodable {
    let prompt: String
    let images: [ImageSourceDTO]?
    let responseSchema: AnyCodableDTO?
    let modelTarget: String?
    let useCase: String?
    let tools: [ToolDTO]?
    let toolChoice: String?
    let maxToolCalls: Int?
    let systemPrompt: String?
    let temperature: Double?
    let maxTokens: Int?
    let topP: Double?
    let topK: Int?
    let seed: UInt64?
}

private struct SessionOptionsDTO: Decodable {
    let modelTarget: String?
    let useCase: String?
    let tools: [ToolDTO]?
    let toolChoice: String?
    let maxToolCalls: Int?
    let systemPrompt: String?
    let temperature: Double?
    let maxTokens: Int?
}

private struct GenerateResultDTO: Encodable {
    let content: String
    let model: String
    let finishReason: String
    let toolCalls: [ToolCallDTO]
}

private struct AvailabilityDTO: Encodable {
    let available: Bool
    let reason: String?
}

private struct ModelTargetInfoDTO: Encodable {
    let id: String
    let name: String
    let contextWindow: Int
    let onDevice: Bool
}

private struct ModelInfoDTO: Encodable {
    let id: String
    let name: String
    let provider: String
    let contextWindow: Int
    let onDevice: Bool
    let capabilities: ModelCapabilitiesDTO
    let availableTargets: [ModelTargetInfoDTO]
}

private struct ModelCapabilitiesDTO: Encodable {
    let streaming: Bool
    let systemPrompts: Bool
    let temperatureControl: Bool
    let maxTokensControl: Bool
    let seedSupport: Bool
    let topPSupport: Bool
    let topKSupport: Bool
    let summarize: Bool
    let rewrite: Bool
    let multimodal: Bool
    let structuredOutput: Bool
    let toolCalling: Bool
}

private struct StreamToolCallDTO: Encodable {
    let type = "toolCall"
    let toolCall: ToolCallDTO
}

private struct StreamDeltaDTO: Encodable {
    let type = "delta"
    let content: String
}

private struct StreamDoneDTO: Encodable {
    let type = "done"
    let content: String
    let finishReason: String
}

private let modelID = "apple-foundation-model"

// MARK: - FFI Functions

@_cdecl("swift_llm_free_string")
public func freeString(_ ptr: UnsafeMutablePointer<CChar>?) {
    free(ptr)
}

@_cdecl("swift_llm_check_availability")
public func checkAvailability() -> UnsafeMutablePointer<CChar>? {
    let dto: AvailabilityDTO
    switch SystemLanguageModel(guardrails: .default).availability {
    case .available:
        dto = AvailabilityDTO(available: true, reason: nil)
    case .unavailable(let reason):
        dto = AvailabilityDTO(available: false, reason: String(describing: reason))
    @unknown default:
        dto = AvailabilityDTO(available: false, reason: "Unknown unavailability reason")
    }
    return jsonCString(dto)
}

@_cdecl("swift_llm_get_model_info")
public func getModelInfo() -> UnsafeMutablePointer<CChar>? {
    let contextWindow = SystemLanguageModel.default.contextSize
    let dto = ModelInfoDTO(
        id: modelID,
        name: "Apple Foundation Model",
        provider: "apple-foundationmodels",
        contextWindow: contextWindow,
        onDevice: true,
        capabilities: ModelCapabilitiesDTO(
            streaming: true,
            systemPrompts: true,
            temperatureControl: true,
            maxTokensControl: true,
            seedSupport: true,
            topPSupport: true,
            topKSupport: true,
            summarize: true,
            rewrite: true,
            multimodal: false,
            structuredOutput: true,
            toolCalling: true
        ),
        availableTargets: [
            ModelTargetInfoDTO(
                id: "system",
                name: "Apple Foundation Models (On-Device)",
                contextWindow: contextWindow,
                onDevice: true
            ),
            ModelTargetInfoDTO(
                id: "content-tagging",
                name: "Apple Foundation Models (Content Tagging)",
                contextWindow: contextWindow,
                onDevice: true
            ),
        ]
    )
    return jsonCString(dto)
}

@_cdecl("swift_llm_generate")
public func generate(_ optionsJSON: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    do {
        let request = try prepareGeneration(try decodeOptions(optionsJSON))
        request.recorder.begin(emitter: nil)
        let content = try runBlocking { try await respond(request) }
        return jsonCString(GenerateResultDTO(
            content: content,
            model: modelID,
            finishReason: "stop",
            toolCalls: request.recorder.snapshot()
        ))
    } catch {
        return errorCString(error)
    }
}

@_cdecl("swift_llm_generate_stream")
public func generateStream(
    _ optionsJSON: UnsafePointer<CChar>,
    _ context: UnsafeMutableRawPointer,
    _ callback: StreamCallback
) -> UnsafeMutablePointer<CChar>? {
    let request: PreparedGeneration
    do {
        request = try prepareGeneration(try decodeOptions(optionsJSON))
    } catch {
        return errorCString(error)
    }
    return runStream(context: context, callback: callback) { emitter in
        request.recorder.begin(emitter: emitter)
        if request.wantsJSON {
            let content = try await respond(request)
            try emitter.emit(StreamDoneDTO(content: content, finishReason: "stop"))
        } else {
            try await streamResponse(
                session: request.session,
                prompt: request.prompt,
                options: request.options,
                emitter: emitter
            )
        }
    }
}

@_cdecl("swift_llm_create_session")
public func createSession(_ optionsJSON: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    do {
        let opts: SessionOptionsDTO = try decodeOptions(optionsJSON)
        let recorder = ToolCallRecorder(maxCalls: opts.maxToolCalls)
        let tools = try buildTools(from: opts.tools, toolChoice: opts.toolChoice, images: nil, recorder: recorder)
        let model = try makeSystemLanguageModel(modelTarget: opts.modelTarget, useCase: opts.useCase)
        let stored = StoredSession(
            session: makeSession(model: model, tools: tools, systemPrompt: opts.systemPrompt, toolChoice: opts.toolChoice),
            options: try makeGenerationOptions(temperature: opts.temperature, maxTokens: opts.maxTokens),
            recorder: recorder
        )
        let sessionID = UUID().uuidString
        SessionStore.shared.store(stored, id: sessionID)
        return jsonCString(sessionID)
    } catch {
        return errorCString(error)
    }
}

@_cdecl("swift_llm_session_send")
public func sessionSend(
    _ sessionIDPtr: UnsafePointer<CChar>,
    _ messagePtr: UnsafePointer<CChar>
) -> UnsafeMutablePointer<CChar>? {
    let sessionID = String(cString: sessionIDPtr)
    let message = String(cString: messagePtr)
    do {
        let stored = try SessionStore.shared.acquire(sessionID)
        defer { SessionStore.shared.release(sessionID) }
        stored.recorder.begin(emitter: nil)
        let content = try runBlocking {
            try await stored.session.respond(to: message, options: stored.options).content
        }
        return jsonCString(GenerateResultDTO(
            content: content,
            model: modelID,
            finishReason: "stop",
            toolCalls: stored.recorder.snapshot()
        ))
    } catch {
        return errorCString(error)
    }
}

@_cdecl("swift_llm_session_send_stream")
public func sessionSendStream(
    _ sessionIDPtr: UnsafePointer<CChar>,
    _ messagePtr: UnsafePointer<CChar>,
    _ context: UnsafeMutableRawPointer,
    _ callback: StreamCallback
) -> UnsafeMutablePointer<CChar>? {
    let sessionID = String(cString: sessionIDPtr)
    let message = String(cString: messagePtr)
    let stored: StoredSession
    do {
        stored = try SessionStore.shared.acquire(sessionID)
    } catch {
        return errorCString(error)
    }
    defer { SessionStore.shared.release(sessionID) }
    return runStream(context: context, callback: callback) { emitter in
        stored.recorder.begin(emitter: emitter)
        try await streamResponse(session: stored.session, prompt: message, options: stored.options, emitter: emitter)
    }
}

@_cdecl("swift_llm_destroy_session")
public func destroySession(_ sessionIDPtr: UnsafePointer<CChar>) -> Int32 {
    SessionStore.shared.remove(String(cString: sessionIDPtr)) ? 0 : -1
}
