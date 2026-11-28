//! Windows backend, built on WinRT. Each module is compiled only with the Cargo feature of
//! the same name.

#[cfg(feature = "llm")]
mod llm;
#[cfg(feature = "speech")]
mod speech;
#[cfg(feature = "vision")]
mod vision;

#[cfg(feature = "llm")]
pub use llm::*;
#[cfg(feature = "speech")]
pub use speech::*;
#[cfg(feature = "vision")]
pub use vision::*;
