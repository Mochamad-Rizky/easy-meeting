# Easy Meeting — Design & Requirements

Tanggal: 2026-11-25 · Status: disetujui untuk dikerjakan (rev. 2 — provider cloud = Gemini)

## 1. Intent

Aplikasi desktop (macOS) yang menemani meeting online (Zoom, Google Meet, Microsoft Teams) dengan orang yang beda bahasa.

- **Mereka ngomong** (mis. Jepang/Inggris) → muncul **subtitle live** di layar, sudah diterjemahkan ke bahasa saya.
- **Saya ngomong** (Indonesia, atau Inggris) → yang mereka dengar adalah **bahasa mereka**, sebisa mungkin dengan **suara saya sendiri**, lewat mic virtual yang dipilih di aplikasi meeting.

**Why:** pemilik (pengguna tunggal) sering meeting dengan orang asing (contoh utama: klien Jepang) dan ingin bisa ngobrol dua arah tanpa penerjemah, memanfaatkan fitur translate bawaan sistem (offline) dan Gemini (cloud).

**Pengguna:** satu orang, di Mac miliknya sendiri. Bukan produk publik (v1).

## 2. Goals

1. Subtitle live + terjemahan untuk suara lawan bicara dari Zoom / Meet (Chrome) / Teams, tanpa bot yang ikut join meeting.
2. Ucapan saya diterjemahkan dan diputar sebagai suara ke meeting.
3. Setiap arah punya mode **offline** (fitur Apple + model lokal) dan **cloud** (Gemini API), bisa dipilih.
4. Bahasa fleksibel per sesi: "Bahasa mereka" dan "Bahasa saya" (minimal: Indonesia, Inggris, Jepang).
5. Inti aplikasi ditulis dengan **Rust**.

## 3. Non-goals (v1)

- Windows / Linux.
- Bot yang join meeting, atau integrasi API Zoom/Teams/Meet.
- Membedakan beberapa pembicara di pihak mereka (semua suara dari meeting = "Mereka").
- Ringkasan / notulen meeting otomatis.
- Driver mic virtual buatan sendiri (v1 pakai BlackHole; lihat §6.4).
- Distribusi publik (notarization, auto-update, installer).
- Provider cloud selain Gemini (ElevenLabs, Claude, dll.) — arsitektur provider tetap mengizinkan ditambah nanti.

## 4. Anti-goals (gagal walaupun "jalan")

- **Suara asli saya bocor** ke meeting saat mode Voice aktif.
- **Data audio/teks terkirim ke cloud** padahal mode offline dipilih.
- **Jeda terlalu lama** (> ~4 detik setelah saya selesai bicara) sampai percakapan tidak bisa jalan.
- **Feedback loop:** suara mereka dari speaker tertangkap mic saya → diterjemahkan → dikirim balik.
- Clone suara orang lain. Fitur clone hanya untuk suara pemilik sendiri.
- **API key bocor** ke repo, log, atau UI.

## 5. Constraints & fakta yang sudah dicek

Mac target: macOS 27.2, Apple Silicon (M4 Max, 36 GB). Toolchain: Rust 1.94, Swift 6.4, `uv`. Zoom, Teams, Chrome terpasang. **BlackHole belum terpasang.**

### 5.1 Apple (offline)

| Fitur | Status di Mac ini |
|---|---|
| Apple Translation | `id`, `ja`, `en` didukung; pasangan id↔ja, id↔en, en↔ja **sudah terinstall**. |
| `SpeechTranscriber` (on-device, streaming) | **ja-JP dan en-\*** saja. **Tidak ada Indonesia.** |
| `SFSpeechRecognizer` id-ID | Server-based saja → tidak dipakai untuk offline. |
| `AVSpeechSynthesizer` | Ada suara sistem id (Damayanti), ja (Kyoko, dll.), en. |

→ STT offline bahasa Indonesia harus pakai **Whisper** (`whisper-rs`, Metal).
→ Translation & SpeechTranscriber hanya bisa dipanggil dari Swift → perlu **helper Swift**.

### 5.2 Gemini (cloud) — diuji dengan API key pemilik

API key disimpan di **macOS Keychain** (service `easy-meeting`, account `gemini_api_key`). Tidak boleh di-hardcode atau di-commit.

| Model | Fungsi | Hasil uji |
|---|---|---|
| `gemini-3.5-live-translate-preview` | **Speech-to-speech translation realtime** via Live API (WebSocket). Input PCM16 mono 16 kHz (chunk 100 ms), output PCM16 mono 24 kHz. Bahasa sumber auto-detect, target via `translationConfig.targetLanguageCode`. Transkrip input & output ikut dikirim. Output meniru suara pembicara ("voice replication", kadang tidak konsisten). Preview, 70+ bahasa termasuk id/ja/en. | id→ja jalan; terjemahan keluar **sambil bicara** (per frasa), sopan (「お時間をありがとうございます」「書類をお送りします」). Audio pertama ~3 detik dari mulai bicara. |
| `gemini-3.8-flash-tts` / `gemini-3.8-flash-lite-tts` | TTS, streaming (`streamGenerateContent`), PCM 24 kHz. Mendukung **voice replication**: `POST /v1beta/voices` dengan klip 10–30 dtk + rekaman pernyataan consent → `voice_...` id (butuh Paid Tier 1+). | Audio pertama ~1,2–1,4 dtk untuk 1 kalimat Jepang. |
| `gemini-3.5-transcribe-live` | STT realtime (Live API). | Belum diuji. |
| `gemini-3.5-flash` (dll.) | LLM teks — bisa untuk terjemahan teks dengan konteks/keigo. | Belum diuji. |

Catatan: voice id hasil replication **tidak** bisa dipakai di Live Translate (hanya di model TTS).

### 5.3 Platform
- Menangkap audio aplikasi meeting: **Core Audio process tap** (macOS 14.2+), per-proses.
- Mic virtual: tidak ada API resmi tanpa driver HAL → v1 pakai **BlackHole 2ch** (`brew install blackhole-2ch`).
- Minimum OS: macOS 26, Apple Silicon only.

## 6. Arsitektur

### 6.1 Approaches yang dipertimbangkan

| | Approach | Trade-off |
|---|---|---|
| **A (dipilih)** | **Tauri v2**: Rust core + UI web (React/TS) + helper Swift untuk API Apple + sidecar Python opsional untuk clone suara offline | Rust jadi inti (pipeline, audio, Gemini client, state). Overlay transparan/always-on-top didukung Tauri. Pemilik familiar React. Biaya: Rust + Swift + TS. |
| B | Rust murni (egui / Slint) | Satu binary, tapi overlay & settings lebih banyak kerja; tetap butuh Swift. |
| C | App Swift native + library Rust | Integrasi Apple paling mulus, tapi inti bergeser ke Swift — bertentangan dengan "pakai Rust". |

Untuk jalur cloud outgoing, dua desain dipertimbangkan:

| | Jalur cloud outgoing | Trade-off |
|---|---|---|
| **1 (default)** | **Gemini Live Translate** (speech→speech langsung) | Satu WebSocket, terjemahan simultan (tidak menunggu kalimat selesai), meniru suara saya tanpa enrollment. Preview; suara kadang tidak konsisten; tidak bisa diberi instruksi gaya bahasa. |
| 2 (opsi) | Kaskade: STT → terjemahan teks → **Gemini TTS dengan replicated voice** | Suara lebih konsisten (hasil enrollment), terjemahan bisa diatur (keigo, glosarium). Menunggu akhir kalimat → jeda lebih panjang; butuh enrollment + Paid Tier 1. |

### 6.2 Komponen

```
┌──────────────────────── Tauri App (Rust core) ────────────────────────┐
│  Audio In (them) ◀── process tap Zoom/Teams/Chrome                     │
│  Audio In (me)   ◀── mic fisik (voice-processing IO / cpal)            │
│                                                                        │
│  Session Orchestrator  (per arah: Incoming, Outgoing)                  │
│     ├─ Engine "Cloud Live":  GeminiLiveTranslate (WebSocket)           │
│     └─ Engine "Cascade":     STT → Translate → TTS (provider traits)   │
│          STT:  AppleSpeech* (ja/en) | Whisper (whisper-rs)             │
│          MT:   AppleTranslation*    | Gemini text                      │
│          TTS:  AppleSystemVoice*    | GeminiTTS (+replicated voice)    │
│                | LocalClone** (CosyVoice 2)                            │
│                                                                        │
│  Audio Out ──▶ BlackHole 2ch (dipilih sebagai mic di Zoom/Meet/Teams)  │
│  Audio Out ──▶ headphone (monitor, opsional dubbing incoming)          │
│  Event bus ──▶ UI (React): overlay subtitle + panel kontrol            │
│  Secrets ───▶ macOS Keychain                                           │
└────────────────────────────────────────────────────────────────────────┘
 *  via helper Swift     ** via sidecar Python (uv) — milestone terakhir
```

### 6.3 Incoming (mereka → saya)

`audio aplikasi meeting → engine → subtitle overlay`

- **Offline:** process tap → AppleSpeech (bahasa mereka; Whisper jika tidak didukung) → AppleTranslation → overlay. Partial transcript tampil cepat, lalu baris final + terjemahan.
- **Cloud:** process tap → GeminiLiveTranslate (target = bahasa saya). `inputTranscription` = teks asli, `outputTranscription` = terjemahan → overlay. Audio terjemahan **dibuang** secara default; opsi "dubbing" memutarnya di headphone.

### 6.4 Outgoing (saya → mereka)

- **Cloud (default jika key ada):** mic → GeminiLiveTranslate (target = bahasa mereka, `echoTargetLanguage=false`) → audio ke BlackHole; transkrip ke overlay.
- **Offline:** mic → VAD (akhir kalimat) → Whisper (bahasa saya) → AppleTranslation → TTS (AppleSystemVoice; nanti LocalClone) → BlackHole.
- **Cascade cloud (opsi):** sama seperti offline tapi TTS = GeminiTTS dengan replicated voice.

Mode outgoing (ganti kapan saja, juga via hotkey global):
1. **Off / Passthrough** — mic asli diteruskan ke BlackHole tanpa terjemahan.
2. **Text** — mic asli tetap diteruskan **dan** terjemahan tampil di panel + tombol copy. Tidak ada TTS. *(Keputusan saya.)*
3. **Voice** — terjemahan diputar ke BlackHole; mic asli **tidak** diteruskan.

- Default: Voice, otomatis (tanpa tombol). Preview teks **display-only** — tidak menunggu persetujuan. Hotkey **cancel** menghentikan audio yang sedang/akan diputar; hotkey **mute terjemahan**. *(Keputusan saya.)*
- **Bahasa saya** tetap per sesi (hotkey toggle id ↔ en). Di jalur Whisper bahasanya dikunci. Jika bahasa saya = bahasa mereka → otomatis Passthrough. *(Keputusan saya.)*
- Sebelum BlackHole terpasang, user tetap memakai mic fisik di Zoom dan hanya mode Text yang tersedia.

### 6.5 Mic virtual
- App menulis audio ke **BlackHole 2ch**; user memilih "BlackHole 2ch" sebagai mic di Zoom/Meet/Teams.
- First run: cek BlackHole; jika tidak ada, tampilkan instruksi install.
- Opsi "monitor": dengar audio yang dikirim (volume rendah) di headphone.
- v2 (di luar scope): driver AudioServerPlugIn sendiri.

### 6.6 Voice enrollment (untuk cascade)
- Halaman "Suara Saya": rekam klip 10–30 detik + rekaman pernyataan consent (teks resmi Google, dalam bahasa yang dipilih).
- Disimpan lokal di `~/Library/Application Support/EasyMeeting/voice/`.
- Cloud: dengan konfirmasi eksplisit, upload ke `POST /v1beta/voices` → simpan `voice_...` id.
- Offline (milestone terakhir): klip referensi untuk CosyVoice.

### 6.7 Echo / feedback loop
- Audio mereka diambil dari process tap, bukan mic.
- Mic diproses dengan voice-processing IO macOS (echo cancellation) bila memungkinkan; app memperingatkan jika output = speaker internal (**disarankan headphone**).
- Audio yang app putar sendiri tidak pernah masuk ke input engine outgoing.

### 6.8 Gemini Live session
- Satu sesi WebSocket per arah. Simpan `sessionResumptionUpdate.newHandle` dan reconnect otomatis bila putus / mendekati batas sesi.
- Audio dikirim dalam chunk 100 ms, PCM16 16 kHz (resample dari device rate).
- Jika WebSocket gagal → fallback ke engine offline + notifikasi.

## 7. UI

### 7.1 Overlay subtitle
Jendela tipis, transparan, always-on-top, bisa digeser/resize, default di bawah layar. Click-through opsional.

```
┌────────────────────────────────────────────────────────────────┐
│ 🇯🇵 Mereka   この件は来週までに確認します                        │
│             Hal ini akan kami cek sebelum minggu depan.        │
│ 🇮🇩 Saya     Baik, saya tunggu kabarnya.  → 承知しました… 🔊      │
│ ● live  ja⇄id  |  in: Cloud  out: Voice (Cloud)  |  1.8s       │
└────────────────────────────────────────────────────────────────┘
```

### 7.2 Panel kontrol
- Sumber audio: Zoom / Teams / Chrome (Meet).
- Bahasa mereka, bahasa saya.
- Engine per arah: Offline / Cloud (Gemini Live) / Cascade cloud.
- Mode outgoing: Off / Text / Voice + hotkey.
- Status: izin, BlackHole, model Whisper, API key valid, koneksi.
- Transcript sesi + export `.md`.
- Settings: API key (Keychain), device output, monitor volume, dubbing incoming on/off.

### 7.3 Onboarding (first run)
Izin mikrofon → izin rekam audio sistem → izin speech recognition → install BlackHole → API key Gemini (opsional) → unduh model Whisper (opsional) → voice enrollment (opsional).

## 8. Non-functional requirements

| Item | Target |
|---|---|
| Subtitle incoming (teks asli) | < 1,5 detik dari ucapan |
| Terjemahan incoming | < 2,5 detik dari ucapan (cloud: streaming per frasa) |
| Outgoing cloud (Live Translate) | audio mulai < 3 detik dari mulai bicara |
| Outgoing offline | audio mulai < 4 detik setelah kalimat selesai |
| Privasi | Mode offline: nol request jaringan. Transcript lokal, disimpan hanya saat export. |
| Secrets | API key hanya di Keychain; tidak pernah di log/UI (tampil ter-mask). |
| Stabilitas | Crash helper Swift / sidecar / WebSocket tidak mematikan app; restart / reconnect otomatis. |

## 9. Milestones

1. **M1 — Fondasi + Outgoing Cloud:** app Tauri, Keychain, capture mic, BlackHole output, GeminiLiveTranslate outgoing (Voice/Text/Off), overlay menampilkan transkrip saya. *Nilai: sudah bisa ngomong Indonesia → mereka dengar Jepang.*
2. **M2 — Incoming Cloud:** process tap app meeting → GeminiLiveTranslate → subtitle.
3. **M3 — Incoming Offline:** helper Swift (AppleSpeech + AppleTranslation) → subtitle.
4. **M4 — Outgoing Offline:** Whisper → AppleTranslation → AppleSystemVoice → BlackHole.
5. **M5 — Suara saya (cascade):** enrollment + GeminiTTS replicated voice; terjemahan teks Gemini dengan konteks/keigo.
6. **M6 — Clone offline:** sidecar CosyVoice 2.

Tiap milestone harus bisa dipakai sendiri di meeting sungguhan.

## 10. Diserahkan ke builder

- Pembagian Rust vs Swift (helper proses terpisah via IPC, atau static lib), dan apakah process tap dipanggil dari Rust (`objc2`) atau Swift.
- Library VAD, resampler, dan crate audio.
- State management frontend.
- Protokol IPC sidecar Python dan bundling model.
- Struktur workspace Cargo.

## 11. Addendum (2026-11-26) — Voice clone offline (dipercepat dari M6)

**Keputusan pemilik:** jalur B (offline). Akun Gemini masih Free Tier → `POST /v1beta/voices` ditolak 403 ("requires Paid Quota Tier 1"), jadi Gemini TTS clone (jalur A) ditunda.

**Spike (Mac M4 Max):**
| Model | Audio pertama (warm) | Waktu buat ~4 dtk audio | Catatan |
|---|---|---|---|
| CosyVoice 2 (PyTorch, CPU/MPS) | 5,8–10 dtk | 20–26 dtk | Lebih lambat dari realtime, durasi output ngelantur → **ditolak** |
| **Qwen3-TTS 0.6B Base 8-bit (mlx-audio)** | **0,18 dtk** | **~1,1 dtk** | Ja/En didukung, clone dari audio + transkripnya. ~3,7 GB model + ~0,5 GB env → **dipilih** |

**Alur:** Gemini Live Translate tetap menerjemahkan (simultan). Bila *sumber suara* = "Suara saya", audio Gemini dibuang; `outputTranscription` dikumpulkan per kalimat (。．！？.!? / turnComplete / jeda 600 ms) → sidecar Qwen3-TTS (lokal) → PCM 24 kHz → mixer → BlackHole. Jika sidecar belum siap/gagal → otomatis pakai audio Gemini + peringatan.

**Sidecar:** `sidecar/voice/` (uv, Python 3.12, mlx-audio). HTTP lokal `127.0.0.1:<port acak>`, satu permintaan sekaligus. `GET /health`, `POST /voice {wav_path, ref_text}`, `POST /tts {text, lang}` → body PCM16 LE mono 24 kHz di-stream. Dijalankan aplikasi saat dibutuhkan, dimatikan saat aplikasi keluar.

**Enrollment:** halaman "Suara Saya" merekam ±10–15 dtk membaca naskah (default Inggris — bahasa yang didukung model; opsi Indonesia), disimpan `~/Library/Application Support/dev.easymeeting.app/voice/reference.wav` + `reference.txt`. Data suara tidak pernah keluar dari Mac.

**Cancel:** ⌃⌥X / mute / keluar dari Voice juga membuang antrean kalimat clone dan menghentikan sintesis yang sedang berjalan.

## 12. Addendum (2026-11-26) — Gemini dihapus, semua jalur bawaan Apple

**Keputusan pemilik:** hapus Gemini sepenuhnya; pakai fitur sistem macOS.

**Fakta terukur (Mac pemilik):**
- `DictationTranscriber` (SpeechAnalyzer, macOS 26) mendukung **id-ID** on-device (aset `assistant.id_ID` terunduh). Transkrip kalimat uji 100% akurat. (`SpeechTranscriber` memang tanpa Indonesia — koreksi atas §5.1.)
- Streaming: hasil sementara ~0,1 dtk di belakang ucapan, **tapi tidak memfinalkan sendiri saat jeda** → helper mendeteksi hening (RMS, 600 ms) lalu memanggil `analyzer.finalize(through:)` → final 0,35–0,45 dtk setelah kalimat selesai. Tanda baca tidak diberikan untuk id-ID.
- Apple Translation `TranslationSession(installedSource:target:)` dari proses CLI: 0,27–0,6 dtk/kalimat, Jepang sopan.
- `AVSpeechSynthesizer.write` dari CLI: PCM Float32 22,05 kHz; suara pertama 0,3–0,8 dtk (Kyoko/Samantha).

**Alur baru (seluruhnya offline):** mic → engine → PCM16 16 kHz → **helper Swift** (Dikte Apple + deteksi hening) → teks final → Apple Translate → suara: **Suara saya** (Qwen3 sidecar) atau **Suara sistem** (AVSpeechSynthesizer di helper) → BlackHole. Estimasi ±1 dtk setelah selesai bicara.

**Helper Swift** `apple-helper/` (SwiftPM, macOS 26): proses anak, protokol JSON per baris lewat stdin/stdout; keluar saat stdin EOF.
- Masuk: `start_speech{locale}`, `audio{pcm}` (base64 PCM16 16 kHz), `stop_speech`, `translate{id,text,source,target}`, `speak{id,text,lang}`, `cancel_speak`.
- Keluar: `ready`, `partial{text}`, `final{text}`, `translation{id,text}`, `speech_audio{id,pcm,rate}`, `speech_done{id}`, `error{id?,message}`.

**Dihapus:** modul Gemini (protokol, sesi, smoke test), penyimpanan API key, UI API key, `PlaybackGate`, `SentenceBuffer`, `SourceLock` (satu ucapan = satu teks final = satu suara). Pembatalan memakai epoch (ucapan lama tidak diputar) + `cancel` antrean clone + `cancel_speak`.
