pub mod client;
pub mod models;
pub mod queue;

use serde::{Deserialize, Serialize};

/// Which voice speaks translations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceSource {
    /// macOS system voice (AVSpeechSynthesizer via the Apple helper).
    #[default]
    System,
    /// The user's cloned voice (Qwen3-TTS sidecar).
    Clone,
}
