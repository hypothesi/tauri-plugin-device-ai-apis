//! Capability detection for platform AI features.
//!
//! This module provides runtime detection of available AI capabilities
//! on the current platform.

use crate::models::{Capabilities, FeatureStatus};

#[cfg(all(
    target_os = "macos",
    any(feature = "speech", feature = "vision", feature = "llm")
))]
use crate::macos as backend;
#[cfg(all(target_os = "windows", any(feature = "speech", feature = "vision")))]
use crate::windows as backend;

/// Get the capabilities available on the current platform.
///
/// This function queries the underlying platform APIs to determine which AI features are
/// available. A feature whose Cargo feature is disabled, or that has no backend on this
/// target, is reported unavailable. This crate has no backend for iOS or Android; the
/// Tauri plugin provides its own mobile bridge, so mobile apps do not use these values.
pub fn get_platform_capabilities() -> Capabilities {
    let capabilities = all_unavailable();

    #[cfg(all(any(target_os = "macos", target_os = "windows"), feature = "speech"))]
    let capabilities = Capabilities {
        speech_recognition: backend::speech_recognition_status(),
        speech_synthesis: backend::speech_synthesis_status(),
        ..capabilities
    };

    #[cfg(all(any(target_os = "macos", target_os = "windows"), feature = "vision"))]
    let capabilities = Capabilities {
        text_recognition: backend::text_recognition_status(),
        ..capabilities
    };

    #[cfg(all(target_os = "macos", feature = "vision"))]
    let capabilities = Capabilities {
        barcode_detection: FeatureStatus::available_on_device(false),
        face_detection: FeatureStatus::available_on_device(false),
        image_classification: FeatureStatus::available_on_device(false),
        ..capabilities
    };

    #[cfg(all(target_os = "macos", feature = "text"))]
    let capabilities = Capabilities {
        language_identification: FeatureStatus::available_on_device(false),
        ..capabilities
    };

    // Translation goes through the Swift bridge, which build.rs only builds with the
    // macOS 26 SDK.
    #[cfg(all(target_os = "macos", has_translation_bridge))]
    let capabilities = Capabilities {
        translation: FeatureStatus::available_on_device(false),
        ..capabilities
    };

    #[cfg(all(target_os = "macos", feature = "llm"))]
    let capabilities = Capabilities {
        language_model: if backend::llm_check_availability()
            .is_ok_and(|availability| availability.available)
        {
            FeatureStatus::available_on_device(false)
        } else {
            FeatureStatus::unavailable()
        },
        ..capabilities
    };

    capabilities
}

fn all_unavailable() -> Capabilities {
    Capabilities {
        speech_recognition: FeatureStatus::unavailable(),
        speech_synthesis: FeatureStatus::unavailable(),
        text_recognition: FeatureStatus::unavailable(),
        barcode_detection: FeatureStatus::unavailable(),
        face_detection: FeatureStatus::unavailable(),
        image_classification: FeatureStatus::unavailable(),
        language_identification: FeatureStatus::unavailable(),
        translation: FeatureStatus::unavailable(),
        language_model: FeatureStatus::unavailable(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(target_os = "macos", feature = "llm"))]
    #[test]
    fn test_language_model_capability_matches_runtime_availability() {
        let availability = crate::macos::llm_check_availability().unwrap();
        let status = get_platform_capabilities().language_model;

        assert_eq!(status.available, availability.available);
        assert_eq!(status.on_device, availability.available);
        assert!(!status.requires_permission);
    }

    #[test]
    fn test_capabilities_serialization() {
        let caps = get_platform_capabilities();
        let json = serde_json::to_string(&caps).unwrap();
        assert!(json.contains("speechRecognition"));
        assert!(json.contains("available"));
    }

    #[cfg(any(
        not(any(target_os = "macos", target_os = "windows")),
        not(any(
            feature = "speech",
            feature = "vision",
            feature = "text",
            feature = "translation",
            feature = "llm"
        ))
    ))]
    #[test]
    fn test_every_feature_unavailable_without_a_backend() {
        let json = serde_json::to_value(get_platform_capabilities()).unwrap();

        for (feature, status) in json.as_object().unwrap() {
            assert_eq!(
                status["available"], false,
                "{feature} should be unavailable"
            );
        }
    }

    #[test]
    fn test_feature_status_unavailable() {
        let status = FeatureStatus::unavailable();
        assert!(!status.available);
        assert!(!status.on_device);
        assert!(!status.requires_permission);
    }

    #[test]
    fn test_feature_status_available() {
        let status = FeatureStatus::available_on_device(true);
        assert!(status.available);
        assert!(status.on_device);
        assert!(status.requires_permission);
    }
}
