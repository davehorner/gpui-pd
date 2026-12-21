//! UI-independent Pure Data documents, editing, metering, and playback.
#[cfg(all(feature="media-gstreamer",target_family="wasm"))]
compile_error!("media-gstreamer requires a native GStreamer SDK; it is not a browser WASM backend");
pub mod model;
pub mod gop;
pub mod live;
mod selection;
pub mod vu;
pub mod catalog;
#[cfg(feature="web-assets")]
pub mod web_assets;
#[cfg(all(feature = "native", not(target_family = "wasm")))]
pub mod native;
pub const BLOCK_SIZE: usize = pd_engine_sys::BLOCK_SIZE;
pub const PD_REVISION: &str = pd_engine_sys::REVISION;
pub const MIDI_PATCH: &str = include_str!("../patches/midi.pd");
pub const MIDI_VOICE: &str = include_str!("../patches/emidi-voice.pd");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend { #[default] Synth, Pd }
impl Backend {
    pub fn name(self) -> &'static str { match self { Self::Synth => "Synth", Self::Pd => "Pure Data" } }
}

/// A scalar in a Pd message. Untagged serialization preserves external command compatibility.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Atom {
    Float(f32),
    Symbol(String),
}
