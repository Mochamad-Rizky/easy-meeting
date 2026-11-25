"""Pure helpers for the voice sidecar (no model imports, easy to test)."""

import numpy as np

_LANGS = {"ja": "japanese", "en": "english", "zh": "chinese", "ko": "korean"}


def lang_name(code: str) -> str:
    """Map a BCP-47 code to Qwen3-TTS's language name; unknown → auto."""
    return _LANGS.get(code, "auto")


def pcm16_bytes(audio: np.ndarray) -> bytes:
    """Float audio in [-1, 1] → 16-bit little-endian PCM bytes (clipped)."""
    clipped = np.clip(np.asarray(audio, dtype=np.float32), -1.0, 1.0)
    return np.round(clipped * 32767.0).astype("<i2").tobytes()
