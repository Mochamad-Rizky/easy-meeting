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
