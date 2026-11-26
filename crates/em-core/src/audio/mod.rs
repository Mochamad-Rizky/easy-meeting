pub mod chunker;
pub mod mixer;
pub mod pcm;
pub mod resample;

/// Sample rate the Apple helper expects for mic audio.
pub const HELPER_IN_HZ: u32 = 16_000;
/// Sample rate of the voice-clone sidecar's audio.
pub const CLONE_OUT_HZ: u32 = 24_000;
/// 100 ms at 16 kHz.
pub const CHUNK_SAMPLES: usize = 1_600;
