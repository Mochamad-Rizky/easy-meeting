pub mod chunker;
pub mod mixer;
pub mod pcm;
pub mod resample;

/// Sample rate Gemini Live expects for input audio.
pub const GEMINI_IN_HZ: u32 = 16_000;
/// Sample rate of audio Gemini Live returns.
pub const GEMINI_OUT_HZ: u32 = 24_000;
/// 100 ms at 16 kHz.
pub const CHUNK_SAMPLES: usize = 1_600;
