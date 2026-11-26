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


TOKENS_PER_SECOND = 12.5  # Qwen3-TTS 12 Hz codec


def _is_cjk(c: str) -> bool:
    o = ord(c)
    return 0x3000 <= o <= 0x9FFF or 0xF900 <= o <= 0xFAFF or 0xFF00 <= o <= 0xFFEF or 0xAC00 <= o <= 0xD7AF


def max_tokens_for(text: str) -> int:
    """Cap generation length from the text, so the model cannot run away.

    The library default (2048 tokens ≈ 164 s) let short fragments loop for
    seconds. Expected speech ≈ 0.28 s per CJK char, 0.075 s per other
    character; we allow twice that plus one second.
    """
    cjk = sum(1 for c in text if _is_cjk(c))
    other = sum(1 for c in text if not c.isspace() and not _is_cjk(c))
    expected = 0.6 + 0.28 * cjk + 0.075 * other
    return int((2 * expected + 1.0) * TOKENS_PER_SECOND + 0.999)


def bearer_ok(header: str | None, token: str) -> bool:
    """Constant-time check of an `Authorization: Bearer <token>` header."""
    import hmac

    if not token or not header or not header.startswith("Bearer "):
        return False
    return hmac.compare_digest(header[len("Bearer ") :].encode(), token.encode())


def path_within(path: str, root: str) -> bool:
    """True when `path` resolves (symlinks included) to a file inside `root`."""
    import os

    real, base = os.path.realpath(path), os.path.realpath(root)
    return os.path.commonpath([real, base]) == base and real != base
