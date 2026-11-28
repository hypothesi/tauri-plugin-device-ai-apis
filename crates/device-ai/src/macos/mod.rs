//! macOS backend, built on Apple's Speech, AVFoundation, Vision, Core Image and
//! NaturalLanguage frameworks, plus Swift bridges for translation and the language model.
//! Each module is compiled only with the Cargo feature of the same name.

#[cfg(feature = "llm")]
mod llm;
#[cfg(feature = "speech")]
mod speech;
#[cfg(any(has_llm_bridge, has_translation_bridge))]
mod swift_json;
#[cfg(feature = "text")]
mod text;
#[cfg(feature = "translation")]
mod translation;
#[cfg(feature = "vision")]
mod vision;

#[cfg(feature = "llm")]
pub use llm::*;
#[cfg(feature = "speech")]
pub use speech::*;
#[cfg(feature = "text")]
pub use text::*;
#[cfg(feature = "translation")]
pub use translation::*;
#[cfg(feature = "vision")]
pub use vision::*;

/// Strips a `data:...;base64,` prefix when present.
#[cfg(any(feature = "speech", feature = "vision"))]
fn decode_base64(data: &str) -> Option<Vec<u8>> {
    use base64::Engine;

    let encoded = data.split_once(',').map_or(data, |(_, encoded)| encoded);
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
}
