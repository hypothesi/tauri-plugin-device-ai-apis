//! Runs one call of the library from the command line. A subcommand whose Cargo feature is
//! disabled prints the usage.

#[cfg(feature = "speech")]
use std::io::{BufRead, Write};
#[cfg(feature = "speech")]
use std::sync::mpsc;
#[cfg(feature = "speech")]
use std::thread;
use std::{env, process};

#[cfg(feature = "vision")]
use device_ai::{
    BarcodeFormat, BarcodeOptions, ClassificationOptions, FaceOptions, ImageSource, OcrOptions,
};
use device_ai::{DeviceAi, Result};
#[cfg(feature = "llm")]
use device_ai::{
    LlmGenerateOptions, LlmRewriteOptions, LlmRewriteTone, LlmSessionOptions, LlmStreamEvent,
    LlmSummarizeOptions,
};
#[cfg(feature = "speech")]
use device_ai::{RecognitionOptions, SynthesisOptions};
use serde::Serialize;

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        print_usage();
        process::exit(1);
    };

    let ai = DeviceAi::new();

    match command.as_str() {
        "capabilities" => print_json(&ai.capabilities()),
        #[cfg(feature = "speech")]
        "speech-recognize" => {
            let options = match args.next() {
                Some(path) => RecognitionOptions::new()
                    .with_audio_source(device_ai::AudioSource::from_path(path)),
                None => RecognitionOptions::new()
                    .with_audio_source(device_ai::AudioSource::microphone()),
            };

            print_json(&ai.speech().recognize(options)?)
        }
        #[cfg(feature = "speech")]
        "speech-stream" => speech_stream(&ai),
        #[cfg(feature = "speech")]
        "speech-voices" => print_json(&ai.speech().voices()?),
        #[cfg(feature = "speech")]
        "speech-speak" => {
            let mut options = SynthesisOptions::new();
            let mut words = Vec::new();

            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--rate" => options.rate = Some(require_number(args.next())),
                    "--pitch" => options.pitch = Some(require_number(args.next())),
                    "--volume" => options.volume = Some(require_number(args.next())),
                    "--voice" => options.voice = Some(require_one(args.next(), SPEAK_USAGE)),
                    _ => words.push(arg),
                }
            }

            ai.speech()
                .speak(&require_remaining(words.into_iter()), options)?;
            println!("Speech synthesis completed.");
            Ok(())
        }
        #[cfg(feature = "vision")]
        "vision-ocr" => {
            let path = require_next(&mut args, "vision-ocr <image-path>");
            print_json(
                &ai.vision()
                    .recognize_text(ImageSource::from_path(path), OcrOptions::new())?,
            )
        }
        #[cfg(feature = "vision")]
        "vision-barcodes" => {
            let path = require_next(&mut args, BARCODES_USAGE);
            let formats = args.map(|name| {
                serde_json::from_value::<BarcodeFormat>(serde_json::Value::String(name))
                    .unwrap_or_else(|_| usage_error(BARCODES_USAGE))
            });

            print_json(&ai.vision().detect_barcodes(
                ImageSource::from_path(path),
                BarcodeOptions::new().with_formats(formats),
            )?)
        }
        #[cfg(feature = "vision")]
        "vision-faces" => {
            let mut options = FaceOptions::new();
            let mut path = None;

            for arg in args {
                match arg.as_str() {
                    "--landmarks" => options = options.detect_landmarks(true),
                    "--attributes" => options = options.classify_attributes(true),
                    _ => path = Some(arg),
                }
            }

            let path = require_one(path, FACES_USAGE);
            print_json(
                &ai.vision()
                    .detect_faces(ImageSource::from_path(path), options)?,
            )
        }
        #[cfg(feature = "vision")]
        "vision-classify" => {
            let path = require_next(&mut args, "vision-classify <image-path>");
            print_json(
                &ai.vision().classify_image(
                    ImageSource::from_path(path),
                    ClassificationOptions::new()
                        .max_results(5)
                        .min_confidence(0.5),
                )?,
            )
        }
        #[cfg(feature = "text")]
        "text-language" => {
            let text = require_remaining(args);

            print_json(&ai.text().identify_language(&text)?)
        }
        #[cfg(feature = "translation")]
        "text-translation-availability" => {
            let from = require_next(&mut args, "text-translation-availability <from> <to>");
            let to = require_next(&mut args, "text-translation-availability <from> <to>");

            print_json(&ai.text().check_translation_availability(&from, &to)?)
        }
        #[cfg(feature = "translation")]
        "text-translate" => {
            let from = require_next(&mut args, "text-translate <from> <to> <text>");
            let to = require_next(&mut args, "text-translate <from> <to> <text>");
            let text = require_remaining(args);

            print_json(&ai.text().translate(&text, &from, &to)?)
        }
        #[cfg(feature = "llm")]
        "llm-availability" => print_json(&ai.llm().check_availability()?),
        #[cfg(feature = "llm")]
        "llm-model-info" => print_json(&ai.llm().model_info()?),
        #[cfg(feature = "llm")]
        "llm-generate" => {
            let prompt = require_remaining(args);

            print_json(&ai.llm().generate(LlmGenerateOptions::new(prompt))?)
        }
        #[cfg(feature = "llm")]
        "llm-stream" => {
            let prompt = require_remaining(args);

            ai.llm()
                .generate_stream(LlmGenerateOptions::new(prompt), |event| {
                    print_stream_event(event);
                    Ok(())
                })?;
            Ok(())
        }
        #[cfg(feature = "llm")]
        "llm-session" => {
            let prompt = require_remaining(args);

            let session_id = ai.llm().create_session(LlmSessionOptions::new())?;
            let reply = ai.llm().session_send(session_id.clone(), prompt)?;

            print_json(&reply)?;
            ai.llm().destroy_session(session_id)
        }
        #[cfg(feature = "llm")]
        "llm-session-stream" => {
            let prompt = require_remaining(args);

            let session_id = ai.llm().create_session(LlmSessionOptions::new())?;
            let result = ai
                .llm()
                .session_send_stream(session_id.clone(), prompt, |event| {
                    print_stream_event(event);
                    Ok(())
                });
            ai.llm().destroy_session(session_id)?;
            result
        }
        #[cfg(feature = "llm")]
        "llm-summarize" => {
            let text = require_remaining(args);

            print_json(&ai.llm().summarize(LlmSummarizeOptions::new(text))?)
        }
        #[cfg(feature = "llm")]
        "llm-rewrite" => {
            let tone = require_next(&mut args, "llm-rewrite <casual|formal|professional> <text>");
            let text = require_remaining(args);

            let tone = match tone.as_str() {
                "casual" => LlmRewriteTone::Casual,
                "formal" => LlmRewriteTone::Formal,
                "professional" => LlmRewriteTone::Professional,
                _ => {
                    print_usage();
                    process::exit(1);
                }
            };

            print_json(&ai.llm().rewrite(LlmRewriteOptions::new(text).tone(tone))?)
        }
        "help" | "--help" | "-h" => {
            print_usage();
            Ok(())
        }
        _ => {
            print_usage();
            process::exit(1);
        }
    }
}

/// Prints transcripts as they arrive and stops on Enter, or when the speaker pauses.
#[cfg(feature = "speech")]
fn speech_stream(ai: &DeviceAi) -> Result<()> {
    let (ended_sender, ended) = mpsc::channel::<()>();
    let enter_pressed = ended_sender.clone();

    let session_id = ai.speech().start_recognition(
        RecognitionOptions::new().interim_results(true),
        move |event| {
            if event.is_final {
                println!("\rfinal: {}", event.text);
                // Without `continuous`, the first final transcript ends the session.
                let _ = ended_sender.send(());
            } else {
                print!("\rpartial: {}", event.text);
                let _ = std::io::stdout().flush();
            }
        },
    )?;

    eprintln!("Listening. Speak, or press Enter to stop.");
    thread::spawn(move || {
        let _ = std::io::stdin().lock().lines().next();
        let _ = enter_pressed.send(());
    });
    let _ = ended.recv();

    print_json(&ai.speech().stop_recognition(session_id)?)
}

#[cfg(any(
    feature = "speech",
    feature = "text",
    feature = "translation",
    feature = "llm"
))]
fn collect_remaining(args: impl Iterator<Item = String>) -> String {
    args.collect::<Vec<_>>().join(" ")
}

#[cfg(any(
    feature = "speech",
    feature = "text",
    feature = "translation",
    feature = "llm"
))]
fn require_remaining(args: impl Iterator<Item = String>) -> String {
    let value = collect_remaining(args);

    if value.is_empty() {
        print_usage();
        process::exit(1);
    }

    value
}

fn print_json<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value).unwrap());
    Ok(())
}

#[cfg(feature = "llm")]
fn print_stream_event(event: LlmStreamEvent) {
    match event {
        LlmStreamEvent::Delta { content } => print!("{content}"),
        LlmStreamEvent::Done {
            content,
            finish_reason,
            usage,
        } => {
            if !content.is_empty() {
                println!("\n---");
                println!("{content}");
            } else {
                println!();
            }
            println!("finishReason: {finish_reason:?}");
            if let Some(usage) = usage {
                println!(
                    "usage: prompt={:?}, completion={:?}, total={:?}",
                    usage.prompt_tokens, usage.completion_tokens, usage.total_tokens
                );
            }
        }
        LlmStreamEvent::ToolCall { tool_call } => {
            println!("\n[tool_call: {} id={}]", tool_call.name, tool_call.id);
        }
        LlmStreamEvent::Error { message } => eprintln!("stream error: {message}"),
    }
}

#[cfg(any(feature = "vision", feature = "translation", feature = "llm"))]
fn require_next(args: &mut impl Iterator<Item = String>, usage: &str) -> String {
    require_one(args.next(), usage)
}

#[cfg(any(
    feature = "speech",
    feature = "vision",
    feature = "translation",
    feature = "llm"
))]
fn require_one(value: Option<String>, usage: &str) -> String {
    value.unwrap_or_else(|| usage_error(usage))
}

#[cfg(feature = "speech")]
fn require_number(value: Option<String>) -> f32 {
    require_one(value, SPEAK_USAGE)
        .parse()
        .unwrap_or_else(|_| usage_error(SPEAK_USAGE))
}

#[cfg(any(
    feature = "speech",
    feature = "vision",
    feature = "translation",
    feature = "llm"
))]
fn usage_error(usage: &str) -> ! {
    eprintln!("Usage: cargo run -p device-ai --example device-ai -- {usage}");
    process::exit(1);
}

#[cfg(feature = "speech")]
const SPEAK_USAGE: &str =
    "speech-speak [--rate <x>] [--pitch <x>] [--volume <x>] [--voice <id>] <text>";
#[cfg(feature = "vision")]
const BARCODES_USAGE: &str = "vision-barcodes <image-path> [format...]";
#[cfg(feature = "vision")]
const FACES_USAGE: &str = "vision-faces [--landmarks] [--attributes] <image-path>";

fn print_usage() {
    println!(
        "Usage:
  cargo run -p device-ai --example device-ai -- capabilities
  cargo run -p device-ai --example device-ai -- speech-recognize [audio-path]
  cargo run -p device-ai --example device-ai -- speech-stream
  cargo run -p device-ai --example device-ai -- speech-voices
  cargo run -p device-ai --example device-ai -- speech-speak [--rate <x>] [--pitch <x>] [--volume <x>] [--voice <id>] <text>
  cargo run -p device-ai --example device-ai -- vision-ocr <image-path>
  cargo run -p device-ai --example device-ai -- vision-barcodes <image-path> [format...]
  cargo run -p device-ai --example device-ai -- vision-faces [--landmarks] [--attributes] <image-path>
  cargo run -p device-ai --example device-ai -- vision-classify <image-path>
  cargo run -p device-ai --example device-ai -- text-language <text>
  cargo run -p device-ai --example device-ai -- text-translation-availability <from> <to>
  cargo run -p device-ai --example device-ai -- text-translate <from> <to> <text>
  cargo run -p device-ai --example device-ai -- llm-availability
  cargo run -p device-ai --example device-ai -- llm-model-info
  cargo run -p device-ai --example device-ai -- llm-generate <prompt>
  cargo run -p device-ai --example device-ai -- llm-stream <prompt>
  cargo run -p device-ai --example device-ai -- llm-session <prompt>
  cargo run -p device-ai --example device-ai -- llm-session-stream <prompt>
  cargo run -p device-ai --example device-ai -- llm-summarize <text>
  cargo run -p device-ai --example device-ai -- llm-rewrite <casual|formal|professional> <text>"
    );
}
