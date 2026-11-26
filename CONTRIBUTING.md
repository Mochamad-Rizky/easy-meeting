# Contributing to Easy Meeting

Thanks for helping. This guide covers building from source, running tests, and how changes are
reviewed. Product and UI decisions live in [`docs/requirements/`](docs/requirements/); please read
the relevant section before starting larger work, and reference requirement IDs (for example
`FR-OUT-4`) in issues and pull requests.

## Requirements

| Tool | Version | Notes |
|---|---|---|
| macOS | 27 or newer, Apple Silicon | The Swift helper targets the macOS 27 SDK. Built with SDK 26, Apple Translation reports installed languages as `notInstalled`. |
| Xcode | 27.x | Provides Swift 6.4 and the SDK. |
| Rust | pinned in `rust-toolchain.toml` | Installed automatically by `rustup`. |
| Node.js | pinned in `.nvmrc` | `nvm use` or `fnm use`. |
| uv | 0.12+ | Only for the voice-clone sidecar (`brew install uv`). |
| BlackHole 2ch | any | Only to try the full audio route (`brew install blackhole-2ch`). |

## Build and run

```bash
npm install
npm run tauri dev      # builds the Swift helper, starts Vite and the app
```

Two windows open: the control window and the transparent overlay. When run through
`npm run tauri dev`, macOS attributes microphone permission to your terminal app.

### API keys in development

Release builds store cloud provider keys in the macOS Keychain. Unsigned development builds
change their code signature on every rebuild, which would make the Keychain prompt each time, so
debug builds store keys as owner-only files in
`~/Library/Application Support/dev.easymeeting.app/dev-secrets/` instead. Use test keys there.

## Project layout

| Path | What it is |
|---|---|
| `crates/em-core` | Device-free core: PCM, resampler, mode router, mixer, Apple helper client, clone client and queue. Everything here must be unit-testable without audio hardware. |
| `src-tauri` | Tauri app: audio devices (cpal), session orchestration, commands, hotkeys, windows. |
| `apple-helper` | Swift helper process: Apple dictation, Apple Translation, system voices. JSON lines over stdin/stdout. |
| `sidecar/voice` | Python voice-clone server (Qwen3-TTS via mlx-audio), HTTP on `127.0.0.1` with a per-launch token. |
| `ui` | React + TypeScript: control window and overlay. |
| `docs/requirements` | Product, UI/UX and open-source requirements. |

## Tests

All of these must pass before a pull request is merged; CI runs them too.

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npx tsc --noEmit
npm test
(cd apple-helper && swift test)
(cd sidecar/voice && uv run python -m pytest -q)
```

Tests that need real hardware, system permissions, or large models are marked `#[ignore]` and are
run manually, for example the real Apple helper end-to-end test:

```bash
cargo test -p em-core --test apple_helper_fake -- --ignored --nocapture
```

Code that depends on external input (devices, child processes, files, network) must not `unwrap()`
outside tests. Cloud provider code is tested against local fake HTTP/WebSocket servers; never put
real API keys in tests or CI.

## Commits and pull requests

- Use [Conventional Commits](https://www.conventionalcommits.org/): `feat(ui): …`, `fix(core): …`,
  `docs: …`. The changelog is generated from them.
- Keep pull requests focused. Explain *why* in the description and list the requirement IDs.
- UI changes must meet the Definition of Done in
  [`docs/requirements/02-ui-ux-spec.md` §11](docs/requirements/02-ui-ux-spec.md), including
  before/after screenshots in light and dark mode.
- New user-facing strings go through i18n in both Indonesian and English.

## Adding a language or a provider

See `docs/requirements/03-open-source-readiness.md` §8 (providers) and §9 (languages).

## Code of conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md). By participating you agree to
uphold it.
