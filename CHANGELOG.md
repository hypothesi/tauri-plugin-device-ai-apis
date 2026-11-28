# Changelog

## [0.4.0] - 2026-11-28

### Breaking changes

* Speech `confidence` is optional (`confidence?: number`, Rust `Option<f32>`). It is absent when
  the recognizer gives no score.
* `LlmTool.type` is a closed union of the built-in tools. The `custom` tool type and the tool
  `parameters` field are removed.
* The `private-cloud-compute` model target is removed. No OS provides it. `modelTarget` accepts
  only `system` and `content-tagging` (Rust: the `LlmModelTarget` enum; tool types are the
  `LlmToolType` enum).
* A malformed language model option, such as an unknown tool type, is rejected with
  `INVALID_ARGUMENTS`.
* `capabilities.multimodal` is removed from the model info, and `parsedData` is removed from
  barcodes. No platform ever set either one.
* The error detail keys `expected` and `actual` are removed with `INVALID_IMAGE_FORMAT`.
* The error codes `PLUGIN_INVOKE_ERROR` and `INVALID_IMAGE_FORMAT` are removed
  (`INVALID_IMAGE_FORMAT` also as the Rust `Error::InvalidImageFormat`).
* `isDeviceAiError` is `true` only for objects. A JSON error string is not a `DeviceAiError`
  until `normalizeDeviceAiError` parses it.
* `BarcodeFormat` has a new value, `unknown`, for symbologies without a name in the API.
* macOS voice ids are `AVSpeechSynthesisVoice` identifiers. Saved ids from 0.3.0 no longer match.
* Rust (`device-ai`): the `macos` and `speech_live_ctrl` modules are private. Live transcripts go
  to a per-session callback passed to `Speech::start_recognition`. `Error::ModelNotInstalled` no
  longer has a `details` field.
* Rust (plugin): `get_capabilities` on the mobile adapter returns a `Result`, because it now
  asks the device.
* Cargo features are real compile-time switches (`speech`, `vision`, `text`, `translation`,
  `llm`), on both crates. `translation` is a separate feature and is no longer part of `text`.
* The minimum supported Rust version is 1.89.0 (it was 1.77.2), both crates use the Rust 2024
  edition, and dependencies are pinned to exact versions.
* `@tauri-apps/api` is a required peer dependency of the npm package (it was optional).
* The generated permission descriptions replace the hand-written ones. Identifiers are unchanged.

### Added

* Errors from the iOS and Android bridges keep their `DeviceAiError` code and details. Before,
  they became `PLATFORM_ERROR` or a plain string.
* Runtime capabilities on iOS and Android: `getCapabilities()` checks the device instead of
  returning fixed values.
* iOS: live speech transcripts over a channel, and incremental (streaming) LLM output.
* Transcript events have `sessionEnded` (Rust `session_ended`), `true` on exactly one event per
  live session, the last, so an app can tell when a session ended by itself. A live session
  also ends 30 s after it started, continuous or not, keeping the text heard so far.
* The `useCase` option (`general`, `contentTagging`) and the `content-tagging` model target.
* Native `GenerationSchema` for structured LLM output on Apple FoundationModels.
* LLM tools `identify_language`, `current_datetime`, `read_clipboard`, and `device_info`, added
  after 0.3.0 and not recorded before.
* The `OcrScript`, `LlmUseCase`, and `AudioSource` types are exported from the npm package.
* `DEVICE_AI_REQUIRE_SWIFT_BRIDGE=1` turns a failed Swift bridge compile into a build error.
* The demo app (`examples/tauri-app`, "Device AI Demo") has a new design with light and dark
  themes, keyboard focus and screen reader support, live transcripts, structured output, and
  translation availability. Its automation bridge is an opt-in, debug-only feature bound to
  localhost.
* `npm run qa` fails on any failed check and takes `--out` and `--url` options.
* A license file for each license of the `device-ai` crate (`LICENSE-MIT`, `LICENSE-APACHE`).

### Changed

* Documentation matches the code: the feature table, the translation and streaming APIs, the
  permission list, the error model, platform requirements (Info.plist keys, the Swift rpath), and
  the macOS 26 runtime requirement (#2).
* Every command permission, including the deny permission for translation availability, is
  generated from the command list.
* CI tests, lints, and type-checks the whole workspace on every platform. Publishing waits for
  the iOS, Android, macOS, and Windows builds. Release validation covers both lock files, the
  changelog heading, and the crate README snippet, and publishing retries only while a dependency
  is missing from the index. `Cargo.lock` is tracked, and generated Tauri schemas are not.

### Fixed

* Android:
  * Voices, barcodes, faces, and labels came back in a shape the bridge could not read.
  * OCR for Japanese, Chinese, Korean, and Devanagari loads the app's script recognizer, with
     keep rules for R8. In 0.2.0 the optional script models were declared but did not work.
  * The microphone permission is requested through Tauri, and recognition resumes when the user
     grants it.
  * `<queries>` entries let speech recognition and text-to-speech be found on Android 11+.
  * ML Kit uses the first releases with 16 KB-aligned native libraries.
  * Coordinates are normalized on the upright image. LLM calls report unavailable instead of
     failing.
  * Voices and synthesis wait for the text-to-speech engine to start instead of failing when
     called at launch, and face detection finds faces it missed in ML Kit's accurate mode.
* iOS:
  * Bounding boxes and landmarks use a top-left origin on the upright image.
  * Speech sessions end on silence or an error, restore the audio session, and check the
     microphone permission.
  * File and base64 transcription work.
  * The package compiles at its declared iOS 15 minimum.
  * Face roll and yaw are real values when landmarks are requested, and an unknown voice is
     rejected.
  * Speech recognition and translation capabilities match what the device can do.
  * Vision requests and barcode detection work in the Simulator.
* macOS:
  * Speech recognition does not depend on the main run loop, so it works from a command-line
     program.
  * Live sessions end on silence or an error, return the true final result on stop, and release
     the microphone. A missing microphone or permission is a typed error.
  * Voices come from `AVSpeechSynthesizer` with real BCP-47 languages and defaults, and apply
     pitch.
  * Face landmarks, barcode formats, and image orientation follow the shared conventions.
  * LLM errors are classified from the typed FoundationModels cases, including in streams.
     Tool-call events reach the caller, and schema streams no longer emit corrupt partial JSON.
     Session, sampling, and tool options are applied or rejected, never dropped.
  * LLM and translation report unavailable when the Swift bridge could not be compiled, instead
     of failing to link.
  * Language model availability is read from the system (#1).
* Windows:
  * Speech recognition rejects file input instead of recording the microphone.
  * OCR returns one block for each line, with a box that covers every word.
  * Capabilities come from one runtime check.
* TypeScript:
  * Speech transcript listeners are removed when a start fails, and receive events for their own
     session only.
  * The Web Speech fallback always settles and keeps results received before stop.
  * Browser-only failures use the `DeviceAiError` shape.
  * Types and docs match what the backends accept.
* The published plugin crate could not build on a macOS host, because its build script read a
  file that the package leaves out.
* Errors from the iOS and Android plugins keep the native message, which can say more than
  the typed error (for example, which Gradle dependency enables an OCR script). In Rust such
  an error is the new `Error::Reported` variant, which wraps the typed error.
* Demo: the bundled QR sample has the quiet zone that decoders require, and the app fits
  phone screens.

### Removed

* The `private-cloud-compute` target, the `custom` tool type, tool `parameters`, the
  `multimodal` model flag, barcode `parsedData`, and the `PLUGIN_INVOKE_ERROR` and
  `INVALID_IMAGE_FORMAT` codes (see breaking changes).

## [0.3.0] - 2026-10-04

### Added

* FoundationModels structured JSON schema output (the `responseSchema` option) on macOS and iOS. Image prompts were announced here but never worked: images are only used by the `ocr` and `barcode` tools.
* Model targets (`system` on-device, plus a `private-cloud-compute` target that was never functional) with context overflow detection and typed recovery errors.
* Native perception tool calling for FoundationModels on macOS and iOS, routing tool calls and executing perception tools natively.
* On-device translation via Apple `TranslationSession` on macOS and iOS with pre-flight availability checks (`text_check_translation_availability`).
* Real-time streaming speech recognition via `SFSpeechRecognizer` with `AVAudioEngine` with automated silence detection and live transcript event streaming.
* Programmatic, typed error codes and details (`DeviceAiErrorCode`) across all modules without forcing raw platform UI strings on developers.
* End-to-end automated QA testing runner (`scripts/qa-runner.mjs`) and macOS TCC privacy Info.plist configuration for desktop tests.

### Changed

* Hardened release automation for signed and verified git tags with crates.io (registry token) and npm (Trusted Publishing) idempotency.
* Aligned Tauri permissions and ACL manifests for all new translation and perception capabilities.

## [0.2.0] - 2026-08-27

### Changed

* Android OCR: ML Kit script recognizers (Japanese, Chinese, Korean, Devanagari)
  are now `compileOnly`; host apps opt in per script. Latin remains always
  bundled. Previously Japanese was hardcoded as a required dependency.
* Replaced 8 `unwrap()` calls in macOS speech recognition callbacks with
  poison-recovery pattern to prevent host-application crashes

### Added

* `OcrScript` enum (Rust, TypeScript) for Android script model selection
* `OcrOptions.script` field + `with_script()` builder method
* README section documenting Android OCR opt-in with Gradle examples
* Unit tests for `OcrScript` serialization and `OcrOptions` script field

### Fixed

* Android and iOS mobile bridge compilation
* Android OCR client creation when optional script models are supplied by the host app
* iOS speech synthesis now flushes the previous utterance before speaking
* macOS live speech recognition silence handling, authorization, and error reporting
* Windows API usage for the current `windows` crate
