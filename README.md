# Easy Meeting

Aplikasi desktop macOS untuk meeting lintas bahasa. Kamu bicara bahasa Indonesia (atau Inggris), dan peserta Zoom / Google Meet / Teams mendengar terjemahannya dalam bahasa mereka (misalnya Jepang). Terjemahannya memakai **Gemini 3.5 Live Translate**, dan subtitle tampil di overlay.

> Status: **M1** (arah keluar via cloud). Subtitle untuk suara lawan bicara (M2) dan mode offline (M3–M4) belum ada. Lihat `docs/superpowers/specs/2026-11-25-easy-meeting-design.md`.

## Persiapan (sekali saja)

1. **Mic virtual**
   ```bash
   brew install blackhole-2ch
   ```
   Setelah install, "BlackHole 2ch" muncul di System Settings → Sound.
2. **API key Gemini.** Buat di Google AI Studio, lalu tempel di panel **API key Gemini** di aplikasi. Key disimpan sebagai file biasa dengan izin akses hanya untuk user-mu (`chmod 600`) di `~/Library/Application Support/dev.easymeeting.app/gemini_api_key`, bukan di Keychain, supaya tidak ada dialog izin setiap kali aplikasi di-build ulang.
3. **Izin mikrofon.** Izinkan saat diminta. Kalau dijalankan lewat `npm run tauri dev`, izinnya melekat ke aplikasi Terminal yang kamu pakai.
4. **Headphone.** Pakai headphone supaya suara lawan bicara dari speaker tidak tertangkap mic dan ikut diterjemahkan.

## Menjalankan

```bash
npm install
npm run tauri dev
```

Dua jendela akan terbuka:
- **Easy Meeting** (panel kontrol)
- **overlay** transparan di bawah layar (bisa digeser)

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
| **Suara** | Hanya terjemahan dengan suara AI. Suara aslimu tidak dikirim. |
| **Teks** | Suara aslimu. Terjemahan hanya tampil di layar, bisa kamu bacakan atau copy ke chat. |
| **Mati** | Suara aslimu tanpa terjemahan. |

Tanpa BlackHole, hanya mode **Teks** yang tersedia, dan Zoom tetap memakai mic fisikmu.

Selama aplikasi terbuka dan BlackHole terpasang, mic kamu **selalu diteruskan** ke BlackHole ketika tidak ada sesi, termasuk setelah klik **Berhenti**, jadi meeting tidak pernah hening. Akibatnya indikator mic macOS menyala selama aplikasi terbuka. Kalau Easy Meeting ditutup, ganti mic Zoom kembali ke mic asli.

Jangan jadikan BlackHole sebagai **input** suara sistem macOS. Aplikasi menolaknya, karena kalau tidak, aplikasi akan menerjemahkan suaranya sendiri.

## Suara saya (voice clone offline)

Terjemahan bisa diucapkan dengan **suaramu sendiri**. Clone suara berjalan sepenuhnya di Mac memakai Qwen3-TTS 0.6B (MLX), dan rekaman suaramu tidak pernah keluar dari Mac.

1. Pastikan `uv` terpasang (`brew install uv`).
2. Di kartu **Suara saya**, klik **Aktifkan mesin suara**. Pertama kali, aplikasi mengunduh sekitar 4 GB (model ±3,7 GB + Python ±0,5 GB). Setelah itu cukup beberapa detik.
3. Klik **Rekam suara**, baca naskah yang tampil (10–25 detik, di ruangan tenang), lalu klik **Selesai**. Naskah bahasa Inggris memberi hasil paling mirip.
4. Klik **Dengarkan contoh** untuk mendengar hasilnya di speaker atau headphone.
5. Pilih **Suara saya**. Overlay akan menampilkan "🎙 suara saya".

Cara kerjanya: Gemini tetap menerjemahkan secara simultan. Teks terjemahannya lalu diucapkan per kalimat oleh model lokal (setelah pemanasan sekitar 0,2 detik sampai suara pertama). Jedanya bertambah kira-kira satu kalimat dibanding suara Gemini. Kalau mesin suara belum siap atau berhenti, aplikasi otomatis kembali ke suara Gemini.

Rekaman disimpan di `~/Library/Application Support/dev.easymeeting.app/voice/`. Kalau mesin suara gagal, lihat log di `sidecar.log` di folder yang sama. Log aplikasi (sumber suara per ucapan, status mesin suara, waktu sintesis tiap kalimat) ada di `~/Library/Logs/dev.easymeeting.app/app.log`.

Suara clone diucapkan per anak kalimat: bagian yang cukup panjang langsung diucapkan saat bertemu 「、」 atau koma, tanpa menunggu 「。」. Satu ucapan selalu memakai satu suara. Kalau mesin suara baru siap di tengah kalimat, kalimat itu diselesaikan dengan suara Gemini, dan kalimat berikutnya baru memakai suaramu.

## Hotkey global

| Tombol | Aksi |
|---|---|
| ⌃⌥1 / ⌃⌥2 / ⌃⌥3 | Mode Mati / Teks / Suara |
| ⌃⌥M | Bisu (tidak ada yang dikirim) |
| ⌃⌥X | Batalkan suara terjemahan yang sedang diputar (sisa kalimat itu juga dibuang) |
| ⌃⌥L | Ganti bahasa saya: Indonesia ↔ Inggris |

Tidak pakai ⌘⇧, karena ⌘⇧3/4/5 sudah dipakai macOS untuk screenshot.

## Transkrip

Panel **Transkrip** menyimpan seluruh percakapan sesi itu. Tombol **Export .md** menyimpan transkrip ke `~/Documents/Easy Meeting/transkrip-<waktu>.md`.

## Pengembangan

```bash
cargo test --workspace                     # unit + mock WebSocket tests
cargo clippy --workspace --all-targets -- -D warnings
npm test                                    # vitest (UI helpers)
cargo test -p em-core --test live_translate_smoke -- --ignored --nocapture   # memanggil Gemini asli
```

Struktur:
- `crates/em-core`: logika inti tanpa perangkat (PCM, resampler, protokol dan sesi Gemini Live, router mode, mixer, transkrip, file key).
- `src-tauri`: perangkat audio (cpal), command Tauri, hotkey, jendela.
- `ui/`: React + TypeScript (panel kontrol dan overlay).

## Batasan yang diketahui (M1)

- **Hanya cloud**, jadi butuh internet. Mode offline direncanakan di M3–M4.
- **Model masih preview.** Hasil terjemahan dan tingkat kesopanannya bisa berubah-ubah antar sesi. Kemiripan dengan suaramu juga tidak selalu konsisten.
- **Jeda.** Di smoke test, audio Jepang pertama muncul sekitar **3,0 detik** sejak mulai bicara. Pengukuran end-to-end lewat Zoom belum dilakukan.
- **Biaya.** Sekitar $0,037 per menit menurut sumber pihak ketiga (belum dicek di halaman harga resmi Google).
- **Subtitle hanya untuk ucapanmu.** Subtitle untuk suara lawan bicara datang di M2.
