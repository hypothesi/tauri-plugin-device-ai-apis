// Swift FFI bridge for the Apple Translation framework.
//
// Provides C-compatible functions via @_cdecl that are called from Rust.
// Complex data (Translation result) is returned as a JSON string.
// Returned strings are allocated via strdup() and must be freed by calling
// swift_translation_free_string().
//
// build.rs compiles this file for macOS 26, the first release with
// `TranslationSession(installedSource:target:)`, so it needs no availability checks.

import Foundation
import Translation

private let availabilityTimeoutSeconds = 5.0
private let translationTimeoutSeconds = 30.0
private let runLoopSliceSeconds = 0.05

private enum AvailabilityStatus: Int32 {
    case installed = 0
    case supported = 1
    case unsupported = 2
    case timedOut = -1
}

private struct TranslationResultDTO: Encodable {
    let translatedText: String
    let sourceLanguage: String
    let targetLanguage: String
}

private struct TranslationErrorDTO: Encodable {
    let error: String
    let code: String
    let details: [String: String]
}

private func jsonString<T: Encodable>(_ value: T) -> String {
    guard let data = try? JSONEncoder().encode(value),
          let str = String(data: data, encoding: .utf8) else {
        return "{\"error\":\"JSON encoding failed\",\"code\":\"PLATFORM_ERROR\"}"
    }
    return str
}

/// Holds the result of work that may finish after the caller stopped waiting.
///
/// The caller marks the box abandoned when it times out, so a late result is dropped
/// instead of being written while, or after, the caller reads it.
private final class ResultBox<T>: @unchecked Sendable {
    private let lock = NSLock()
    private let semaphore = DispatchSemaphore(value: 0)
    private var value: T?
    private var isAbandoned = false

    func finish(_ newValue: T) {
        lock.lock()
        defer { lock.unlock() }
        guard !isAbandoned else { return }
        value = newValue
        semaphore.signal()
    }

    func wait(seconds: Double) -> T? {
        if Thread.isMainThread {
            // Translation delivers its results on the main queue, so a caller on the main
            // thread keeps the main run loop running while it waits. A caller on another
            // thread depends on the app running that loop, as every app does.
            let deadline = Date().addingTimeInterval(seconds)
            while semaphore.wait(timeout: .now()) == .timedOut && Date() < deadline {
                RunLoop.main.run(mode: .default, before: min(deadline, Date().addingTimeInterval(runLoopSliceSeconds)))
            }
        } else {
            _ = semaphore.wait(timeout: .now() + seconds)
        }
        lock.lock()
        defer { lock.unlock() }
        isAbandoned = true
        return value
    }
}

private func availabilityStatus(from source: Locale.Language, to target: Locale.Language) async -> AvailabilityStatus {
    switch await LanguageAvailability().status(from: source, to: target) {
    case .installed:
        return .installed
    case .supported:
        return .supported
    case .unsupported:
        return .unsupported
    @unknown default:
        return .unsupported
    }
}

/// Returns 0 (installed), 1 (supported, not downloaded), 2 (unsupported), or -1 when the
/// framework did not answer in time.
@_cdecl("swift_translation_check_availability")
public func swift_translation_check_availability(
    sourceLang: UnsafePointer<CChar>,
    targetLang: UnsafePointer<CChar>
) -> Int32 {
    let source = Locale.Language(identifier: String(cString: sourceLang))
    let target = Locale.Language(identifier: String(cString: targetLang))
    let box = ResultBox<AvailabilityStatus>()
    Task {
        box.finish(await availabilityStatus(from: source, to: target))
    }
    return (box.wait(seconds: availabilityTimeoutSeconds) ?? .timedOut).rawValue
}

private func translationJSON(text: String, from: String, to: String) async -> String {
    func failure(_ message: String, code: String, details: [String: String] = [:]) -> String {
        var allDetails = ["sourceLanguage": from, "targetLanguage": to]
        allDetails.merge(details) { _, new in new }
        return jsonString(TranslationErrorDTO(error: message, code: code, details: allDetails))
    }

    let source = Locale.Language(identifier: from)
    let target = Locale.Language(identifier: to)
    if await availabilityStatus(from: source, to: target) == .unsupported {
        return failure(
            "Language pair from '\(from)' to '\(to)' is not supported for on-device translation",
            code: "LANGUAGE_NOT_SUPPORTED",
            details: ["language": "\(from) -> \(to)"]
        )
    }

    do {
        let result = try await TranslationSession(installedSource: source, target: target).translate(text)
        return jsonString(TranslationResultDTO(translatedText: result.targetText, sourceLanguage: from, targetLanguage: to))
    } catch TranslationError.notInstalled {
        return failure(
            "Translation model for '\(from)' to '\(to)' is not installed on this device",
            code: "MODEL_NOT_INSTALLED",
            details: ["modelType": "translation"]
        )
    } catch TranslationError.unsupportedSourceLanguage {
        return failure(
            "Source language '\(from)' is not supported for on-device translation",
            code: "LANGUAGE_NOT_SUPPORTED",
            details: ["language": from]
        )
    } catch TranslationError.unsupportedTargetLanguage {
        return failure(
            "Target language '\(to)' is not supported for on-device translation",
            code: "LANGUAGE_NOT_SUPPORTED",
            details: ["language": to]
        )
    } catch TranslationError.unsupportedLanguagePairing {
        return failure(
            "Translation pair from '\(from)' to '\(to)' is not supported",
            code: "LANGUAGE_NOT_SUPPORTED",
            details: ["language": "\(from) -> \(to)"]
        )
    } catch {
        return failure(error.localizedDescription, code: "TRANSLATION_FAILED")
    }
}

@_cdecl("swift_translation_translate")
public func swift_translation_translate(
    textPtr: UnsafePointer<CChar>,
    fromPtr: UnsafePointer<CChar>,
    toPtr: UnsafePointer<CChar>
) -> UnsafeMutablePointer<CChar> {
    let text = String(cString: textPtr)
    let from = String(cString: fromPtr)
    let to = String(cString: toPtr)

    if text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
        return strdup(jsonString(TranslationResultDTO(translatedText: "", sourceLanguage: from, targetLanguage: to)))
    }

    let box = ResultBox<String>()
    Task {
        box.finish(await translationJSON(text: text, from: from, to: to))
    }
    let json = box.wait(seconds: translationTimeoutSeconds) ?? jsonString(TranslationErrorDTO(
        error: "Translation did not finish within \(Int(translationTimeoutSeconds)) seconds",
        code: "TRANSLATION_FAILED",
        details: ["sourceLanguage": from, "targetLanguage": to]
    ))
    return strdup(json)
}

@_cdecl("swift_translation_free_string")
public func swift_translation_free_string(_ ptr: UnsafeMutablePointer<CChar>?) {
    free(ptr)
}
