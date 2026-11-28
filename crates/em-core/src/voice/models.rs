//! Catalog of local voice-clone models and where Hugging Face keeps them on disk.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// A voice-clone model the sidecar can load (Qwen3-TTS Base checkpoints for MLX).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceModel {
    /// Hugging Face repo id; also what the sidecar's `--model` takes.
    pub id: &'static str,
    pub family: &'static str,
    pub params: &'static str,
    pub quant: &'static str,
    /// Download size of the repo.
    pub size_bytes: u64,
    /// UI description key: what this variant is good for.
    pub tier: &'static str,
}

pub const DEFAULT_MODEL: &str = "mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit";

const fn qwen(
    id: &'static str,
    params: &'static str,
    quant: &'static str,
    size_bytes: u64,
    tier: &'static str,
) -> VoiceModel {
    VoiceModel { id, family: "Qwen3-TTS", params, quant, size_bytes, tier }
}

pub const CATALOG: &[VoiceModel] = &[
    qwen("mlx-community/Qwen3-TTS-12Hz-0.6B-Base-4bit", "0.6B", "4-bit", 1_711_328_624, "fastest"),
    qwen(DEFAULT_MODEL, "0.6B", "8-bit", 1_991_299_138, "balanced"),
    qwen("mlx-community/Qwen3-TTS-12Hz-0.6B-Base-bf16", "0.6B", "bf16", 2_516_143_009, "precise"),
    qwen("mlx-community/Qwen3-TTS-12Hz-1.7B-Base-4bit", "1.7B", "4-bit", 2_336_076_686, "qualityLight"),
    qwen("mlx-community/Qwen3-TTS-12Hz-1.7B-Base-8bit", "1.7B", "8-bit", 3_104_158_788, "quality"),
    qwen("mlx-community/Qwen3-TTS-12Hz-1.7B-Base-bf16", "1.7B", "bf16", 4_544_212_739, "best"),
];

pub fn find(id: &str) -> Option<&'static VoiceModel> {
    CATALOG.iter().find(|m| m.id == id)
}

/// The Hugging Face hub cache, resolved the way `huggingface_hub` does.
pub fn hub_cache() -> PathBuf {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    hub_cache_from(var("HF_HUB_CACHE"), var("HF_HOME"), &std::env::var("HOME").unwrap_or_default())
}

pub fn hub_cache_from(hub_cache: Option<String>, hf_home: Option<String>, home: &str) -> PathBuf {
    match (hub_cache, hf_home) {
        (Some(c), _) => PathBuf::from(c),
        (None, Some(h)) => Path::new(&h).join("hub"),
        (None, None) => Path::new(home).join(".cache/huggingface/hub"),
    }
}

/// `org/name` → `<cache>/models--org--name`.
pub fn repo_dir(cache: &Path, id: &str) -> PathBuf {
    cache.join(format!("models--{}", id.replace('/', "--")))
}

/// True when a complete snapshot (weights present, no partial blobs) is on disk.
pub fn is_installed(cache: &Path, id: &str) -> bool {
    let dir = repo_dir(cache, id);
    let partial = std::fs::read_dir(dir.join("blobs"))
        .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().ends_with(".incomplete")))
        .unwrap_or(false);
    let complete = std::fs::read_dir(dir.join("snapshots"))
        .map(|rd| rd.flatten().any(|e| e.path().join("model.safetensors").is_file()))
        .unwrap_or(false);
    complete && !partial
}

/// Bytes of regular files under `dir` (symlinks are not followed, so blobs count once).
pub fn disk_bytes(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => disk_bytes(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_in_catalog_and_ids_unique() {
        assert!(find(DEFAULT_MODEL).is_some());
        let mut ids: Vec<_> = CATALOG.iter().map(|m| m.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATALOG.len());
    }

    #[test]
    fn cache_location_follows_env() {
        assert_eq!(hub_cache_from(Some("/c".into()), Some("/h".into()), "/u"), PathBuf::from("/c"));
        assert_eq!(hub_cache_from(None, Some("/h".into()), "/u"), PathBuf::from("/h/hub"));
        assert_eq!(hub_cache_from(None, None, "/u"), PathBuf::from("/u/.cache/huggingface/hub"));
        assert_eq!(repo_dir(Path::new("/c"), "a/b"), PathBuf::from("/c/models--a--b"));
    }

    #[test]
    fn installed_needs_weights_and_no_partial_blobs() {
        let cache = std::env::temp_dir().join(format!("em-models-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let dir = repo_dir(&cache, "a/b");
        assert!(!is_installed(&cache, "a/b"));
        std::fs::create_dir_all(dir.join("blobs")).unwrap();
        std::fs::create_dir_all(dir.join("snapshots/abc")).unwrap();
        std::fs::write(dir.join("blobs/x.incomplete"), [0u8; 10]).unwrap();
        std::fs::write(dir.join("snapshots/abc/model.safetensors"), [0u8; 5]).unwrap();
        assert!(!is_installed(&cache, "a/b"));
        assert_eq!(disk_bytes(&dir), 15);
        std::fs::remove_file(dir.join("blobs/x.incomplete")).unwrap();
        assert!(is_installed(&cache, "a/b"));
        let _ = std::fs::remove_dir_all(&cache);
    }
}
