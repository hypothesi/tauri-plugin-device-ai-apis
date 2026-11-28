# device-ai

`device-ai` is a Rust crate for calling the AI APIs built into macOS and Windows. Use it
in a desktop Rust application when you need OCR, speech, image analysis, language
identification, translation, or local language-model APIs.

The operating system and device decide what is available. Check capabilities before
showing a feature or calling its API.

## Platform support

| Feature     | macOS                              | Windows                           |
| ----------- | ---------------------------------- | --------------------------------- |
| Speech      | ✅ (microphone, files, live)       | Microphone recognition, synthesis |
| Vision      | ✅                                 | OCR only                          |
| Text        | ✅ (language identification)       | -                                 |
| Translation | ✅ (macOS 26+)                     | -                                 |
| LLM         | ✅ (macOS 26+, Apple Intelligence) | -                                 |

* **macOS:** every feature. The language model needs macOS 26 with Apple Intelligence
  enabled and its model downloaded. Translation needs macOS 26 and the installed language
  models for the language pair.
* **Windows:** speech recognition from the microphone, speech synthesis, and OCR.
  Recognition uses Microsoft's online service, so it needs microphone access and the
  "Online speech recognition" privacy setting. A file, base64, or bytes `AudioSource`
  returns `Error::FeatureNotAvailable`. Synthesis produces audio but does not play it yet.
  The language model is a stub.
* **Other targets, including iOS and Android:** this crate has no backend. Mobile apps use
  the Tauri plugin, which has its own Swift and Kotlin bridges.

Unsupported calls behave in one of three ways:

* Most APIs return `Error::FeatureNotAvailable`.
* LLM calls return `Error::LlmNotAvailable`.
* `llm().check_availability()` and `text().check_translation_availability()` return `Ok`
  with `available: false` and an `unsupported` status.

`capabilities()` reports every feature unavailable on targets without a backend.

## Cargo features

All features are on by default. A disabled feature removes its code, and its APIs return
`Error::FeatureNotAvailable`.

| Feature       | Covers                                                       |
| ------------- | ------------------------------------------------------------ |
| `speech`      | Speech recognition and speech synthesis                      |
| `vision`      | OCR, barcode detection, face detection, image classification |
| `text`        | Language identification                                      |
| `translation` | Translation                                                  |
| `llm`         | On-device language model                                     |

```toml
[dependencies]
device-ai = { version = "0.3", default-features = false, features = ["speech", "vision"] }
```

## Requirements on macOS

* Xcode Command Line Tools (`xcode-select --install`).
* The build compiles a Swift bridge for the language model and translation with the macOS
  26 SDK. The bridge sets a macOS 26 deployment target and links FoundationModels
  strongly, so a binary built with it requires macOS 26 or later to launch. Capability
  checks cannot prevent the `dyld` failure on an older macOS.
* If the bridge cannot be compiled (for example, there is no macOS 26 SDK), the build
  still succeeds. The language model and translation then report unavailable. Set
  `DEVICE_AI_REQUIRE_SWIFT_BRIDGE=1` to make that a build error.
* A binary that depends on this crate must add `/usr/lib/swift` to its rpath, or set a
  deployment target of macOS 12 or newer. Cargo does not pass link arguments from a
  library to the final binary. Add the rpath in your application's `build.rs`:

  ```rust
  fn main() {
      println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
  }
  ```

* An application that uses speech recognition needs `NSSpeechRecognitionUsageDescription`
  in its `Info.plist`, and `NSMicrophoneUsageDescription` to use the microphone. macOS
  terminates a process that asks for these permissions without the keys, so without them
  the crate returns `Error::PermissionRequired` and does not ask.

* A build without the `llm` and `translation` features compiles no Swift and does not
  link FoundationModels, Translation, or the Swift runtime, and its binary declares
  macOS 11 as its minimum version. It has not been run on a macOS version older than 26,
  so test it on your oldest supported version before you ship it.

## Quick start

Add `device-ai` to your `Cargo.toml`:

```toml
[dependencies]
device-ai = "0.3.0"
```

Create one `DeviceAi` value, inspect the capability you need, then make the call. This
keeps platform-specific decisions in one place.

```rust
use device_ai::{DeviceAi, ImageSource, OcrOptions};

fn main() -> device_ai::Result<()> {
    let ai = DeviceAi::new();

    if !ai.capabilities().text_recognition.available {
        eprintln!("OCR is unavailable on this device.");
        return Ok(());
    }

    let result = ai.vision().recognize_text(
        ImageSource::from_path("receipt.png"),
        OcrOptions::new().with_language("en-US"),
    )?;

    println!("{}", result.text);
    Ok(())
}
```

`ImageSource` accepts file paths, image bytes, and base64-encoded data. OCR results
include the complete text plus blocks, lines, confidence values when the platform provides
them, and bounding boxes. Bounding boxes and points are normalized to 0..1 relative to the
upright image, with the origin at the top-left corner.

The capability response also reports whether a feature runs on device and whether it
requires permission. Treat it as the source of truth for the current machine.

## Speech

Pass an `AudioSource` through `RecognitionOptions` for a file or the microphone. Use
`voices()` before selecting a synthesis voice. The `confidence` of a recognition result is
an `Option` and is `None` when the recognizer gives no score.

```rust
use device_ai::{AudioSource, DeviceAi, RecognitionOptions, SynthesisOptions};

fn recognize_file() -> device_ai::Result<()> {
    let ai = DeviceAi::new();
    let options = RecognitionOptions::new()
        .with_audio_source(AudioSource::from_path("meeting.wav"));
    let result = ai.speech().recognize(options)?;

    println!("{}", result.text);
    ai.speech().speak("Transcription complete.", SynthesisOptions::new())?;
    Ok(())
}
```

Streaming recognition works on macOS. `start_recognition` listens to the microphone and
calls your callback on a background thread with each transcript. A session ends by itself
on silence, after 8 s without speech, on an error, or 30 s after it started (even with
`continuous`). Its last event, and only that one, has `session_ended` set; when no
transcript is left to send it has empty `text`. `stop_recognition` stops a running session
and returns its result or error, and also returns how a session that already ended finished.

```rust
use device_ai::{DeviceAi, RecognitionOptions};
use std::sync::mpsc;

fn stream() -> device_ai::Result<()> {
    let ai = DeviceAi::new();
    let (ended, session_over) = mpsc::channel();
    let session_id = ai.speech().start_recognition(
        RecognitionOptions::new().interim_results(true),
        move |event| {
            println!("{} (final: {})", event.text, event.is_final);
            if event.session_ended {
                let _ = ended.send(());
            }
        },
    )?;

    let _ = session_over.recv_timeout(std::time::Duration::from_secs(5));
    let result = ai.speech().stop_recognition(session_id)?;

    println!("{}", result.text);
    Ok(())
}
```

Other targets return `Error::FeatureNotAvailable` for streaming recognition.

## Examples

The `device-ai` example CLI calls each API:

```bash
cargo run -p device-ai --example device-ai -- capabilities
cargo run -p device-ai --example device-ai -- speech-stream
cargo run -p device-ai --example device-ai -- vision-faces ./image.png --landmarks --attributes
```

Run it with `help` for the full command list.

## License

Licensed under either of

* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
* MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

_This crate is maintained as part of the [tauri-plugin-device-ai-apis](https://github.com/hypothesi/tauri-plugin-device-ai-apis) project. It is the Rust implementation behind the Tauri plugin and can be used on its own in any Rust project._
