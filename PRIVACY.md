# Privacy

Easy Meeting is **local-first**. The project has **no servers**, no accounts, and no telemetry.

## What is processed, and where

| Data | Where it is processed | Where it is stored |
|---|---|---|
| Your microphone audio | On your Mac (Apple on-device dictation), or a cloud provider **only if you select one** | Not stored |
| Meeting participants' audio (subtitles) | On your Mac, or a cloud provider **only if you select one** | Not stored |
| Transcripts and translations | On your Mac, or a cloud provider **only if you select one** | In memory; written to disk only when you export, or when you turn on transcript history |
| Your voice recording for cloning | On your Mac (local Qwen3-TTS) | `~/Library/Application Support/dev.easymeeting.app/voice/` |
| Cloud provider API keys | — | macOS Keychain |
| Settings | — | `~/Library/Application Support/dev.easymeeting.app/settings.json` |
| Logs (no speech text by default) | — | `~/Library/Logs/dev.easymeeting.app/` |

## Network connections

Easy Meeting connects to the network only in these cases, each started by you:

1. **Downloading local models** (for example the voice-clone model from Hugging Face and its
   Python packages from PyPI) when you install the voice engine.
2. **Checking for updates**, only if you turn it on. This downloads a signed release manifest from
   GitHub and sends nothing about you.
3. **Cloud providers you choose** (for example Google Gemini, OpenAI, DeepL, ElevenLabs). Audio or
   text for the pipeline stages you assigned to that provider is sent **directly from your Mac to
   that provider** using **your own API key**. It never passes through a server run by this
   project. The provider's own privacy policy and terms apply; the app links to them before you
   use a provider for the first time.

With the **Offline** profile or **Private mode**, no network connection is made during a session,
even if API keys are saved.

## The website

The project website is a static site. It does not use tracking cookies or third-party trackers.
If visitor statistics are enabled, they are cookieless and aggregated.

## Deleting your data

Settings → Privacy & data → **Delete all data** removes voice recordings, downloaded models,
transcript history, logs, settings, and saved API keys. To remove everything manually, delete the
folders listed above and the `Easy Meeting` items in Keychain Access.
