import numpy as np

from voicecore import lang_name, pcm16_bytes


def test_pcm16_bytes_clips_and_little_endian():
    out = pcm16_bytes(np.array([0.0, 2.0, -2.0, 0.5], dtype=np.float32))
    samples = np.frombuffer(out, dtype="<i2").tolist()
    assert samples == [0, 32767, -32767, 16384]


def test_lang_name_maps_codes():
    assert lang_name("ja") == "japanese"
    assert lang_name("en") == "english"
    assert lang_name("id") == "auto"
    assert lang_name("xx") == "auto"


def _secs(tokens):
    return tokens / 12.5  # Qwen3-TTS 12 Hz codec: 12.5 tokens per second of audio


def test_max_tokens_stops_runaway_on_short_text():
    # "資料を" once ran away to 12.7 s; normal speech is ~0.8 s.
    from voicecore import max_tokens_for

    assert _secs(max_tokens_for("資料を")) < 4.5
    assert _secs(max_tokens_for("OK")) < 3.0


def test_max_tokens_leaves_room_for_normal_speech():
    from voicecore import max_tokens_for

    # observed normal durations (seconds) with margin 1.5x
    for text, normal in [
        ("明日の朝、資料をお送りいたします。", 4.32),
        ("はい、お時間をありがとうございます。", 3.04),
        ("Thank you for your time.", 2.4),
        ("承知いたしました。", 2.2),
    ]:
        assert _secs(max_tokens_for(text)) >= normal * 1.5, text


def test_bearer_ok_requires_exact_token():
    from voicecore import bearer_ok

    assert bearer_ok("Bearer s3cret", "s3cret")
    assert not bearer_ok("Bearer s3cret2", "s3cret")
    assert not bearer_ok("s3cret", "s3cret")
    assert not bearer_ok(None, "s3cret")
    assert not bearer_ok("Bearer ", "")


def test_path_within_rejects_escape(tmp_path):
    from voicecore import path_within

    root = tmp_path / "voice"
    root.mkdir()
    inside = root / "reference.wav"
    inside.write_bytes(b"x")
    outside = tmp_path / "secret.wav"
    outside.write_bytes(b"x")
    (root / "link.wav").symlink_to(outside)
    assert path_within(str(inside), str(root))
    assert not path_within(str(outside), str(root))
    assert not path_within(str(root / ".." / "secret.wav"), str(root))
    assert not path_within(str(root / "link.wav"), str(root))
    assert not path_within(str(root), str(root))
