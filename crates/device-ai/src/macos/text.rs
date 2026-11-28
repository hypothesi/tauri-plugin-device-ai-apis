//! Language identification with NaturalLanguage.

use crate::models::{LanguageAlternative, LanguageIdentification};
use crate::{Error, Result};

use objc2_foundation::NSString;
const MAX_LANGUAGE_HYPOTHESES: usize = 5;

/// Identify the language of the given text using NLLanguageRecognizer.
pub fn text_identify_language(text: &str) -> Result<LanguageIdentification> {
    use objc2_natural_language::NLLanguageRecognizer;

    let recognizer = unsafe { NLLanguageRecognizer::new() };
    unsafe { recognizer.processString(&NSString::from_str(text)) };

    let language = unsafe { recognizer.dominantLanguage() }
        .map(|language| language.to_string())
        .ok_or_else(|| Error::TextProcessingFailed {
            message: "Could not identify language".to_string(),
        })?;

    let hypotheses = unsafe { recognizer.languageHypothesesWithMaximum(MAX_LANGUAGE_HYPOTHESES) };
    let mut confidence = 1.0f32;
    let mut alternatives: Vec<LanguageAlternative> = Vec::new();

    for key in hypotheses.allKeys().iter() {
        let Some(value) = hypotheses.objectForKey(&key) else {
            continue;
        };
        let code = key.to_string();
        let score = value.doubleValue() as f32;

        if code == language {
            confidence = score;
        } else {
            alternatives.push(LanguageAlternative {
                language: code,
                confidence: score,
            });
        }
    }

    alternatives.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));

    Ok(LanguageIdentification {
        language,
        confidence,
        alternatives,
    })
}
