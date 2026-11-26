"""Easy Meeting voice-clone sidecar.

Loads Qwen3-TTS (mlx-audio) once, then serves on 127.0.0.1:
Every request needs `Authorization: Bearer $EM_VOICE_TOKEN` (random per launch),
so browser pages and other local processes cannot use the cloned voice.

  GET  /health                         200 when a voice is set, 409 when not
  POST /voice {"wav_path", "ref_text"} set the reference voice (warms up)
  POST /tts   {"text", "lang"}         chunked PCM16 LE mono 24 kHz

Single-threaded on purpose: MLX work stays on the thread that loaded the model.
Prints "READY <port>" on stdout once listening.
"""

import argparse
import json
import os
import sys
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

import numpy as np

from voicecore import bearer_ok, lang_name, max_tokens_for, path_within, pcm16_bytes

DEFAULT_MODEL = "mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit"


class Engine:
    def __init__(self, model_id: str):
        from mlx_audio.tts.utils import load_model

        self.model = load_model(model_id)
        self.sample_rate = self.model.sample_rate
        self.ref = None  # (wav_path, ref_text)

    def set_voice(self, wav_path: str, ref_text: str):
        if not os.path.isfile(wav_path):
            raise FileNotFoundError(wav_path)
        self.ref = (wav_path, ref_text)
        # Warm-up: the first generation for a reference is slow (encoding + compile).
        for _ in self.stream("Hello.", "en"):
            pass

    def stream(self, text: str, lang: str):
        wav_path, ref_text = self.ref
        for r in self.model.generate(
            text=text,
            ref_audio=wav_path,
            ref_text=ref_text,
            lang_code=lang_name(lang),
            max_tokens=max_tokens_for(text),
            stream=True,
            streaming_interval=0.5,
        ):
            yield pcm16_bytes(np.array(r.audio))


def make_handler(engine: Engine, token: str, voice_dir: str):
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def _authorized(self) -> bool:
            if bearer_ok(self.headers.get("Authorization"), token):
                return True
            self._json(401, {"error": "unauthorized"})
            return False

        def log_message(self, *_):
            pass

        def _json(self, code: int, obj):
            body = json.dumps(obj).encode()
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _body(self):
            n = int(self.headers.get("Content-Length", "0"))
            return json.loads(self.rfile.read(n) or b"{}")

        def do_GET(self):
            if not self._authorized():
                return
            if self.path == "/health":
                self._json(200 if engine.ref else 409, {"voice": engine.ref is not None})
            else:
                self._json(404, {"error": "not found"})

        def do_POST(self):
            if not self._authorized():
                return None
            try:
                req = self._body()
            except ValueError:
                return self._json(400, {"error": "bad json"})
            if self.path == "/voice":
                if not path_within(str(req.get("wav_path", "")), voice_dir):
                    return self._json(403, {"error": "wav_path must be inside the voice folder"})
                try:
                    engine.set_voice(req["wav_path"], req["ref_text"])
                except Exception as e:  # noqa: BLE001 - report any load failure to the app
                    return self._json(400, {"error": str(e)})
                return self._json(200, {"ok": True})
            if self.path == "/tts":
                if not engine.ref:
                    return self._json(409, {"error": "no voice enrolled"})
                text = (req.get("text") or "").strip()
                if not text:
                    return self._json(400, {"error": "empty text"})
                self.send_response(200)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Transfer-Encoding", "chunked")
                self.end_headers()
                try:
                    for chunk in engine.stream(text, req.get("lang", "auto")):
                        self.wfile.write(f"{len(chunk):x}\r\n".encode() + chunk + b"\r\n")
                        self.wfile.flush()
                    self.wfile.write(b"0\r\n\r\n")
                except (BrokenPipeError, ConnectionResetError):
                    pass  # client cancelled: stop generating
                return None
            return self._json(404, {"error": "not found"})

    return Handler


def _exit_when_parent_closes_stdin():
    """The app holds our stdin open; EOF means it died (even if force-killed)."""
    while sys.stdin.buffer.read(4096):
        pass
    os._exit(0)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=0)
    ap.add_argument("--model", default=os.environ.get("EM_VOICE_MODEL", DEFAULT_MODEL))
    ap.add_argument("--voice-dir", required=True, help="only reference files inside it are accepted")
    ap.add_argument("--voice-wav")
    ap.add_argument("--ref-text-file")
    ap.add_argument("--watch-stdin", action="store_true", help="exit when stdin closes")
    args = ap.parse_args()
    token = os.environ.get("EM_VOICE_TOKEN", "")
    if len(token) < 32:
        sys.exit("EM_VOICE_TOKEN (>= 32 chars) is required")
    if args.watch_stdin:
        threading.Thread(target=_exit_when_parent_closes_stdin, daemon=True).start()

    print("LOADING", flush=True)
    engine = Engine(args.model)
    if args.voice_wav and args.ref_text_file and path_within(args.voice_wav, args.voice_dir):
        with open(args.ref_text_file, encoding="utf-8") as f:
            engine.set_voice(args.voice_wav, f.read().strip())

    server = HTTPServer(("127.0.0.1", args.port), make_handler(engine, token, args.voice_dir))
    print(f"READY {server.server_address[1]}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    sys.exit(0)


if __name__ == "__main__":
    main()
