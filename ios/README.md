# iOS bridge

This directory contains the Swift side of the Tauri mobile plugin. The root
`tauri-plugin-device-ai-apis` crate calls it through `src/mobile.rs`.

* `Sources/DeviceAiPlugin.swift` implements every command on iOS 15 and later
* `Tests/PluginTests` holds unit tests for the pure result-mapping functions

## Features

| Feature | Framework | Minimum iOS |
| --- | --- | --- |
| Speech recognition (one-shot and streaming) | Speech | 15 |
| Speech synthesis | AVFoundation | 15 |
| Text recognition, barcodes, faces, image classification | Vision, Core Image | 15 |
| Language identification | NaturalLanguage | 15 |
| Translation | Translation | 26 |
| Language model | FoundationModels | 26, on Apple Intelligence devices |

`getCapabilities` reports what the device supports at runtime.

## Behavior

* Errors reject with a Rust error code (for example `PERMISSION_DENIED`). When an error
  has details, the message is a JSON object `{"message": ..., "details": {...}}`, which
  the Rust bridge parses
* Bounding boxes and points are normalized to 0..1, with the origin at the top left of the
  upright image. EXIF orientation is applied. Face angles are in degrees
* Face attributes come from Core Image, which reports yes/no flags, so each probability is
  0 or 1
* Barcode formats that the plugin does not name are reported as `unknown`. An EAN-13 code
  that starts with 0 is reported as `upc_a`
* `speechSynthesize` rejects an unknown `voice` id with `INVALID_ARGUMENTS`
* Speech recognition asks for speech recognition and microphone permission, records from
  one microphone session at a time, and restores the previous audio session afterwards.
  `speechRecognize` also accepts an audio file, base64 audio, or bytes
* Streaming speech recognition sends transcripts to the `onTranscript` channel. Partial
  transcripts are sent only when `interimResults` is true. A session ends by itself after
  silence, at the 30-second cap, or on an error, using the limits in
  `crates/device-ai/src/speech_live_ctrl.rs`. With `continuous`, it keeps listening for
  further utterances until no speech is heard. The last event of every session has
  `sessionEnded: true` (with empty `text` when nothing new was recognized), and
  `speechRecognizeStop` returns the session's result or error
* `llmGenerateStream` and `llmSessionSendStream` send `LlmStreamEvent` objects to the
  `onEvent` channel. The model does not accept images; only the `ocr` and `barcode` tools
  read them. An unknown model target or tool type is rejected with `INVALID_ARGUMENTS`.
  Token usage is reported on iOS 26.4 and later

## Build and test

`Package.swift` depends on `../.tauri/tauri-api`, which a Tauri iOS build of the example
app generates.

```bash
xcodebuild -scheme tauri-plugin-device-ai-apis -destination 'generic/platform=iOS Simulator' build
xcodebuild -scheme tauri-plugin-device-ai-apis -destination 'platform=iOS Simulator,name=iPhone 17e' test
```
