//! JSON exchange with the Swift bridges, shared by translation and the language model.

use crate::error::ErrorDetails;
use crate::{Error, Result};
use serde::Deserialize;
use std::ffi::CStr;
use std::os::raw::c_char;

/// `{"error": message, "code": code, "details": {...}}`, sent by the bridge in place of
/// a result. `code` is one of the strings from `Error::code()`.
#[derive(Deserialize)]
struct ErrorEnvelope {
   error: String,
   code: String,
   #[serde(default)]
   details: Option<ErrorDetails>,
}

/// Copy a string returned by the bridge and release it with the bridge's `free`.
///
/// # Safety
///
/// `ptr` must be null or a NUL-terminated string allocated by the bridge that has not
/// been freed yet.
pub unsafe fn take_string(
   ptr: *mut c_char,
   free: unsafe extern "C" fn(*mut c_char),
) -> Option<String> {
   if ptr.is_null() {
      return None;
   }
   let value = unsafe { CStr::from_ptr(ptr) }
      .to_string_lossy()
      .into_owned();
   unsafe { free(ptr) };
   Some(value)
}

/// Return the typed error if `json` is an error envelope.
pub fn error_from(json: &str) -> Option<Error> {
   let value: serde_json::Value = serde_json::from_str(json).ok()?;
   value.get("error")?;
   let envelope: ErrorEnvelope = serde_json::from_value(value).ok()?;
   Some(Error::from_code(
      &envelope.code,
      envelope.error,
      envelope.details,
   ))
}

/// Parse a bridge response, turning an error envelope into its typed error.
pub fn parse<T: serde::de::DeserializeOwned>(
   json: &str,
   malformed: impl FnOnce(String) -> Error,
) -> Result<T> {
   if let Some(error) = error_from(json) {
      return Err(error);
   }
   serde_json::from_str(json)
      .map_err(|e| malformed(format!("Failed to parse Swift bridge response: {e}")))
}
