# Security Policy

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Report privately through GitHub: **Security → Report a vulnerability** on this repository
(GitHub Private Vulnerability Reporting). If that is unavailable, email
moch.rizky.cahya@gmail.com with the subject `[easy-meeting security]`.

Include the affected version, macOS version, steps to reproduce, and the impact you expect.
You will get an acknowledgement within 7 days and a status update at least every 14 days
until the issue is resolved. Credit is given in the release notes unless you prefer otherwise.

## Scope

In scope:
- The local voice-clone sidecar (HTTP on `127.0.0.1`, per-launch bearer token).
- The Swift helper process and its stdin/stdout protocol.
- Storage of voice recordings, transcripts, settings, and cloud provider API keys (macOS Keychain).
- Communication with cloud providers chosen by the user (TLS, host allowlist, key handling).
- Tauri webview configuration (CSP, capabilities, IPC commands).
- Release artifacts (code signing, notarization, update manifests).

Out of scope:
- Vulnerabilities in macOS, BlackHole, or third-party cloud providers themselves
  (report those to their vendors).
- Attacks that require an already-compromised user account on the same Mac.
