use device_ai::{Error, ErrorDetails};
use serde::Deserialize;

/// The form a native rejection message takes when the error has structured details.
#[derive(Deserialize)]
struct RejectionEnvelope {
   message: String,
   details: Option<ErrorDetails>,
}

/// Convert a rejection from the Swift or Kotlin plugin into the typed error it reported.
///
/// Tauri 2.11.6 parses native rejections as `ErrorResponse<()>`, so the `data` argument
/// of a native `reject` call never reaches Rust. The native plugins therefore send
/// details inside `message`, as the JSON object `{"message": "...", "details": {...}}`.
/// A message that is not such an object is plain text with no details.
///
/// The native text is kept as the error's message, because it can say more than the
/// typed error does (for example, which Gradle dependency enables an OCR script).
pub(crate) fn from_native_rejection(code: Option<&str>, message: Option<String>) -> Error {
   let message = message.unwrap_or_default();

   let Some(code) = code else {
      return Error::Platform(message);
   };

   let (message, details) = match serde_json::from_str::<RejectionEnvelope>(&message) {
      Ok(envelope) => (envelope.message, envelope.details),
      Err(_) => (message, None),
   };
   let kind = Error::from_code(code, message.clone(), details);

   if message.is_empty() || matches!(kind, Error::Platform(_)) {
      return kind;
   }

   Error::Reported {
      kind: Box::new(kind),
      message,
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn native_rejection_keeps_its_code_and_wording_for_javascript() {
      let error = from_native_rejection(
         Some("PERMISSION_DENIED"),
         Some("Microphone access was denied".to_string()),
      );

      assert_eq!(error.code(), "PERMISSION_DENIED");
      assert_eq!(error.to_string(), "Microphone access was denied");
   }

   #[test]
   fn native_rejection_envelope_keeps_its_details_for_javascript() {
      let message = r#"{"message":"Translation model is not installed","details":{"modelType":"translation","sourceLanguage":"en","targetLanguage":"ja"}}"#;

      let error = from_native_rejection(Some("MODEL_NOT_INSTALLED"), Some(message.to_string()));
      let details = error.details().expect("model errors carry details");

      assert_eq!(error.code(), "MODEL_NOT_INSTALLED");
      assert_eq!(error.to_string(), "Translation model is not installed");
      assert_eq!(details.source_language.as_deref(), Some("en"));
      assert_eq!(details.target_language.as_deref(), Some("ja"));
   }

   #[test]
   fn native_rejection_without_code_is_a_platform_error() {
      let error = from_native_rejection(None, Some("webview gone".to_string()));

      assert_eq!(error.code(), "PLATFORM_ERROR");
      assert_eq!(error.to_string(), "Platform error: webview gone");
   }
}
