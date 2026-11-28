//! Speech recognition with Windows.Media.SpeechRecognition and speech synthesis with
//! Windows.Media.SpeechSynthesis.

use crate::models::*;
use crate::Error;

use windows::{
    core::HSTRING,
    Globalization::Language,
    Media::{SpeechRecognition::SpeechRecognizer, SpeechSynthesis::SpeechSynthesizer},
};

/// Perform speech recognition using Windows.Media.SpeechRecognition
///
/// Records from the default microphone. Recognition uses the default dictation grammar,
/// which Microsoft's online speech service processes.
pub fn speech_recognize(options: RecognitionOptions) -> crate::Result<RecognitionResult> {
    if !matches!(options.audio_source, None | Some(AudioSource::Microphone)) {
        return Err(Error::FeatureNotAvailable {
            feature: "speechRecognition from file or base64 audio on Windows (microphone only)"
                .to_string(),
        });
    }

    let recognizer = if let Some(lang) = &options.language {
        let language = Language::CreateLanguage(&HSTRING::from(lang)).map_err(|e| {
            Error::SpeechRecognitionFailed {
                message: format!("Failed to create language: {}", e),
            }
        })?;
        SpeechRecognizer::Create(&language)
    } else {
        SpeechRecognizer::new()
    }
    .map_err(|e| Error::SpeechRecognitionFailed {
        message: format!("Failed to create speech recognizer: {}", e),
    })?;

    // Configure timeouts
    if let Ok(timeouts) = recognizer.Timeouts() {
        let _ = timeouts.SetInitialSilenceTimeout(std::time::Duration::from_secs(5).into());
        let _ = timeouts.SetEndSilenceTimeout(std::time::Duration::from_secs(2).into());
    }

    // With no constraints added, this compiles the default dictation grammar
    let compile_op =
        recognizer
            .CompileConstraintsAsync()
            .map_err(|e| Error::SpeechRecognitionFailed {
                message: format!("Failed to compile constraints: {}", e),
            })?;

    let _compile_result = compile_op
        .join()
        .map_err(|e| Error::SpeechRecognitionFailed {
            message: format!("Failed to compile constraints: {}", e),
        })?;

    // Start recognition
    let recognize_op = recognizer
        .RecognizeAsync()
        .map_err(|e| Error::SpeechRecognitionFailed {
            message: format!("Failed to start recognition: {}", e),
        })?;

    let result = recognize_op
        .join()
        .map_err(|e| Error::SpeechRecognitionFailed {
            message: format!("Recognition failed: {}", e),
        })?;

    let status = result
        .Status()
        .map_err(|e| Error::SpeechRecognitionFailed {
            message: format!("Failed to get result status: {}", e),
        })?;

    if status != windows::Media::SpeechRecognition::SpeechRecognitionResultStatus::Success {
        return Err(Error::SpeechRecognitionFailed {
            message: format!("Recognition status: {:?}", status),
        });
    }

    let text = result.Text().map_err(|e| Error::SpeechRecognitionFailed {
        message: format!("Failed to get text: {}", e),
    })?;

    let confidence = result.RawConfidence().ok().map(|value| value as f32);

    // Get alternatives if available
    let mut alternatives = Vec::new();
    if let Ok(alternates) = result.GetAlternates(5) {
        for i in 0..alternates.Size().unwrap_or(0) {
            if let Ok(alt) = alternates.GetAt(i) {
                if let (Ok(alt_text), Ok(alt_conf)) = (alt.Text(), alt.RawConfidence()) {
                    alternatives.push(RecognitionAlternative {
                        text: alt_text.to_string(),
                        confidence: Some(alt_conf as f32),
                    });
                }
            }
        }
    }

    Ok(RecognitionResult {
        text: text.to_string(),
        confidence,
        is_final: true,
        alternatives,
    })
}

/// Synthesize speech using Windows.Media.SpeechSynthesis
pub fn speech_synthesize(text: &str, options: SynthesisOptions) -> crate::Result<()> {
    let synthesizer = SpeechSynthesizer::new().map_err(|e| Error::SpeechSynthesisFailed {
        message: format!("Failed to create synthesizer: {}", e),
    })?;

    // Set voice if specified
    if let Some(voice_id) = &options.voice {
        if let Ok(all_voices) = SpeechSynthesizer::AllVoices() {
            for i in 0..all_voices.Size().unwrap_or(0) {
                if let Ok(voice) = all_voices.GetAt(i) {
                    if let Ok(id) = voice.Id() {
                        if id == voice_id {
                            let _ = synthesizer.SetVoice(&voice);
                            break;
                        }
                    }
                }
            }
        }
    }

    // Configure options
    if let Ok(synth_options) = synthesizer.Options() {
        if let Some(rate) = options.rate {
            // Windows rate is 0.5 - 6.0, default 1.0
            let _ = synth_options.SetSpeakingRate(rate as f64);
        }
        if let Some(pitch) = options.pitch {
            // Windows pitch is 0.5 - 2.0, default 1.0
            let _ = synth_options.SetAudioPitch(pitch as f64);
        }
        if let Some(volume) = options.volume {
            // Windows volume is 0.0 - 1.0
            let _ = synth_options.SetAudioVolume(volume as f64);
        }
    }

    // Synthesize to stream
    let synth_op = synthesizer
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))
        .map_err(|e| Error::SpeechSynthesisFailed {
            message: format!("Failed to start synthesis: {}", e),
        })?;

    let _stream = synth_op.join().map_err(|e| Error::SpeechSynthesisFailed {
        message: format!("Synthesis failed: {}", e),
    })?;

    // Note: In a real implementation, you would play this stream through
    // Windows.Media.Playback.MediaPlayer or similar. For now, we just
    // return success after synthesis completes.
    // The actual playback would require additional async handling.

    Ok(())
}

/// Get available voices for speech synthesis
pub fn speech_get_voices() -> crate::Result<Vec<Voice>> {
    let all_voices = SpeechSynthesizer::AllVoices().map_err(|e| Error::SpeechSynthesisFailed {
        message: format!("Failed to get voices: {}", e),
    })?;

    let mut voices = Vec::new();
    let default_voice = SpeechSynthesizer::DefaultVoice().ok();

    for i in 0..all_voices.Size().unwrap_or(0) {
        if let Ok(voice) = all_voices.GetAt(i) {
            let id = voice.Id().map(|s| s.to_string()).unwrap_or_default();
            let name = voice
                .DisplayName()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let language = voice.Language().map(|s| s.to_string()).unwrap_or_default();

            let is_default = default_voice
                .as_ref()
                .map(|dv| dv.Id().map(|s| s.to_string()).unwrap_or_default() == id)
                .unwrap_or(false);

            let gender = voice.Gender().ok().map(|g| match g {
                windows::Media::SpeechSynthesis::VoiceGender::Male => VoiceGender::Male,
                windows::Media::SpeechSynthesis::VoiceGender::Female => VoiceGender::Female,
                _ => VoiceGender::Neutral,
            });

            voices.push(Voice {
                id,
                name,
                language,
                is_default,
                quality: Some(VoiceQuality::Default),
                gender,
            });
        }
    }

    Ok(voices)
}

/// The default dictation grammar is recognized by Microsoft's online service. It needs
/// microphone access and the "Online speech recognition" privacy setting.
pub fn speech_recognition_status() -> FeatureStatus {
    FeatureStatus {
        available: SpeechRecognizer::new().is_ok(),
        on_device: false,
        requires_permission: true,
        supported_languages: None,
    }
}

pub fn speech_synthesis_status() -> FeatureStatus {
    FeatureStatus {
        available: SpeechSynthesizer::new().is_ok(),
        on_device: true,
        requires_permission: false,
        supported_languages: None,
    }
}
