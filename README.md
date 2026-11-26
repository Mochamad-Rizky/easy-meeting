# Easy Meeting

Aplikasi desktop macOS untuk meeting lintas bahasa. Kamu bicara bahasa Indonesia (atau Inggris), dan peserta Zoom / Google Meet / Teams mendengar terjemahannya dalam bahasa mereka (misalnya Jepang), dengan **suaramu sendiri** atau suara sistem macOS. Ucapanmu dan terjemahannya tampil di overlay.

**Semua jalan offline di Mac, memakai fitur bawaan Apple:**

```
mic → Dikte Apple (on-device) → Apple Translate → suaramu (Qwen3-TTS lokal) / suara sistem → BlackHole → Zoom
```

Tidak ada API key, tidak ada biaya, dan tidak ada audio yang dikirim ke internet.

> Status: arah keluar (ucapanmu → mereka). Subtitle untuk suara lawan bicara belum ada. Desain: `docs/superpowers/specs/2026-11-25-easy-meeting-design.md` (§11–12).

## Persiapan (sekali saja)

1. **Mic virtual**
   ```bash
   brew install blackhole-2ch
   ```
   Setelah install, "BlackHole 2ch" muncul di System Settings → Sound.
2. **Xcode** (untuk build helper Swift) dan **uv** (`brew install uv`, untuk mesin suara clone).
3. **Bahasa Apple Translate.** Bahasa Indonesia, Jepang, dan Inggris harus sudah terunduh. Cek di System Settings → General → Language & Region → Translation Languages. Model dikte bahasa Indonesia diunduh otomatis saat sesi pertama dimulai.
4. **Izin mikrofon.** Izinkan saat diminta. Kalau dijalankan lewat `npm run tauri dev`, izinnya melekat ke aplikasi Terminal yang kamu pakai.
5. **Headphone.** Pakai headphone supaya suara lawan bicara dari speaker tidak tertangkap mic dan ikut diterjemahkan.

## Menjalankan

```bash
npm install
npm run tauri dev
```

`npm run tauri dev` otomatis mem-build helper Swift (`apple-helper/`). Dua jendela akan terbuka:
- **Easy Meeting** (panel kontrol)
- **overlay** transparan di bawah layar (bisa digeser dari mana saja)

### Di Zoom / Meet / Teams

Pilih **BlackHole 2ch** sebagai **mikrofon**:
- Zoom: Settings → Audio → Microphone
- Google Meet: ⋮ → Settings → Audio → Microphone
- Teams: Settings → Devices → Microphone

### Di Easy Meeting

1. Pilih **Bahasa saya** (Indonesia/Inggris) dan **Bahasa mereka** (Jepang/Inggris/Indonesia).
2. Klik **Mulai**.
3. Pilih mode:

| Mode | Yang didengar peserta meeting |
|---|---|
| **Suara** | Hanya terjemahan dengan suaramu (clone) atau suara sistem. Suara aslimu tidak dikirim. |
| **Teks** | Suara aslimu. Terjemahan hanya tampil di layar, bisa kamu bacakan atau copy ke chat. |
| **Mati** | Suara aslimu tanpa terjemahan. |

Cara kerjanya: bicara satu kalimat, lalu jeda sebentar (±0,6 detik). Aplikasi menganggap kalimat selesai, menerjemahkannya, lalu mengucapkannya. Terjemahan mulai terdengar sekitar **0,7–1 detik setelah kamu berhenti bicara**. Kalau kamu bicara terus tanpa jeda, aplikasi memotong otomatis setiap 12 detik.

Tanpa BlackHole, hanya mode **Teks** yang tersedia, dan Zoom tetap memakai mic fisikmu.

Selama aplikasi terbuka dan BlackHole terpasang, mic kamu **selalu diteruskan** ke BlackHole ketika tidak ada sesi, termasuk setelah klik **Berhenti**, jadi meeting tidak pernah hening. Akibatnya indikator mic macOS menyala selama aplikasi terbuka. Kalau Easy Meeting ditutup, ganti mic Zoom kembali ke mic asli.

Jangan jadikan BlackHole sebagai **input** suara sistem macOS. Aplikasi menolaknya, karena kalau tidak, aplikasi akan menerjemahkan suaranya sendiri.

## Suara: suaramu (clone) atau suara sistem

Di kartu **Suara saya**, pilih:
- **Suara sistem**: suara bawaan macOS (Kyoko untuk Jepang, Samantha untuk Inggris). Langsung bisa dipakai.
- **Suara saya**: suaramu sendiri, di-clone di Mac memakai Qwen3-TTS 0.6B (MLX). Rekaman suaramu tidak pernah keluar dari Mac.

Menyiapkan suara clone:
1. Klik **Aktifkan mesin suara**. Pertama kali, aplikasi mengunduh sekitar 4 GB (model ±3,7 GB + Python ±0,5 GB). Setelah itu cukup beberapa detik.
2. Klik **Rekam suara**, baca naskah yang tampil (10–25 detik, di ruangan tenang), lalu klik **Selesai**. Naskah bahasa Inggris memberi hasil paling mirip.
3. Klik **Dengarkan contoh** untuk mendengar hasilnya di speaker atau headphone.
4. Pilih **Suara saya**. Overlay akan menampilkan "🎙 suara saya".

Kalau mesin suara belum siap atau berhenti, kalimat diucapkan dengan suara sistem, jadi meeting tidak pernah hening.

Rekaman disimpan di `~/Library/Application Support/dev.easymeeting.app/voice/`. Kalau mesin suara gagal, lihat log di `sidecar.log` di folder yang sama. Log aplikasi ada di `~/Library/Logs/dev.easymeeting.app/app.log`.

## Hotkey global

| Tombol | Aksi |
|---|---|
| ⌃⌥1 / ⌃⌥2 / ⌃⌥3 | Mode Mati / Teks / Suara |
| ⌃⌥M | Bisu (tidak ada yang dikirim) |
| ⌃⌥X | Batalkan suara terjemahan (yang sedang diputar dan yang masih diproses) |
| ⌃⌥L | Ganti bahasa saya: Indonesia ↔ Inggris |

Tidak pakai ⌘⇧, karena ⌘⇧3/4/5 sudah dipakai macOS untuk screenshot.

## Transkrip

Panel **Transkrip** menyimpan seluruh percakapan sesi itu. Tombol **Export .md** menyimpan transkrip ke `~/Documents/Easy Meeting/transkrip-<waktu>.md`.

## Pengembangan

```bash
npm run helper                             # build helper Swift (apple-helper/)
(cd apple-helper && swift test)            # test helper (protokol, deteksi hening)
cargo test --workspace                     # unit + test proses (helper palsu, sidecar palsu)
cargo clippy --workspace --all-targets -- -D warnings
npm test                                   # vitest (UI)
(cd sidecar/voice && uv run python -m pytest -q)
cargo test -p em-core --test apple_helper_fake -- --ignored --nocapture   # helper Apple asli: dikte → terjemahan → suara
```

Struktur:
- `apple-helper/`: helper Swift, berisi Dikte Apple (`DictationTranscriber`, finalisasi saat hening), Apple Translate, dan suara sistem. Berkomunikasi lewat JSON per baris (stdin/stdout).
- `sidecar/voice/`: mesin suara clone (Python, mlx-audio Qwen3-TTS), HTTP di 127.0.0.1.
- `crates/em-core`: logika inti tanpa perangkat (PCM, resampler, router mode, mixer, client helper Apple, client dan antrean clone).
- `src-tauri`: perangkat audio (cpal), sesi, command Tauri, hotkey, jendela.
- `ui/`: React + TypeScript (panel kontrol dan overlay).

Catatan build: paket Swift menargetkan macOS 27. Kalau di-build dengan SDK 26, Apple Translate menganggap bahasa yang sudah terunduh sebagai "notInstalled".

## Batasan yang diketahui

- **Tidak simultan.** Terjemahan dimulai setelah kamu jeda, bukan saat kamu masih bicara.
- **Tanpa tanda baca.** Dikte Apple belum memberi tanda baca untuk bahasa Indonesia, jadi aplikasi menambahkan titik di akhir kalimat sebelum menerjemahkan supaya bahasa Jepangnya tetap sopan.
- **Pengukuran lewat Zoom** belum dilakukan. Angka jeda di atas berasal dari uji dengan audio rekaman.
- **Subtitle hanya untuk ucapanmu.** Subtitle untuk suara lawan bicara belum dibuat.
