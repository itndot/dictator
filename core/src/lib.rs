//! dictator-core: без платформенного кода. Оболочка (macOS/Windows/Linux) отвечает за хоткей, звук, плашку, вставку.
pub mod capture;
pub mod engine;
pub mod ffi;
pub mod machine;
pub mod registry;
#[cfg(feature = "streaming")]
pub mod intent;
#[cfg(feature = "streaming")]
pub mod pipeline;
#[cfg(feature = "streaming")]
pub mod stream;
#[cfg(feature = "streaming")]
pub mod turn;
#[cfg(feature = "streaming")]
pub mod vad;
#[cfg(feature = "streaming")]
pub mod ffi_stream;
