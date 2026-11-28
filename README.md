<div align="center">

# Tauri Plugin: Device AI APIs

**Speech, vision, translation, and a language model for Tauri apps,<br>
using the AI APIs built into iOS, Android, macOS, and Windows.**

[![crates.io](https://img.shields.io/crates/v/tauri-plugin-device-ai-apis?label=crates.io)](https://crates.io/crates/tauri-plugin-device-ai-apis)
[![npm](https://img.shields.io/npm/v/%40hypothesi%2Ftauri-plugin-device-ai-apis?label=npm)](https://www.npmjs.com/package/@hypothesi/tauri-plugin-device-ai-apis)
[![Test](https://github.com/hypothesi/tauri-plugin-device-ai-apis/actions/workflows/test.yml/badge.svg)](https://github.com/hypothesi/tauri-plugin-device-ai-apis/actions/workflows/test.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](https://github.com/hypothesi/tauri-plugin-device-ai-apis/blob/main/LICENSE)

[Features](#features) · [Quick start](#quick-start) · [Usage](#usage) ·
[Permissions](#permissions) · [Platform requirements](#platform-requirements)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/hypothesi/tauri-plugin-device-ai-apis/main/.github/assets/demo-dark.webp">
  <img src="https://raw.githubusercontent.com/hypothesi/tauri-plugin-device-ai-apis/main/.github/assets/demo-light.webp" alt="The demo app showing face detection: a portrait with the detected face outlined, next to the smile and eye probabilities the plugin returned" width="880">
</picture>

<sub>The <a href="https://github.com/hypothesi/tauri-plugin-device-ai-apis/tree/main/examples/tauri-app">demo app</a> running face detection on macOS.</sub>

</div>

## Features

A Tauri v2 plugin for the AI APIs built into the operating system, plus a reusable
`device-ai` Rust crate for direct desktop use.

* **Speech:** speech recognition from the microphone or an audio file, live transcripts,
  and text-to-speech
* **Vision:** OCR, barcode detection, face detection, and image classification
* **Text:** language identification and translation
* **Language model (LLM):** generation, streaming, chat sessions, structured output, and
  built-in tools, on the device
* **One API:** the same TypeScript functions and the same error shape on every platform.
  `getCapabilities()` reports what the current device supports

### Platform support

| Feature                              | iOS | Android | macOS | Windows |
| ------------------------------------ | --- | ------- | ----- | ------- |
| Speech recognition (microphone)      | ✅  | ✅      | ✅    | ✅\*    |
| Speech recognition (audio file)      | ✅  | ❌      | ✅    | ❌      |
| Streaming recognition (live text)    | ✅  | ❌      | ✅    | ❌      |
| Text-to-speech                       | ✅  | ✅      | ✅    | ✅†     |
| Text recognition (OCR)               | ✅  | ✅      | ✅    | ✅      |
| Barcode and QR detection             | ✅  | ✅      | ✅    | ❌      |
| Face detection                       | ✅  | ✅      | ✅    | ❌      |
| Image classification                 | ✅  | ✅      | ✅    | ❌      |
| Language identification              | ✅  | ✅      | ✅    | ❌      |
| Translation                          | ✅‡ | ❌      | ✅‡   | ❌      |
| Language model (LLM)                 | ✅‡ | ❌      | ✅‡   | ❌      |

✅ Implemented | ❌ Not available

**\* Windows speech recognition** uses Microsoft's online service, so audio leaves the
device. It needs microphone access and the "Online speech recognition" privacy setting.
Windows rejects `audioSource` values other than `"microphone"`.

**† Windows text-to-speech** synthesizes the audio but does not play it. This is a known
limitation.

**‡ Translation and the LLM** need macOS 26 or iOS 26 or later.

* The LLM also needs Apple Intelligence enabled on the device with its model downloaded.
* Translation needs the language models for the language pair installed.
* Call `llm.checkAvailability()` or `text.checkTranslationAvailability()` before you use
  them. The `languageModel` and `translation` fields from `getCapabilities()` report the
  same availability.
* The LLM on Windows (Phi Silica) is not accessible from Rust yet.

### When a feature is not available

* `getCapabilities()` reports it with `available: false`.
* Calls reject with a `DeviceAiError`: `FEATURE_NOT_AVAILABLE`, or `LLM_NOT_AVAILABLE` for
  the LLM.
* `llm.checkAvailability()` and `text.checkTranslationAvailability()` do not reject. They
  return `available: false` and `status: "unsupported"`.

### Browsers and Linux

* **Browser:** the plugin falls back to the Web Speech API and `BarcodeDetector` where the
  browser has them. Every other API rejects with `FEATURE_NOT_AVAILABLE`.
* **Linux:** not supported, because it has no unified set of native AI APIs. Contributions
  are welcome.

## Quick start

**1. Install** the Rust crate from
[crates.io](https://crates.io/crates/tauri-plugin-device-ai-apis) and the JavaScript
package from [npm](https://www.npmjs.com/package/@hypothesi/tauri-plugin-device-ai-apis).
The package needs `@tauri-apps/api` v2 as a peer dependency.

```bash
cargo add tauri-plugin-device-ai-apis
npm install --save-exact @hypothesi/tauri-plugin-device-ai-apis @tauri-apps/api
```

**2. Register** the plugin in your `lib.rs`:

```rust
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_device_ai_apis::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

**3. Grant permissions** in your app's capability file. The `default` set covers
capability detection and text-to-speech. See [Permissions](#permissions) for the rest.

```json
{
  "permissions": ["core:default", "device-ai-apis:default"]
}
```

**4. Call an API:**

```typescript
import { getCapabilities, speech } from "@hypothesi/tauri-plugin-device-ai-apis";

const capabilities = await getCapabilities();

if (capabilities.speechSynthesis.available) {
  await speech.synthesize("Hello from the device.");
}
```

**5. Add the [platform requirements](#platform-requirements)** for the targets you ship.
On macOS, the app must be able to find the Swift runtime (see [Linking the Swift runtime
on macOS](#linking-the-swift-runtime-on-macos)).

## Cargo features

The `device-ai` crate and the plugin crate have the same five features. All are on by
default.

| Feature       | Covers                                                       |
| ------------- | ------------------------------------------------------------ |
| `speech`      | Speech recognition and text-to-speech                        |
| `vision`      | OCR, barcodes, faces, image classification                   |
| `text`        | Language identification                                      |
| `translation` | Translation                                                  |
| `llm`         | Language model                                               |

```toml
[dependencies]
tauri-plugin-device-ai-apis = { version = "0.4", default-features = false, features = ["speech", "vision"] }
```

A disabled feature removes its code from desktop builds. The iOS and Android plugins
always contain every feature.

* **In the plugin,** the commands and permissions stay the same. A command for a disabled
  feature rejects with `FEATURE_NOT_AVAILABLE` (`LLM_NOT_AVAILABLE` for the language
  model). The two availability checks and `getCapabilities()` report the feature as
  unavailable.
* **In the `device-ai` crate,** the matching accessor, such as `DeviceAi::speech()`, is
  not compiled.

## Rust library

Use the `device-ai` crate for direct Rust access on desktop, without Tauri. It has
backends for macOS and Windows only. On iOS and Android, use the Tauri plugin. The
[crate README](https://github.com/hypothesi/tauri-plugin-device-ai-apis/blob/main/crates/device-ai/README.md)
has the details.

```toml
[dependencies]
device-ai = "0.4"
```

```rust
use device_ai::{DeviceAi, ImageSource, OcrOptions};

fn main() -> device_ai::Result<()> {
    let ai = DeviceAi::new();
    let capabilities = ai.capabilities();

    println!("speech recognition: {}", capabilities.speech_recognition.available);

    let ocr = ai.vision().recognize_text(
        ImageSource::from_path("receipt.png"),
        OcrOptions::new(),
    )?;

    println!("{}", ocr.text);
    Ok(())
}
```

## Usage

Every API lives in a namespace exported from `@hypothesi/tauri-plugin-device-ai-apis`:
`speech`, `vision`, `text`, and `llm`. `getCapabilities()` and `isFeatureAvailable()` are
top-level exports.

### Capability detection

```typescript
import { getCapabilities, isFeatureAvailable } from "@hypothesi/tauri-plugin-device-ai-apis";

const capabilities = await getCapabilities();
if (capabilities.speechRecognition.available) {
  console.log("On device:", capabilities.speechRecognition.onDevice);
}

// Resolves to false instead of throwing when the check itself fails
const canTranslate = await isFeatureAvailable("translation");
```

On iOS and Android, the capabilities come from a runtime check of the device, so they can
differ between devices and OS versions. `getCapabilities()` throws a `DeviceAiError` if
the native check fails.

### Speech recognition

```typescript
import { speech } from "@hypothesi/tauri-plugin-device-ai-apis";

// One-shot recognition from the microphone
const result = await speech.recognize({ language: "en-US" });
console.log("Recognized:", result.text);
console.log("Confidence:", result.confidence); // undefined when the recognizer gives no score

// Transcribe an audio file (macOS and iOS)
const fromFile = await speech.recognize({ audioSource: { filePath: "/path/to/audio.wav" } });
```

`audioSource` is `"microphone"`, `{ filePath }`, `{ base64 }`, or `{ bytes }`. File and
base64 transcription work on macOS and iOS. Android and Windows reject any source other
than the microphone with `FEATURE_NOT_AVAILABLE`.

#### Streaming recognition with live transcripts

`startRecognition` listens to the microphone and calls `onTranscript` with partial and
final transcripts for that session only. It works on macOS, iOS, and in browsers with the
Web Speech API. Android and Windows reject it with `FEATURE_NOT_AVAILABLE`.

```typescript
const sessionId = await speech.startRecognition(
  { language: "en-US", interimResults: true },
  (event) => {
    console.log(event.isFinal ? "final:" : "partial:", event.text);
    if (event.sessionEnded) {
      // The session ended by itself (or was stopped). Collect the result or error.
      speech.stopRecognition(event.sessionId).then(
        (result) => console.log("result:", result.text),
        (error) => console.log("ended with:", error.code),
      );
    }
  },
);

// Or stop it yourself: stops listening and returns the final result
const final = await speech.stopRecognition(sessionId);
console.log(final.text);
```

A session ends by itself in any of these cases:

* On silence.
* When nobody speaks (`NO_SPEECH_DETECTED` after 8 s on macOS and iOS).
* On an error.
* On macOS and iOS, 30 s after it started, even with `continuous`.

How to tell that a session is over:

* The session's last event, and only that one, has `sessionEnded: true`. When no
  transcript is left to send, it has empty `text` and `isFinal: true`.
* `isFinal` alone does not mean the session is over, because a continuous session sends a
  final transcript per utterance.
* `stopRecognition` returns how a session ended, whether you stop it or it ended by
  itself.

To receive the events of every session, use `speech.onSpeechTranscript(listener)`, which
returns a function that removes the listener.

### Text-to-speech

```typescript
import { speech } from "@hypothesi/tauri-plugin-device-ai-apis";

await speech.synthesize("Hello, world!", { rate: 1.0, pitch: 1.0, volume: 1.0 });

const voices = await speech.getVoices();
await speech.synthesize("Hello!", { voice: voices[0].id });
```

`synthesize` resolves when speech finishes. On macOS, voice ids are
`AVSpeechSynthesisVoice` identifiers and `language` is a BCP-47 tag.

### Text recognition (OCR)

```typescript
import { vision } from "@hypothesi/tauri-plugin-device-ai-apis";

const result = await vision.recognizeText({ base64: imageData }, { languages: ["en-US"] });
console.log("Extracted text:", result.text);

for (const block of result.blocks) {
  console.log("Block:", block.text, "at", block.boundingBox);
}
```

An image is `{ base64 }`, `{ bytes }`, or `{ filePath }`. `languages` applies on iOS, macOS,
and Windows. On Android, use `script` (see [Android OCR script
models](#android-ocr-script-models)).

### Barcode detection

```typescript
const barcodes = await vision.detectBarcodes({ base64: imageData }, { formats: ["qr_code"] });
for (const barcode of barcodes) {
  console.log(`${barcode.format}: ${barcode.rawValue}`);
}
```

Omit `formats` to detect every format. A symbology without a name in `BarcodeFormat` has
the format `unknown`.

### Face detection

```typescript
const faces = await vision.detectFaces(
  { base64: imageData },
  { detectLandmarks: true, classifyAttributes: true },
);

for (const face of faces) {
  console.log("Face at:", face.boundingBox, "roll:", face.rollAngle, "yaw:", face.yawAngle);
  if (face.landmarks) {
    console.log("Left eye:", face.landmarks.leftEye);
  }
  if (face.attributes) {
    console.log("Smiling:", face.attributes.smilingProbability);
  }
}
```

### Image classification

```typescript
const classifications = await vision.classifyImage(
  { base64: imageData },
  { maxResults: 5, minConfidence: 0.5 },
);

for (const classification of classifications) {
  console.log(`${classification.identifier}: ${classification.confidence}`);
}
```

### Result conventions

* Bounding boxes and points are normalized to 0..1 and relative to the whole image. The
  origin is the top-left corner. The image is treated as upright, so EXIF orientation is
  applied first.
* Face `rollAngle` and `yawAngle` are in degrees.
* Speech `confidence` is optional. It is absent when the recognizer gives no score.

### Language identification

```typescript
import { text } from "@hypothesi/tauri-plugin-device-ai-apis";

const result = await text.identifyLanguage("Bonjour, comment allez-vous?");
console.log("Language:", result.language); // "fr"
console.log("Confidence:", result.confidence);
```

### Translation

Translation works on macOS 26+ and iOS 26+ with Apple's Translation framework. Check the
language pair first. The status is `installed`, `supported` (the language model must be
downloaded first), or `unsupported`.

```typescript
const availability = await text.checkTranslationAvailability("en", "es");

if (availability.status === "installed") {
  const result = await text.translate("Hello, world!", "en", "es");
  console.log(result.translatedText);
}
```

Without the installed models, `translate` rejects with `MODEL_NOT_INSTALLED`. The error
`details` hold `sourceLanguage` and `targetLanguage`.

### Language model (LLM)

The LLM uses Apple FoundationModels on macOS 26+ and iOS 26+ with Apple Intelligence.
On other platforms, `checkAvailability()` returns `available: false` and every other call
rejects with `LLM_NOT_AVAILABLE`.

```typescript
import { llm } from "@hypothesi/tauri-plugin-device-ai-apis";

const status = await llm.checkAvailability();
if (!status.available) {
  console.log("LLM not available:", status.reason);
}
```

#### Generate

```typescript
const result = await llm.generate({
  prompt: "Explain quantum computing in one paragraph.",
  temperature: 0.7,
  maxTokens: 256,
});
console.log(result.content);
```

#### Stream

Events are `delta`, `toolCall`, `done`, and `error`.

```typescript
let streamed = "";
await llm.generateStream({ prompt: "Write a short poem about the sea." }, (event) => {
  if (event.type === "delta") streamed += event.content;
  if (event.type === "toolCall") console.log("Tool:", event.toolCall.name, event.toolCall.arguments);
  if (event.type === "done") console.log(streamed || event.content, event.finishReason);
});
```

#### Chat sessions

A session keeps the conversation between messages. Streaming is an option.

```typescript
const sessionId = await llm.createSession({ systemPrompt: "You are a helpful assistant." });
const reply = await llm.sessionSend(sessionId, "What is 2+2?");
console.log(reply.content);
await llm.sessionSendStream(sessionId, "And times 3?", (event) => {
  if (event.type === "delta") console.log(event.content);
});
await llm.destroySession(sessionId);
```

#### Summarize and rewrite

```typescript
const summary = await llm.summarize({ text: "Long article text here..." });
console.log(summary.summary);

const rewritten = await llm.rewrite({ text: "hey wanna grab lunch tmrw?", tone: "formal" });
console.log(rewritten.rewrittenText);
```

#### Structured output

`generateStructured` constrains the output to a JSON schema and parses the result. On
Apple FoundationModels it uses a native `GenerationSchema`. The same schema is available
as the `responseSchema` option of `generate`.

```typescript
interface Recipe {
  title: string;
  ingredients: string[];
}

const recipe = await llm.generateStructured<Recipe>(
  "Provide a simple recipe for chocolate chip cookies.",
  {
    type: "object",
    properties: {
      title: { type: "string" },
      ingredients: { type: "array", items: { type: "string" } },
    },
    required: ["title", "ingredients"],
  },
);
console.log(recipe.title, recipe.ingredients);
```

#### Tools

The model can call these built-in tools. Any other tool type is rejected with
`INVALID_ARGUMENTS`.

* `ocr`
* `barcode`
* `identify_language`
* `current_datetime`
* `read_clipboard`
* `device_info`

The model cannot take an image as prompt input. `images` is only input for the `ocr` and
`barcode` tools, so those two tools are offered to the model only when `images` is set.

```typescript
const receipt = await llm.generate({
  prompt: "Extract the merchant name, date, and total from the receipt.",
  images: [{ base64: "<base64-receipt-image>" }],
  tools: [{ type: "ocr" }, { type: "identify_language" }],
  toolChoice: "auto",
});
console.log(receipt.content, receipt.toolCalls);

// Tools that need no image
const clipboard = await llm.generate({
  prompt: "Read my clipboard, identify its language, and summarize what I copied.",
  tools: [{ type: "read_clipboard" }, { type: "identify_language" }, { type: "current_datetime" }],
  toolChoice: "auto",
});
console.log(clipboard.content);
```

#### Model info, targets, and use cases

```typescript
const info = await llm.getModelInfo();
console.log(info.name, info.contextWindow, info.capabilities.structuredOutput);

// The system model and the content-tagging model, with their context windows
const targets = await llm.listModelTargets();

const tagged = await llm.generate({
  prompt: "Classify the topics in this paragraph: ...",
  useCase: "contentTagging",
  modelTarget: "content-tagging",
});
console.log(tagged.content);
```

`getModelInfo()` throws when no model is available. `listModelTargets()` reads the
`availableTargets` of the model info, so it needs the `allow-llm-get-model-info`
permission.

## Error handling

Every failure is a `DeviceAiError` with a `code`, a `message`, and optional `details`.
The shape is the same on every platform, including iOS and Android, and for failures from
the browser fallbacks.

`DeviceAiError` is an interface, so check it with the helpers and do not use `instanceof`:

```typescript
import {
  speech,
  isFeatureNotAvailable,
  isPermissionError,
  normalizeDeviceAiError,
} from "@hypothesi/tauri-plugin-device-ai-apis";

try {
  await speech.recognize();
} catch (error) {
  if (isFeatureNotAvailable(error)) {
    console.log("Speech recognition is not available on this device");
  } else if (isPermissionError(error)) {
    console.log("Microphone or speech permission is missing");
  } else {
    const { code, message, details } = normalizeDeviceAiError(error);
    console.error(code, message, details);
  }
}
```

### Helpers

Each of these accepts any thrown value:

| Helper                     | True for                                     |
| -------------------------- | -------------------------------------------- |
| `isFeatureNotAvailable`    | `FEATURE_NOT_AVAILABLE`                      |
| `isPermissionError`        | `PERMISSION_REQUIRED` or `PERMISSION_DENIED` |
| `isModelNotInstalled`      | `MODEL_NOT_INSTALLED`                        |
| `isLanguageNotSupported`   | `LANGUAGE_NOT_SUPPORTED`                     |
| `isNoSpeechDetected`       | `NO_SPEECH_DETECTED`                         |
| `isLlmContextExceeded`     | `LLM_CONTEXT_EXCEEDED`                       |
| `isLlmToolExecutionFailed` | `LLM_TOOL_EXECUTION_FAILED`                  |

Two more work on the error itself:

* `isDeviceAiError` is true only for objects with a string `code` and `message`.
* `normalizeDeviceAiError` converts any thrown value into a `DeviceAiError`. It parses a
  JSON error string and gives anything else the code `UNKNOWN`.

### Error codes

| Code                                                                   | Meaning                                         |
| ---------------------------------------------------------------------- | ----------------------------------------------- |
| `FEATURE_NOT_AVAILABLE`                                                | Not supported on this platform or OS version    |
| `PERMISSION_REQUIRED`, `PERMISSION_DENIED`                             | Permission not granted, or not askable          |
| `SPEECH_RECOGNITION_FAILED`, `SPEECH_SYNTHESIS_FAILED`                 | The speech engine failed                        |
| `LANGUAGE_NOT_SUPPORTED`, `NO_SPEECH_DETECTED`                         | Unsupported language, or silence                |
| `INVALID_SESSION_ID`                                                   | Unknown or stopped speech session               |
| `IMAGE_PROCESSING_FAILED`, `INVALID_IMAGE_DATA`                        | The image could not be read or processed        |
| `INVALID_ARGUMENTS`                                                    | An option value is not accepted                 |
| `TEXT_PROCESSING_FAILED`, `TRANSLATION_FAILED`, `MODEL_NOT_INSTALLED`  | Text or translation failure, or missing models  |
| `LLM_NOT_AVAILABLE`, `LLM_GENERATION_FAILED`, `LLM_SESSION_NOT_FOUND`  | LLM unavailable, failed, or unknown session     |
| `LLM_CONTENT_FILTERED`, `LLM_CONTEXT_EXCEEDED`                         | Safety filter, or the context window is full    |
| `LLM_TOOL_EXECUTION_FAILED`                                            | A built-in tool failed                          |
| `PLATFORM_ERROR`, `IO_ERROR`                                           | Other native or file failures                   |
| `UNKNOWN`                                                              | Created by `normalizeDeviceAiError` only        |

## Permissions

Add permissions in your app's capability file (for example
`src-tauri/capabilities/default.json`). The `default` set holds `allow-get-capabilities`,
`allow-speech-synthesize`, and `allow-speech-get-voices`.

Grant everything:

```json
{
  "permissions": ["core:default", "device-ai-apis:all"]
}
```

Or grant sets:

```json
{
  "permissions": [
    "core:default",
    "device-ai-apis:allow-get-capabilities",
    "device-ai-apis:speech-recognition",
    "device-ai-apis:speech-synthesis",
    "device-ai-apis:vision-all",
    "device-ai-apis:text-all"
  ]
}
```

The sets are `default`, `all`, `speech-all`, `speech-recognition`, `speech-synthesis`,
`vision-all`, `text-all`, and `llm-all`.

Each command also has an `allow-` and a `deny-` permission. The generated descriptions
are in `permissions/autogenerated/reference.md`.

<details>
<summary>The <code>allow-</code> permission for each command</summary>

| Permission                                  | Command                                    |
| ------------------------------------------- | ------------------------------------------ |
| `allow-get-capabilities`                    | `getCapabilities`                          |
| `allow-speech-recognize`                    | `speech.recognize`                         |
| `allow-speech-recognize-start`              | `speech.startRecognition`                  |
| `allow-speech-recognize-stop`               | `speech.stopRecognition`                   |
| `allow-speech-synthesize`                   | `speech.synthesize`                        |
| `allow-speech-get-voices`                   | `speech.getVoices`                         |
| `allow-vision-recognize-text`               | `vision.recognizeText`                     |
| `allow-vision-detect-barcodes`              | `vision.detectBarcodes`                    |
| `allow-vision-detect-faces`                 | `vision.detectFaces`                       |
| `allow-vision-classify-image`               | `vision.classifyImage`                     |
| `allow-text-identify-language`              | `text.identifyLanguage`                    |
| `allow-text-check-translation-availability` | `text.checkTranslationAvailability`        |
| `allow-text-translate`                      | `text.translate`                           |
| `allow-llm-check-availability`              | `llm.checkAvailability`                    |
| `allow-llm-get-model-info`                  | `llm.getModelInfo`, `llm.listModelTargets` |
| `allow-llm-generate`                        | `llm.generate`, `llm.generateStructured`   |
| `allow-llm-generate-stream`                 | `llm.generateStream`                       |
| `allow-llm-create-session`                  | `llm.createSession`                        |
| `allow-llm-session-send`                    | `llm.sessionSend`                          |
| `allow-llm-session-send-stream`             | `llm.sessionSendStream`                    |
| `allow-llm-destroy-session`                 | `llm.destroySession`                       |
| `allow-llm-summarize`                       | `llm.summarize`                            |
| `allow-llm-rewrite`                         | `llm.rewrite`                              |

</details>

## Platform requirements

### macOS

* The LLM and translation need macOS 26 (see [macOS 26 runtime
  requirement](#macos-26-runtime-requirement)).
* Add the Swift runtime rpath (see [Linking the Swift runtime on
  macOS](#linking-the-swift-runtime-on-macos)).
* The app's `Info.plist` must contain `NSSpeechRecognitionUsageDescription` and
  `NSMicrophoneUsageDescription`. macOS terminates a process that asks for these
  permissions without the keys, so without them the crate returns `PERMISSION_REQUIRED`
  and does not ask. Add `NSCameraUsageDescription` if your app takes photos.

#### macOS 26 runtime requirement

A binary built with the LLM and translation requires macOS 26 or later to launch, even if
it never calls an LLM or translation API.

* **Why:** the Swift bridge for the LLM and translation is compiled with the macOS 26
  SDK. That sets a macOS 26 deployment target and links FoundationModels and Translation
  strongly. Runtime capability checks cannot prevent the loader (`dyld`) failure on an
  older macOS.
* **What to do:** set your app's minimum macOS version to 26.0 when you ship that build
  (`bundle.macOS.minimumSystemVersion` in `tauri.conf.json`).
* **Without a macOS 26 SDK:** if the bridge cannot be compiled, the build still succeeds.
  The LLM and translation then report unavailable on every call. Set
  `DEVICE_AI_REQUIRE_SWIFT_BRIDGE=1` to turn that case into a build error.

To build without the requirement, turn off the `llm` and `translation` Cargo features
(see [Cargo features](#cargo-features)).

* Such a build compiles no Swift and does not link FoundationModels, Translation, or the
  Swift runtime.
* Its binary declares macOS 11 as its minimum version.
* It has not been run on a macOS version older than 26, so test it on your oldest
  supported version before you ship it.

#### Linking the Swift runtime on macOS

On macOS, a final binary that uses the plugin or the `device-ai` crate must find the
Swift runtime. Either add `/usr/lib/swift` to the binary's rpath, or set a deployment
target of macOS 12 or newer.

Cargo does not pass link arguments from a library to the final binary, so the app's own
`build.rs` must add the rpath:

```rust
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
}
```

See `examples/tauri-app/src-tauri/build.rs` for a complete example.

### iOS

* iOS 15.0 or later. Translation and the LLM need iOS 26.
* Add to `Info.plist`:

  ```xml
  <key>NSSpeechRecognitionUsageDescription</key>
  <string>Speech recognition is used for voice commands</string>
  <key>NSMicrophoneUsageDescription</key>
  <string>Microphone access is needed for speech recognition</string>
  ```

* An app that lets users take a photo for the vision APIs also needs
  `NSCameraUsageDescription`.

### Android

* Android API 21 or later.
* The plugin's `AndroidManifest.xml` declares `RECORD_AUDIO`, `INTERNET`, and `<queries>`
  entries for the speech recognition and text-to-speech services. Android 11 and later
  hide those services without the entries.
* The plugin requests `RECORD_AUDIO` at runtime through Tauri and resumes recognition when
  the user grants it.

#### Android OCR script models

On Android, OCR uses ML Kit, which ships a separate recognizer model for each script.
Latin is bundled. To enable another script, add its dependency to your app's
`build.gradle.kts`:

```kotlin
// Japanese (kanji, hiragana, katakana)
implementation("com.google.mlkit:text-recognition-japanese:16.0.1")

// Chinese
implementation("com.google.mlkit:text-recognition-chinese:16.0.1")

// Korean
implementation("com.google.mlkit:text-recognition-korean:16.0.1")

// Devanagari
implementation("com.google.mlkit:text-recognition-devanagari:16.0.1")
```

Then pass the script name when you call OCR:

```typescript
import { vision } from "@hypothesi/tauri-plugin-device-ai-apis";

const result = await vision.recognizeText({ base64: imageData }, { script: "japanese" });
```

If the script dependency is not declared, the call rejects with `FEATURE_NOT_AVAILABLE`
and names the Gradle artifact to add.

The plugin's own ML Kit dependencies use the first releases whose native libraries are
aligned to 16 KB pages.

### Windows

* Speech recognition needs microphone access and the "Online speech recognition" privacy
  setting.

## Architecture

The repository has two Rust entry points:

* `tauri-plugin-device-ai-apis`: Tauri plugin wiring, permissions, commands, and the
  mobile bridge
* `crates/device-ai`: Tauri-independent Rust library with the desktop backends for macOS
  and Windows

On desktop, plugin commands call `device-ai`. On iOS and Android, commands go to the Swift
(`ios/`) and Kotlin (`android/`) bridges.

### Native backends

* **iOS and macOS:** Speech (`SFSpeechRecognizer` with `AVAudioEngine`), `AVSpeechSynthesizer`,
  Vision, NaturalLanguage, and on macOS 26 and iOS 26 FoundationModels and Translation
* **Android:** `SpeechRecognizer`, `TextToSpeech`, ML Kit
* **Windows:** `Windows.Media.SpeechRecognition`, `Windows.Media.SpeechSynthesis`,
  `Windows.Media.Ocr`

### What leaves the device

Not everything runs on the device:

* Windows speech recognition uses Microsoft's online service.
* Android speech recognition and the browser Web Speech fallback can use a network
  service, depending on the device and browser.
* Apple speech recognition may send audio to Apple when the language has no on-device
  model. `getCapabilities().speechRecognition.onDevice` reports the current state.

## Development

The repository pins Rust 1.89.0 in `rust-toolchain.toml`. Run `npm run standards` to check
Rust formatting, Clippy, and JavaScript linting.

### Demo app

`examples/tauri-app` is "Device AI Demo", the app in the screenshot above. It calls every
plugin API from a small UI and runs an in-app test suite. See its README.

```bash
npm run build
cd examples/tauri-app
npm run tauri dev
```

### QA runner

`npm run qa` runs `scripts/qa-runner.mjs`. It drives a running demo build, opens every
tab, saves a screenshot of each, runs the in-app tests, and exits with a non-zero code if
anything fails.

* Start the app with the automation bridge first (`npm run tauri:dev:automation` in
  `examples/tauri-app`).
* The bridge is an opt-in feature of debug builds only, bound to localhost. A release
  build with the feature fails to compile.
* `--out <dir>` (or `QA_OUTPUT_DIR`) sets the screenshot directory.
* `--url <url>` (or `QA_BRIDGE_URL`) sets the bridge address, which defaults to
  `ws://127.0.0.1:9223`.

### Example CLI for the Rust crate

`crates/device-ai/examples/device-ai.rs` calls the desktop crate directly:

```bash
cargo run -p device-ai --example device-ai -- capabilities
cargo run -p device-ai --example device-ai -- vision-ocr ./path/to/image.png
cargo run -p device-ai --example device-ai -- llm-generate "Explain OCR in one paragraph."
```

Run the CLI with no arguments, or with `help`, to see the usage text. Unsupported features
return a structured error. `speech-stream` listens to the microphone and prints live
transcripts until you press Enter or the speaker pauses.

<details>
<summary>Every CLI command</summary>

```bash
cargo run -p device-ai --example device-ai -- capabilities
cargo run -p device-ai --example device-ai -- speech-voices
cargo run -p device-ai --example device-ai -- speech-speak "Hello" --rate 1.2 --pitch 1.0 --volume 0.8 --voice <voice-id>
cargo run -p device-ai --example device-ai -- speech-recognize ./path/to/audio.wav
cargo run -p device-ai --example device-ai -- speech-stream
cargo run -p device-ai --example device-ai -- vision-ocr ./path/to/image.png
cargo run -p device-ai --example device-ai -- vision-barcodes ./path/to/image.png qr_code ean_13
cargo run -p device-ai --example device-ai -- vision-faces ./path/to/image.png --landmarks --attributes
cargo run -p device-ai --example device-ai -- vision-classify ./path/to/image.png
cargo run -p device-ai --example device-ai -- text-language "Bonjour tout le monde"
cargo run -p device-ai --example device-ai -- text-translate en es "hello world"
cargo run -p device-ai --example device-ai -- llm-availability
cargo run -p device-ai --example device-ai -- llm-model-info
cargo run -p device-ai --example device-ai -- llm-generate "Explain OCR in one paragraph."
cargo run -p device-ai --example device-ai -- llm-stream "Write a haiku about Rust."
cargo run -p device-ai --example device-ai -- llm-session "What is 2 + 2?"
cargo run -p device-ai --example device-ai -- llm-session-stream "Describe this platform."
cargo run -p device-ai --example device-ai -- llm-summarize "Long text to summarize..."
cargo run -p device-ai --example device-ai -- llm-rewrite formal "hey wanna meet tomorrow?"
```

</details>

## License

MIT
