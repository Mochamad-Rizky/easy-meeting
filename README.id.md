# Easy Meeting

**Meeting lintas bahasa di Mac Anda.** Anda bicara dalam bahasa Anda; peserta Zoom, Google Meet,
atau Microsoft Teams mendengar bahasa mereka, dengan suara Anda sendiri atau suara sistem. Ucapan
mereka tampil sebagai subtitle langsung dalam bahasa Anda.

[English](README.md)

- **Local-first.** Dikte, terjemahan, dan suara berjalan di Mac memakai fitur on-device Apple dan
  model suara lokal. Tanpa akun, tanpa API key, tanpa biaya.
- **Cloud bila Anda mau.** Pilih provider per tahap (Gemini, OpenAI, DeepL, ElevenLabs, LLM lokal,
  atau server apa pun yang kompatibel dengan OpenAI) dengan API key Anda sendiri. Tidak ada data
  yang dikirim tanpa persetujuan Anda, mode privat memaksa semuanya lokal, dan setiap kegagalan
  cloud jatuh ke model lokal sehingga meeting tidak pernah hening.
- **Tanpa bot meeting.** Aplikasi meeting hanya melihat sebuah mikrofon.

> Status: pra-rilis (0.x). Dibangun dan diuji di macOS 27 dengan Apple Silicon. Spesifikasi lengkap
> dan roadmap ada di [docs/requirements](docs/requirements/).

## Cara kerja

```
Anda bicara ─▶ dikte Apple ─▶ terjemahan ─▶ suara Anda / suara sistem ─▶ BlackHole ─▶ aplikasi meeting
Audio aplikasi meeting ─▶ process tap ─▶ dikte Apple ─▶ terjemahan ─▶ subtitle di layar Anda
```

Setiap panah bisa berjalan lokal atau di provider cloud pilihan Anda (layar Model AI).

## Persyaratan

- macOS 27 atau lebih baru, Apple Silicon.
- Mic virtual [BlackHole 2ch](https://existential.audio/blackhole/): `brew install blackhole-2ch`.
- Bahasa Apple Translate sudah diunduh: Pengaturan Sistem → Umum → Bahasa & Wilayah → Bahasa Terjemahan.
- Headphone, supaya suara peserta dari speaker tidak ikut diterjemahkan.

## Memakai di meeting

1. Di Zoom, Meet, atau Teams, pilih **BlackHole 2ch** sebagai mikrofon.
   - Zoom: Settings → Audio → Microphone
   - Google Meet: ⋮ → Settings → Audio → Microphone
   - Teams: Settings → Devices → Microphone
2. Di Easy Meeting, pilih **bahasa saya** dan **bahasa mereka**, lalu **Mulai**.
3. Pilih apa yang didengar peserta:

| Mode | Yang didengar peserta |
|---|---|
| **Suara** | Hanya terjemahan, dengan suara clone Anda atau suara sistem. Suara asli Anda tidak dikirim. |
| **Teks** | Suara asli Anda. Terjemahan hanya tampil di layar Anda. |
| **Asli** | Suara asli Anda tanpa terjemahan. |

4. Nyalakan **Subtitle peserta** untuk melihat ucapan peserta dalam bahasa Anda. macOS meminta izin
   **Rekam Audio Sistem** saat pertama kali.

Selama Easy Meeting terbuka, mic Anda diteruskan ke BlackHole saat tidak ada sesi, jadi meeting
tidak pernah hening (bisa dimatikan di Perangkat). Menutup jendela tidak menutup aplikasi; aplikasi
tetap ada di menu bar.

### Hotkey (bisa diubah di Pengaturan → Hotkey)

| Tombol | Aksi |
|---|---|
| ⌃⌥S | Mulai / hentikan sesi |
| ⌃⌥1 / ⌃⌥2 / ⌃⌥3 | Mode Asli / Teks / Suara |
| ⌃⌥M | Bisukan (tidak ada yang dikirim) |
| ⌃⌥X | Batalkan suara terjemahan |
| ⌃⌥L | Tukar bahasa saya (utama ↔ kedua) |
| ⌃⌥P | Mode privat (semua lokal) |
| ⌃⌥H / ⌃⌥O | Tampilkan/sembunyikan overlay / klik tembus overlay |

## Suara Anda sendiri

Di layar **Suara**, aktifkan mesin suara (unduhan sekali sekitar 4 GB: model Qwen3-TTS dan runtime
Python-nya), setujui aturan clone suara, lalu baca naskah pendek selama 10–25 detik. Rekaman tidak
pernah keluar dari Mac. Sampai mesin siap, terjemahan memakai suara sistem.

**Clone hanya suara Anda sendiri, dan beri tahu peserta bahwa mereka mendengar suara AI.** Contoh
kalimat pemberitahuan ada di [docs/ETHICS.md](docs/ETHICS.md).

## Privasi

Easy Meeting tidak punya server dan tidak memakai telemetri. Dengan profil Offline, tidak ada
koneksi jaringan selama sesi. Provider cloud hanya menerima data untuk tahap yang Anda tugaskan,
langsung dari Mac Anda dengan key Anda. Detail: [PRIVACY.md](PRIVACY.md).

Overlay disembunyikan dari share screen secara default. Cek sekali di aplikasi meeting Anda, karena
beberapa jalur perekaman layar di macOS bisa mengabaikan pengaturan ini.

## Batasan yang diketahui

- Per frasa, bukan per kata: di tempo Langsung, suara terjemahan tertinggal satu frasa.
- Dikte Apple belum memberi tanda baca untuk bahasa Indonesia; titik ditambahkan sebelum diterjemahkan.
- Model dikte suatu bahasa diunduh macOS saat pertama dipakai; perlu internet sekali.
- Peserta tidak dibedakan satu per satu: semua suara dari aplikasi meeting adalah "Mereka".

## Kontribusi

Cara build, test, dan pedoman ada di [CONTRIBUTING.md](CONTRIBUTING.md). Masalah keamanan:
[SECURITY.md](SECURITY.md).

## Lisensi

[Apache-2.0](LICENSE). BlackHole dipasang terpisah dan berlisensi GPL-3.0.
