# Easy Meeting

**Cross-language meetings on your Mac.** Speak your language; people in Zoom, Google Meet or
Microsoft Teams hear theirs, in your own voice or a system voice. What they say appears as live
subtitles in your language.

[Bahasa Indonesia](README.id.md)

- **Local-first.** Dictation, translation and speech run on your Mac with Apple's on-device
  features and a local voice model. No account, no API key, no cost.
- **Cloud when you want it.** Pick a provider per stage (Gemini, OpenAI, DeepL, ElevenLabs, a
  local LLM, or any OpenAI-compatible server) with your own API key. Nothing is sent without
  your consent, private mode forces everything local, and any cloud failure falls back to local
  so the meeting never goes silent.
- **No meeting bot.** Meeting apps just see a microphone.

> Status: pre-release (0.x). Built and tested on macOS 27 with Apple Silicon. See
> [docs/requirements](docs/requirements/) for the full specification and roadmap.

## How it works

```
You speak ─▶ Apple dictation ─▶ translation ─▶ your voice / system voice ─▶ BlackHole ─▶ meeting app
Meeting app audio ─▶ process tap ─▶ Apple dictation ─▶ translation ─▶ subtitles on your screen
```

Each arrow can run locally or on a cloud provider you choose (AI models screen).

## Requirements

- macOS 27 or newer on Apple Silicon.
- [BlackHole 2ch](https://existential.audio/blackhole/) virtual microphone: `brew install blackhole-2ch`.
- Apple Translate languages downloaded: System Settings → General → Language & Region →
  Translation Languages.
- Headphones, so participants' voices from your speakers are not translated back.

## Use it in a meeting

1. In Zoom, Meet or Teams, choose **BlackHole 2ch** as the microphone.
   - Zoom: Settings → Audio → Microphone
   - Google Meet: ⋮ → Settings → Audio → Microphone
   - Teams: Settings → Devices → Microphone
2. In Easy Meeting, pick **my language** and **their language**, then **Start**.
3. Choose what participants hear:

| Mode | Participants hear |
|---|---|
| **Voice** | Only the translation, in your cloned voice or a system voice. Your original voice is not sent. |
| **Text** | Your original voice. Translations appear only on your screen. |
| **Original** | Your original voice, untranslated. |

4. Turn on **Participant subtitles** to see what others say in your language. macOS asks for the
   **System Audio Recording** permission the first time.

While Easy Meeting runs, your mic is passed through to BlackHole when no session is active, so the
meeting never goes silent (you can turn this off in Devices). Closing the window keeps the app in
the menu bar.

### Hotkeys (change them in Settings → Hotkeys)

| Keys | Action |
|---|---|
| ⌃⌥S | Start / stop the session |
| ⌃⌥1 / ⌃⌥2 / ⌃⌥3 | Original / Text / Voice mode |
| ⌃⌥M | Mute (nothing is sent) |
| ⌃⌥X | Cancel translated speech |
| ⌃⌥L | Switch my language (main ↔ second) |
| ⌃⌥P | Private mode (everything local) |
| ⌃⌥H / ⌃⌥O | Show or hide the overlay / overlay click-through |

## Your own voice

On the **Voice** screen, activate the voice engine (one-time download of about 4 GB: the
Qwen3-TTS model and its Python runtime), agree to the voice-clone rules, and read a short script
for 10–25 seconds. The recording never leaves your Mac. Until the engine is ready, translations use
the system voice.

**Clone only your own voice, and tell participants they hear an AI voice.** See
[docs/ETHICS.md](docs/ETHICS.md) for suggested announcements.

## Privacy

Easy Meeting has no servers and no telemetry. With the Offline profile, no network connection is
made during a session. Cloud providers receive data only for the stages you assign to them, directly
from your Mac with your key. Details: [PRIVACY.md](PRIVACY.md).

The overlay is hidden from screen sharing by default. Check it once in your meeting app, because
some screen-capture paths in macOS can ignore this.

## Known limitations

- Phrase by phrase, not word by word: in Live pace, speech is one phrase behind you.
- Apple dictation gives no punctuation for Indonesian; a final period is added before translating.
- Dictation models for a language are downloaded by macOS on first use; this needs internet once.
- Participants are not told apart: everything from the meeting app is "Them".

## Contributing

Build instructions, tests and guidelines are in [CONTRIBUTING.md](CONTRIBUTING.md). Security
issues: [SECURITY.md](SECURITY.md).

## License

[Apache-2.0](LICENSE). BlackHole is installed separately and is licensed under GPL-3.0.
