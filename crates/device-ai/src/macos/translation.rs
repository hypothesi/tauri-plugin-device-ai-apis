//! Translation with Apple's Translation framework, through the Swift bridge.

use crate::models::Translation;
use crate::Result;
/// Translate text from one language to another using Apple's Translation framework.
pub fn text_translate(text: &str, from: &str, to: &str) -> Result<Translation> {
    translation_ffi::translate(text, from, to)
}

/// Check translation availability between two languages.
pub fn text_check_translation_availability(
    from: &str,
    to: &str,
) -> Result<crate::models::TranslationAvailability> {
    translation_ffi::check_availability(from, to)
}

#[cfg(has_translation_bridge)]
mod translation_ffi {
    use crate::macos::swift_json;
    use crate::models::{Translation, TranslationAvailability, TranslationStatus};
    use crate::{Error, Result};
    use std::ffi::CString;
    use std::os::raw::c_char;

    const STATUS_INSTALLED: i32 = 0;
    const STATUS_SUPPORTED: i32 = 1;
    const STATUS_UNSUPPORTED: i32 = 2;
    const STATUS_TIMED_OUT: i32 = -1;

    extern "C" {
        fn swift_translation_check_availability(
            source_lang: *const c_char,
            target_lang: *const c_char,
        ) -> i32;
        fn swift_translation_translate(
            text: *const c_char,
            from: *const c_char,
            to: *const c_char,
        ) -> *mut c_char;
        fn swift_translation_free_string(ptr: *mut c_char);
    }

    fn c_string(value: &str, what: &str) -> Result<CString> {
        CString::new(value).map_err(|e| Error::TranslationFailed {
            message: format!("Invalid {what}: {e}"),
        })
    }

    pub fn check_availability(from: &str, to: &str) -> Result<TranslationAvailability> {
        let c_from = c_string(from, "source language")?;
        let c_to = c_string(to, "target language")?;

        let status_code =
            unsafe { swift_translation_check_availability(c_from.as_ptr(), c_to.as_ptr()) };

        let status = match status_code {
            STATUS_INSTALLED => TranslationStatus::Installed,
            STATUS_SUPPORTED => TranslationStatus::Supported,
            STATUS_UNSUPPORTED => TranslationStatus::Unsupported,
            STATUS_TIMED_OUT => {
                return Err(Error::TranslationFailed {
                    message: "Translation availability check timed out".to_string(),
                })
            }
            other => {
                return Err(Error::TranslationFailed {
                    message: format!("Translation bridge returned unknown status {other}"),
                })
            }
        };

        Ok(TranslationAvailability {
            status,
            source_language: from.to_string(),
            target_language: to.to_string(),
        })
    }

    pub fn translate(text: &str, from: &str, to: &str) -> Result<Translation> {
        let c_text = c_string(text, "text")?;
        let c_from = c_string(from, "source language")?;
        let c_to = c_string(to, "target language")?;

        let json = unsafe {
            swift_json::take_string(
                swift_translation_translate(c_text.as_ptr(), c_from.as_ptr(), c_to.as_ptr()),
                swift_translation_free_string,
            )
        }
        .ok_or_else(|| Error::TranslationFailed {
            message: "Translation bridge returned null pointer".to_string(),
        })?;

        swift_json::parse(&json, |message| Error::TranslationFailed { message })
    }
}

/// Used when the Swift bridge did not compile; see build.rs.
#[cfg(not(has_translation_bridge))]
mod translation_ffi {
    use crate::models::{Translation, TranslationAvailability, TranslationStatus};
    use crate::{Error, Result};

    pub fn check_availability(from: &str, to: &str) -> Result<TranslationAvailability> {
        Ok(TranslationAvailability {
            status: TranslationStatus::Unsupported,
            source_language: from.to_string(),
            target_language: to.to_string(),
        })
    }

    pub fn translate(_text: &str, _from: &str, _to: &str) -> Result<Translation> {
        Err(Error::FeatureNotAvailable {
            feature: "translation".to_string(),
        })
    }
}
