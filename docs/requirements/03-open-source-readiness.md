# Easy Meeting — Open Source Readiness Requirements

| | |
|---|---|
| Versi dokumen | 1.0 |
| Tanggal | 2026-11-26 |
| Status | Draft untuk ditinjau pemilik |
| Dokumen induk | `01-product-requirements.md` |

Requirement di dokumen ini harus selesai sebelum repositori dipublikasikan (bagian §1–§4) atau sebelum rilis 1.0 (bagian §5–§8). ID memakai prefix `OSS-`.

## 1. Sebelum repo dibuat publik

| ID | Requirement | Prio |
|---|---|---|
| OSS-1 | Pindai seluruh riwayat git untuk rahasia (mis. `gitleaks detect` atau `trufflehog git file://.`). Riwayat proyek pernah memuat alur API key Gemini (commit `1981c13` dan sebelumnya); pastikan tidak ada key yang ter-commit. Bila ada, cabut key di Google Cloud **dan** tulis ulang riwayat sebelum publik. | M |
| OSS-2 | Hapus artefak lokal dari repo/riwayat bila ada: `dist/`, `target/`, `.superpowers/`, file `.wav` pribadi, log. Periksa `.gitignore` sudah mencakup semuanya. | M |
| OSS-3 | Putuskan apakah folder `docs/superpowers/` (rencana kerja agen, spec rev. awal dengan Gemini) tetap publik. Disarankan: pindahkan spec yang masih relevan ke `docs/design/` dan arsipkan sisanya di `docs/history/`, agar kontributor tidak bingung dengan arsitektur Gemini yang sudah dihapus. | S |
| OSS-4 | Cek ketersediaan nama "Easy Meeting" (GitHub org/repo, domain, App Store, merek terdaftar). Bila bentrok, ganti nama sebelum ada pengguna. Identifier bundle `dev.easymeeting.app` disesuaikan dengan domain yang benar-benar dimiliki. | M |
| OSS-5 | Biarkan `"private": true` di `package.json` (aplikasi tidak dipublikasikan ke npm), tetapi lengkapi `license`, `repository`, `description`. Sama untuk `Cargo.toml` (`license`, `repository`, `publish = false`). | M |

## 2. Lisensi

| ID | Requirement | Prio |
|---|---|---|
| OSS-6 | Pilih lisensi proyek dan tambahkan `LICENSE` di root. Rekomendasi: **Apache-2.0** (izin luas + perlindungan paten eksplisit, umum di ekosistem Rust). Alternatif: MIT/Apache-2.0 dual (konvensi Rust), atau GPL-3.0 bila ingin turunan tetap terbuka. | M |
| OSS-7 | Verifikasi kompatibilitas lisensi semua dependensi yang **dibundel**: crate Rust (`cargo deny check licenses` di CI), paket npm, Swift packages, paket Python di sidecar, dan **bobot model Qwen3-TTS** (baca kartu model di Hugging Face; jika lisensi model membatasi penggunaan, nyatakan di README dan jangan bundel model, cukup unduh atas persetujuan pengguna). | M |
| OSS-8 | BlackHole (GPL-3.0) tidak dibundel dan tidak di-link; hanya direferensikan sebagai perangkat audio yang dipasang pengguna. Dokumentasikan ini di README. | M |
| OSS-9 | Header SPDX (`// SPDX-License-Identifier: Apache-2.0`) di setiap file sumber, dicek di CI (mis. `reuse lint`). | C |
| OSS-10 | Layar Tentang dan file `THIRD_PARTY_LICENSES` dihasilkan otomatis saat build rilis. | M |

## 3. Dokumen komunitas

| ID | File | Isi minimum | Prio |
|---|---|---|---|
| OSS-11 | `README.md` (English) + `README.id.md` | Satu kalimat apa ini; GIF/screenshot nyata (bukan mockup); fitur; persyaratan sistem; pemasangan untuk pengguna (download `.dmg`); cara pakai di Zoom/Meet/Teams; privasi; batasan yang diketahui; tautan ke CONTRIBUTING. Instruksi build developer dipindah ke CONTRIBUTING. | M |
| OSS-12 | `CONTRIBUTING.md` | Prasyarat dev (Xcode + SDK versi tepat, Rust toolchain dipin via `rust-toolchain.toml`, Node versi via `.nvmrc`, uv), build, test per komponen, test yang butuh perangkat asli vs fake, gaya commit (Conventional Commits, sudah dipakai), alur PR, Definition of Done UI (UI spec §11). | M |
| OSS-13 | `CODE_OF_CONDUCT.md` | Contributor Covenant 2.1 dengan kontak pelaporan. | M |
| OSS-14 | `SECURITY.md` | Cara melapor kerentanan secara privat (GitHub Private Vulnerability Reporting), waktu respons, ruang lingkup (sidecar lokal, izin, penyimpanan suara, penyimpanan API key, komunikasi dengan provider cloud). | M |
| OSS-15 | `PRIVACY.md` | Data apa yang diproses, di mana disimpan, apa yang tidak pernah dikirim, koneksi jaringan yang mungkin terjadi (unduh model, opsi cek pembaruan, dan provider cloud **hanya bila dipilih pengguna**), daftar provider cloud beserta tautan kebijakan privasinya, dan pernyataan bahwa proyek tidak punya server yang menerima data pengguna. Ditautkan dari layar Tentang. | M |
| OSS-16 | `docs/ETHICS.md` (atau bagian di README) | Kebijakan penggunaan suara clone: hanya suara sendiri, beri tahu peserta, contoh kalimat pemberitahuan dalam id/en/ja, pengingat bahwa merekam/mentranskrip orang lain bisa memerlukan persetujuan. | M |
| OSS-17 | `CHANGELOG.md` | Format Keep a Changelog, dihasilkan dari Conventional Commits (mis. `git-cliff`). | S |
| OSS-18 | `docs/architecture.md` | Diagram proses (app Tauri, helper Swift, sidecar Python), alur audio dua arah, batas tanggung jawab tiap crate, protokol (`docs/protocol/`). | M |
| OSS-19 | `.github/ISSUE_TEMPLATE/` | Template: bug (wajib tempel "Salin info diagnostik", versi macOS, aplikasi meeting, langkah reproduksi), permintaan fitur (masalah dulu, bukan solusi), dukungan bahasa baru. `config.yml` mengarahkan pertanyaan ke Discussions. | M |
| OSS-20 | `.github/pull_request_template.md` | Ringkasan, ID requirement terkait, cara test, screenshot (UI), checklist DoD. | M |
| OSS-21 | `CODEOWNERS` dan label issue (`area:audio`, `area:helper`, `area:voice`, `area:ui`, `area:provider`, `provider:<nama>`, `good first issue`, `help wanted`, `lang:<kode>`). | S |

## 4. Kualitas repositori

| ID | Requirement | Prio |
|---|---|---|
| OSS-22 | `rust-toolchain.toml`, `.nvmrc`, `.python-version`, dan versi Xcode minimum dipin agar build reprodusibel. | M |
| OSS-23 | Formatter dan linter untuk semua bahasa: rustfmt + clippy, SwiftFormat/SwiftLint, Prettier + ESLint, ruff. Konfigurasi di-commit; `pre-commit` atau `lefthook` opsional untuk kontributor. | M |
| OSS-24 | `.editorconfig`. | S |
| OSS-25 | Test yang butuh perangkat asli, izin sistem, atau model besar ditandai `#[ignore]`/marker dan didokumentasikan; `cargo test` tanpa argumen harus lulus di mesin bersih tanpa izin apa pun. | M |

## 5. CI (GitHub Actions)

| ID | Requirement | Prio |
|---|---|---|
| OSS-26 | Workflow `ci.yml` untuk setiap PR dan push ke `main`: fmt, lint, test Rust/TS/Python, `tsc --noEmit`, build helper Swift + `swift test`, dan `tauri build --debug` di runner macOS. Gunakan runner macOS terbaru yang tersedia; bila SDK yang dibutuhkan (macOS 27) belum ada di runner GitHub, pisahkan job helper Swift dan tandai sebagai pemeriksaan manual sampai tersedia (catat di CONTRIBUTING). | M |
| OSS-27 | `cargo deny` (lisensi, advisori, sumber), `npm audit --omit=dev`, dan `pip-audit`/`uv` audit di CI; gagal untuk advisori tingkat tinggi. | M |
| OSS-28 | Dependabot/Renovate untuk Cargo, npm, GitHub Actions, dengan batas umur rilis minimal 7 hari sebelum dinaikkan. Actions dipin ke commit SHA. | S |
| OSS-29 | Cache build Rust (`Swatinem/rust-cache`) agar CI < 15 menit. | S |
| OSS-30a | Test provider cloud memakai server HTTP/WebSocket tiruan; tidak ada API key asli di CI untuk PR (terutama dari fork). Smoke test dengan key asli hanya di job terjadwal pada environment terlindungi milik maintainer, dengan batas biaya di akun provider. | M |
| OSS-30 | Workflow tidak memakai `pull_request_target` dengan checkout kode PR; secret penandatanganan hanya tersedia di workflow rilis dari tag. | M |

## 6. Rilis dan distribusi

| ID | Requirement | Prio |
|---|---|---|
| OSS-31 | Artefak rilis: `.dmg` arm64 (Apple Silicon) berisi `.app` yang **ditandatangani Developer ID dan dinotarisasi** Apple, sehingga pengguna tidak perlu membuka blokir Gatekeeper secara manual. Membutuhkan akun Apple Developer (biaya tahunan) — keputusan pemilik. | M |
| OSS-32 | Helper Swift dibundel di dalam `.app` (sebagai sidecar/external binary Tauri) dan ikut ditandatangani dengan entitlement yang tepat (mikrofon, audio capture). App tidak boleh bergantung pada `npm run helper` di mesin pengguna. | M |
| OSS-33 | Sidecar Python tidak boleh mengharuskan pengguna memasang Homebrew/uv. Pilih salah satu dan catat sebagai ADR: (a) bundel `uv` di dalam `.app` dan unduh Python + paket saat mesin suara diaktifkan, atau (b) unduh lingkungan Python terkompilasi yang dipin dan diverifikasi checksum. | M |
| OSS-34 | Rilis dibuat dari tag `vX.Y.Z` (SemVer) oleh workflow `release.yml`: build, tanda tangan, notarisasi, checksum SHA-256, catatan rilis dari CHANGELOG, upload ke GitHub Releases. | M |
| OSS-35 | Manifest pembaruan Tauri updater ditandatangani; kunci privat hanya di secret CI. Pembaruan opt-in (FR-SET-6). | S |
| OSS-36 | Formula Homebrew Cask (`brew install --cask easy-meeting`) setelah 1.0, dengan `depends_on cask: "blackhole-2ch"`. | C |
| OSS-37 | Panduan uninstall di README: hapus app, `~/Library/Application Support/dev.easymeeting.app`, `~/Library/Logs/dev.easymeeting.app`, model di cache Hugging Face/uv, dan opsional BlackHole. Lebih baik lagi: tombol "Hapus semua data" (FR-SET-3) dijalankan sebelum menghapus app. | M |

## 6a. Website (mis. Vercel)

Vercel cocok untuk **website statis**: landing page, dokumentasi, dan halaman unduh. Vercel **bukan** tempat menyimpan `.dmg` dan **bukan** backend aplikasi.

| ID | Requirement | Prio |
|---|---|---|
| OSS-42 | Website statis (mis. Astro/Next export/VitePress) di folder `website/` atau repo terpisah, di-deploy ke Vercel dari branch `main`; preview deployment untuk PR yang mengubah website. | S |
| OSS-43 | File `.dmg` di-host di GitHub Releases, bukan di Vercel. Tombol unduh mengarah ke `https://github.com/<org>/<repo>/releases/latest/download/<nama-file>.dmg` (nama file tetap tanpa versi) atau redirect `/download` di Vercel yang menuju URL itu. Alasan: satu sumber kebenaran, checksum dan tanda tangan terikat ke rilis, tanpa beban bandwidth/batas ukuran hosting website. | M |
| OSS-44 | Halaman unduh menampilkan versi, persyaratan sistem (macOS minimum, Apple Silicon), checksum SHA-256, tautan catatan rilis, dan langkah setelah unduh (pasang BlackHole, izin). | M |
| OSS-45 | Website tidak memakai cookie pelacak atau tracker pihak ketiga. Bila butuh statistik, gunakan analitik tanpa cookie (mis. Vercel Web Analytics atau Plausible) dan sebutkan di `PRIVACY.md`. | M |
| OSS-46 | Website tidak menjalankan serverless function yang menerima audio, teks, atau API key pengguna (FR-PRV-5). Function hanya boleh untuk redirect atau hal statis lain. | M |
| OSS-47 | Manifest pembaruan (Tauri updater `latest.json`) di-host sebagai aset GitHub Release yang ditandatangani, bukan dihasilkan dinamis oleh website. | S |
| OSS-48 | Website memakai komponen dan bahasa visual yang sama dengan aplikasi (token warna, tipografi, larangan X1–X16 di UI spec), screenshot asli aplikasi, dan tersedia dalam bahasa Indonesia dan Inggris. | S |

### Keamanan DMG bagi pengguna

`.dmg` aman dipakai pengguna bila **semua** syarat ini terpenuhi (dicek di checklist rilis):
1. `.app` dan semua binary di dalamnya (helper Swift, `uv` bila dibundel) ditandatangani Developer ID dengan hardened runtime (`codesign --verify --deep --strict`).
2. Dinotarisasi dan tiket di-staple (`xcrun stapler validate`), sehingga Gatekeeper membukanya tanpa peringatan (`spctl --assess --type execute`).
3. Entitlement seminimal mungkin: mikrofon, audio capture, jaringan klien (untuk unduh model dan provider cloud). Tanpa `disable-library-validation` kecuali benar-benar dibutuhkan sidecar, dan bila dibutuhkan dicatat alasannya di ADR.
4. Checksum SHA-256 dipublikasikan di rilis dan halaman unduh.
5. Hanya diunduh dari GitHub Releases resmi; website dan README tidak menautkan mirror lain.

Tanpa tanda tangan dan notarisasi, macOS memblokir app dan pengguna harus membuka blokir manual. Itu tidak layak untuk rilis publik.

## 7. Tata kelola

| ID | Requirement | Prio |
|---|---|---|
| OSS-38 | GitHub Discussions aktif untuk pertanyaan dan ide; Issues hanya untuk bug dan fitur yang sudah jelas. | S |
| OSS-39 | Roadmap publik (GitHub Projects atau `ROADMAP.md`) yang selaras dengan PRD §9. | S |
| OSS-40 | Kebijakan dukungan versi: hanya rilis terbaru yang menerima perbaikan; versi macOS yang didukung = versi minimum di PRD §4.1 dan yang lebih baru. | S |
| OSS-41 | Proteksi branch `main`: wajib PR, CI hijau, dan minimal satu review (setelah ada maintainer kedua). | M |

## 8. Panduan menambah provider (untuk kontributor)

Sediakan `docs/adding-a-provider.md` agar komunitas bisa menambah provider (ElevenLabs, OpenAI, DeepL, Azure, AWS, Deepgram, provider lokal baru, dll.) dengan cara yang seragam:
1. Tentukan tahap yang didukung (STT/MT/TTS/S2S) dan apakah cukup lewat entri katalog (API kompatibel OpenAI) atau perlu modul adaptor.
2. Isi entri katalog: id, nama tampilan, jenis (lokal/cloud), tahap, bahasa yang didukung, host jaringan yang diizinkan (NFR-S10), tautan cara mendapatkan key, tautan kebijakan privasi dan harga.
3. Untuk adaptor: implementasikan trait provider di `em-core`, termasuk streaming, pembatalan, pemetaan error ke kode `E_PROVIDER_*`, dan batas waktu untuk fallback (FR-PRV-8).
4. Test wajib dengan server tiruan: sukses, streaming, key ditolak, kuota habis, timeout, dan pembatalan di tengah. Tidak ada key asli di test (OSS-30a).
5. Checklist uji manual: satu sesi 10 menit dengan key asli, fallback saat jaringan diputus, dan pemeriksaan bahwa key tidak muncul di log/diagnostik.
6. Template issue `provider:<nama>` untuk permintaan dan laporan masalah provider.

Provider baru diterima bila lulus test di atas dan tidak melanggar FR-PRV-17 (tidak menambah perlakuan khusus di inti).

## 9. Panduan menambah bahasa (untuk kontributor)

Karena dukungan bahasa adalah kontribusi paling mungkin datang dari komunitas, sediakan `docs/adding-a-language.md` yang menjelaskan:
1. Cara memeriksa dukungan `DictationTranscriber` dan Apple Translation untuk locale tersebut di Mac kontributor.
2. Aturan normalisasi teks per bahasa (tanda baca akhir, spasi untuk CJK) dan lokasi modulnya.
3. Voice sistem default dan naskah rekaman referensi (bila bahasa itu didukung Qwen3-TTS).
4. Test yang wajib ditambahkan (normalisasi, pemetaan locale) dan checklist uji manual (satu meeting 10 menit dengan penutur asli).
5. Template issue `lang:<kode>` untuk melaporkan kualitas terjemahan.
