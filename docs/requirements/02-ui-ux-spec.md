# Easy Meeting — UI/UX Specification

| | |
|---|---|
| Versi dokumen | 1.0 |
| Tanggal | 2026-11-26 |
| Status | Draft untuk ditinjau pemilik |
| Dokumen induk | `01-product-requirements.md` (ID `FR-…` dirujuk di sini) |

Dokumen ini adalah sumber kebenaran untuk tampilan dan perilaku antarmuka. PR yang mengubah UI harus mengikuti dokumen ini, atau mengubah dokumen ini di PR yang sama dengan alasannya.

---

## 1. Prinsip desain

1. **Meeting adalah pusat perhatian, bukan aplikasi ini.** Selama sesi, pengguna menatap Zoom, bukan Easy Meeting. Semua yang perlu diketahui saat sesi harus terbaca dari overlay dan menu bar dalam satu lirikan (< 1 detik). Jendela utama adalah tempat menyiapkan, bukan tempat mengoperasikan.
2. **Selalu jelas apa yang didengar peserta meeting.** Ini informasi paling penting di seluruh aplikasi. Di setiap layar yang menampilkan status sesi, jawaban atas pertanyaan "apa yang sedang dikirim ke meeting?" harus terlihat tanpa interaksi: suara asli, suara terjemahan (sistem/AI), atau hening.
3. **Terasa seperti aplikasi Mac, bukan situs web di dalam jendela.** Font sistem, kontrol berukuran Mac, perilaku keyboard Mac, warna aksen sistem, mode gelap, tidak ada hover-only affordance, tidak ada scroll seluruh halaman untuk pengaturan inti.
4. **Jujur dan tenang.** Tidak ada bahasa pemasaran di UI, tidak ada animasi yang tidak membawa informasi, tidak ada "AI magic". Kesalahan dijelaskan apa adanya beserta langkah perbaikannya.
5. **Gagal dengan aman dan terlihat.** Setiap fallback (clone → suara sistem, helper restart → mic asli) harus terlihat oleh pengguna, tetapi tidak berisik: satu pemberitahuan per kejadian, bukan per kalimat.

## 2. Anti-pattern yang dilarang ("anti-slop")

Daftar ini dipakai saat review PR. Satu pelanggaran = PR diminta revisi.

| # | Dilarang | Lakukan ini |
|---|---|---|
| X1 | Emoji sebagai ikon atau label UI (🎙, 🔊, ✅, 🚀). | Ikon dari satu set (§3.6) atau teks. |
| X2 | Bendera untuk menandai bahasa (🇬🇧 untuk Inggris, 🇯🇵 untuk Jepang). Bahasa ≠ negara. | Nama bahasa ("Jepang") atau kode BCP-47 kapital ("JA") di ruang sempit. |
| X3 | Gradien dekoratif, glassmorphism, glow, bayangan tebal, kartu mengambang di atas kartu. | Permukaan datar dengan border 1 px; satu tingkat elevasi saja. Vibrancy hanya untuk overlay dan sidebar. |
| X4 | Warna aksen di mana-mana. | Aksen hanya untuk aksi utama per layar, kontrol terpilih, dan fokus. |
| X5 | Teks UI yang menyebut dirinya ("AI-powered", "pintar", "ajaib", "seamless", "revolusioner"). | Jelaskan apa yang terjadi: "Diterjemahkan di Mac ini, tanpa internet." |
| X6 | Spinner tanpa keterangan, atau status "Memuat…" lebih dari 1 detik tanpa penjelasan. | Teks status spesifik + progres jika durasi diketahui (§7.2). |
| X7 | Pesan error mentah (`Error: io error: No such file…`, stack trace, kode Rust) sebagai satu-satunya isi. | Format error §7.3; detail teknis di balik "Detail" yang bisa disalin. |
| X8 | Toast untuk error yang butuh tindakan. Toast hilang sebelum dibaca. | Banner inline yang menetap sampai diselesaikan. Toast hanya untuk konfirmasi sukses. |
| X9 | Placeholder sebagai pengganti label input. | Label selalu terlihat. |
| X10 | Satu halaman panjang berisi semua kartu (kondisi UI saat ini). | Navigasi sidebar per area (§4). |
| X11 | Campur "kamu" dan "Anda", campur bahasa Indonesia dan Inggris dalam satu label. | Pedoman bahasa §9. |
| X12 | Kontrol nonaktif tanpa penjelasan kenapa nonaktif. | Tooltip + teks bantu di bawah kontrol yang menjelaskan syaratnya. |
| X13 | Angka tanpa satuan atau presisi palsu ("latency: 0.83421"). | "0,8 dtk", angka tabular. |
| X14 | Ilustrasi stok, maskot, confetti, atau animasi perayaan. | — |
| X15 | Dialog konfirmasi untuk aksi yang bisa dibatalkan. | Konfirmasi hanya untuk aksi destruktif atau yang mengirim audio ke meeting tanpa diduga. |
| X16 | Layout yang bergeser saat status berubah (tombol melompat, tinggi kartu berubah-ubah). | Reservasi ruang untuk status; ukuran tombol tetap saat labelnya berubah (min-width). |

## 3. Design system

Implementasi: semua token di bawah didefinisikan sebagai CSS custom properties di satu file (`ui/src/styles/tokens.css`). Komponen tidak boleh memakai nilai warna, ukuran, atau radius literal.

### 3.1 Tipografi
- Font: `-apple-system, BlinkMacSystemFont, "SF Pro Text", system-ui, sans-serif`. Monospace: `ui-monospace, "SF Mono", Menlo, monospace`.
- Angka yang berubah (timer, latensi, level, ukuran unduhan) memakai `font-variant-numeric: tabular-nums`.
- Skala (mengikuti ukuran teks macOS):

| Token | Ukuran / line-height | Berat | Pemakaian |
|---|---|---|---|
| `--text-caption` | 11 / 14 | 400 | Keterangan kecil, footer overlay |
| `--text-footnote` | 12 / 16 | 400 | Teks bantu di bawah kontrol |
| `--text-body` | 13 / 18 | 400 | Teks dasar, kontrol |
| `--text-body-strong` | 13 / 18 | 600 | Label baris pengaturan |
| `--text-headline` | 15 / 20 | 600 | Judul grup |
| `--text-title` | 20 / 26 | 700 | Judul layar |
| `--text-display` | 28 / 34 | 700 | Hanya onboarding |

- Teks overlay punya skala sendiri (§6.3).
- Tidak memakai huruf kapital semua untuk judul grup (saat ini `.card h2` uppercase, harus diganti).

### 3.2 Warna
Mengikuti warna semantik macOS. Nilai di bawah adalah fallback; aksen mengikuti accent color sistem lewat CSS `AccentColor` bila didukung WebKit, jika tidak `--accent` fallback.

| Token | Terang | Gelap | Pemakaian |
|---|---|---|---|
| `--bg-window` | `#ECECEC` | `#1E1E1E` | Latar jendela |
| `--bg-content` | `#FFFFFF` | `#282828` | Area konten / grup |
| `--bg-sidebar` | vibrancy (fallback `#E3E3E3`) | vibrancy (fallback `#232323`) | Sidebar |
| `--bg-control` | `#FFFFFF` | `#3A3A3A` | Tombol, input |
| `--border` | `rgba(0,0,0,.10)` | `rgba(255,255,255,.10)` | Garis pemisah, border grup |
| `--text-primary` | `rgba(0,0,0,.85)` | `rgba(255,255,255,.85)` | Teks utama |
| `--text-secondary` | `rgba(0,0,0,.55)` | `rgba(255,255,255,.55)` | Teks bantu |
| `--text-tertiary` | `rgba(0,0,0,.30)` | `rgba(255,255,255,.30)` | Placeholder, nonaktif |
| `--accent` | `#007AFF` | `#0A84FF` | Aksi utama, terpilih, fokus |
| `--status-live` | `#28A745` | `#32D74B` | Sesi live, OK |
| `--status-warn` | `#B25000` | `#FF9F0A` | Peringatan, fallback aktif |
| `--status-danger` | `#D70015` | `#FF453A` | Error, bisu, destruktif |
| `--status-ai` | `#8944AB` | `#BF5AF2` | Indikator "suara AI dikirim" (hanya ini, tidak untuk dekorasi) |
| `--status-cloud` | `#0068A8` | `#64D2FF` | Indikator "data sedang dikirim ke provider cloud" (hanya ini) |

Aturan:
- Status tidak boleh hanya disampaikan lewat warna; selalu ada ikon atau teks (NFR-A).
- Kontras teks terhadap latarnya ≥ 4.5:1, teks besar/ikon ≥ 3:1. Teks peringatan oranye di mode terang memakai `#B25000` (bukan oranye sistem) karena oranye sistem tidak lulus kontras.
- Mode **Increase Contrast** (`prefers-contrast: more`): border naik ke opasitas .30, teks sekunder ke .75.

### 3.3 Spasi, ukuran, radius
- Grid 4 px. Token: `--space-1` 4, `--space-2` 8, `--space-3` 12, `--space-4` 16, `--space-5` 20, `--space-6` 24, `--space-8` 32.
- Tinggi kontrol: reguler 24 px (gaya macOS), besar 32 px (hanya tombol utama Mulai/Berhenti dan onboarding).
- Radius: `--radius-control` 6, `--radius-group` 10, `--radius-overlay` 14.
- Padding konten layar: 24 px kiri-kanan, 20 px atas.
- Lebar maksimum kolom konten: 640 px (baris pengaturan tidak boleh melar selebar jendela).

### 3.4 Elevasi
- Satu-satunya bayangan: popover/menu (`0 8px 24px rgba(0,0,0,.18)`). Grup dan kartu tidak berbayang.

### 3.5 Gerak (motion)
- Durasi: 120 ms (hover/tekan), 180 ms (muncul/hilang), 240 ms (perpindahan layar). Easing `cubic-bezier(.2,0,0,1)`.
- Tidak ada animasi berulang kecuali: titik rekam (pulsa 1 s), meter level, dan indikator "sedang berbicara" di overlay.
- `prefers-reduced-motion: reduce` → semua transisi jadi instan, pulsa diganti titik statis.

### 3.6 Ikon
- Satu set saja: **Lucide** (lisensi ISC), stroke 1.5, ukuran 16 px di kontrol, 14 px di overlay, 20 px di sidebar. Tidak mencampur set lain.
- Ikon tanpa teks wajib punya `aria-label` dan tooltip.
- Ikon menu bar adalah template image monokrom (agar mengikuti tema menu bar), 18×18 pt, dengan varian per status (§5.10).

### 3.7 Komponen dasar
Setiap komponen wajib punya state: default, hover, pressed, focus-visible, disabled, dan bila relevan loading/error. Fokus keyboard: ring 3 px `--accent` opasitas .5, offset 1 px, hanya untuk `:focus-visible`.

| Komponen | Spesifikasi |
|---|---|
| **Button** | Varian: `primary` (latar aksen, maks satu per layar), `secondary` (default), `destructive` (teks merah; latar merah hanya di dialog konfirmasi), `plain` (tanpa border, untuk aksi tersier). Loading: label tetap, spinner 12 px menggantikan ikon kiri, lebar tidak berubah. |
| **Segmented control** | Untuk 2–4 pilihan yang saling eksklusif dan berlaku seketika (mode keluar, tempo, sumber suara). `role="radiogroup"`, panah kiri/kanan memindah pilihan. Segmen nonaktif punya tooltip alasan. |
| **Select (popup button)** | Untuk ≥ 5 pilihan atau daftar dinamis (bahasa, perangkat, voice). Opsi yang tidak tersedia tampil abu-abu dengan keterangan ("Perlu diunduh"). |
| **Toggle (switch)** | Untuk pengaturan on/off yang berlaku seketika. Label di kiri, switch di kanan. Tidak dipakai untuk aksi. |
| **Settings row** | Grid dua kolom: label + teks bantu (kiri, maks 60%), kontrol (kanan, rata kanan). Baris dipisah garis 1 px di dalam satu grup. |
| **Group** | Kontainer baris dengan judul `--text-headline` di luar kotak, radius 10, border 1 px. Pengganti `.card` saat ini. |
| **Status badge** | Titik 8 px + teks. Varian: neutral, live, warn, danger, ai. |
| **Banner** | Inline di atas konten layar. Varian info/warn/danger. Berisi: ikon, judul satu kalimat, penjelasan opsional, maks 2 tombol aksi, tombol tutup (kecuali danger yang memblokir). |
| **Toast** | Hanya sukses ("Transkrip disimpan"), pojok kanan bawah jendela, 3 detik, dengan aksi opsional ("Tampilkan di Finder"). |
| **Level meter** | Bar horizontal 4 px tinggi, 10 segmen, hijau → kuning (−12 dBFS) → merah (−3 dBFS). Puncak bertahan 1 dtk. Update ≤ 30 fps. Ada `aria-valuenow` dalam dB yang di-throttle 1 Hz. |
| **Progress** | Determinate bila total diketahui (unduhan): bar + "1,2 GB dari 3,9 GB · 18 MB/dtk · sisa ±2 mnt". Indeterminate hanya bila benar-benar tidak diketahui, selalu dengan teks tahap ("Memasang Python…"). |
| **Keycap** | `kbd` monospace dengan simbol Mac (⌃ ⌥ ⇧ ⌘), bukan "Ctrl+Alt". |
| **Empty state** | Satu kalimat apa yang akan muncul di sini + satu aksi bila ada. Tanpa ilustrasi. |
| **Dialog konfirmasi** | Judul berupa pertanyaan dengan kata kerja ("Hapus suara saya?"), isi menjelaskan akibat, tombol kanan = aksi spesifik ("Hapus"), bukan "OK"/"Ya". Esc = batal. |

## 4. Arsitektur informasi

### 4.1 Permukaan aplikasi
1. **Jendela utama** — persiapan dan pengaturan.
2. **Overlay** — subtitle dan status selama sesi.
3. **Menu bar extra** — kontrol cepat tanpa membuka jendela.
4. **Onboarding** — alur pertama kali di dalam jendela utama (modal penuh).

### 4.2 Jendela utama
- Ukuran default 880 × 620, minimum 760 × 540. Posisi dan ukuran diingat.
- Title bar transparan (`titleBarStyle: "Overlay"`) dengan traffic light di atas sidebar; area atas jendela bisa digeser.
- **Sidebar** (lebar 200 px, vibrancy) berisi, berurutan:

| Item | Ikon (Lucide) | Isi |
|---|---|---|
| Sesi | `radio` | Bahasa, mode, tempo, mulai/berhenti, meter, transkrip langsung ringkas |
| Transkrip | `scroll-text` | Transkrip lengkap sesi berjalan/terakhir, ekspor; riwayat (1.1) |
| Suara | `audio-lines` | Sumber suara, voice sistem, mesin suara, rekam suara saya |
| Model AI | `cpu` | Profil model, provider per tahap, API key, model lokal, pemakaian cloud |
| Perangkat | `cable` | Mic, mic virtual, sumber audio meeting, izin |
| Pengaturan | `settings` | Umum, Overlay, Hotkey, Bahasa, Privasi & data, Lanjutan |
| Tentang | `info` | Versi, lisensi, tautan |

- Di bawah sidebar: **status ringkas sesi** (badge + mode keluar) yang selalu terlihat dari layar mana pun, dan bisa diklik untuk ke layar Sesi.
- Item sidebar punya badge peringatan (titik oranye/merah) bila area itu punya masalah yang memblokir (mis. Perangkat: BlackHole tidak ada).
- Navigasi keyboard: ⌘1…⌘7 pindah layar, ⌘, membuka Pengaturan, ⌘W menutup jendela (sesi tetap jalan), ⌘Q keluar (konfirmasi bila sesi berjalan).

## 5. Spesifikasi layar

Format tiap layar: tujuan, tata letak, elemen, state, dan copy kunci. Copy final berada di file i18n; teks di sini adalah acuan bahasa Indonesia.

### 5.1 Onboarding (FR-ONB)
Modal penuh di jendela utama, satu langkah per halaman, indikator langkah ("Langkah 2 dari 8") di atas, tombol **Kembali** (kiri) dan **Lanjut** (kanan, primary). Setiap langkah prasyarat menampilkan status langsung (✓ hijau dengan teks "Siap", atau aksi perbaikan) dan diperbarui otomatis saat jendela kembali fokus (FR-ONB-4).

| # | Langkah | Isi | Bisa dilewati? |
|---|---|---|---|
| 1 | Selamat datang | Judul "Meeting lintas bahasa, langsung di Mac Anda." Tiga poin: bicara dalam bahasa Anda dan peserta mendengar bahasa mereka; subtitle untuk ucapan peserta; secara default semua diproses di Mac ini tanpa internet, dan provider cloud bisa ditambahkan nanti bila Anda mau. Pemberitahuan sistem: macOS versi X, Apple Silicon (jika tidak memenuhi, tampilkan layar blokir dengan alasan). | — |
| 2 | Bahasa | Pilih bahasa Anda dan bahasa lawan bicara yang paling sering. Status aset dikte dan paket Translate untuk pasangan itu, dengan tombol "Unduh" (dikte) / "Buka pengaturan Terjemahan" (Translate). | Ya |
| 2a | Model AI | Pilihan profil: **Offline** (terpilih, disarankan) atau "Tambahkan provider cloud nanti di Model AI". Tidak ada kolom API key di onboarding, agar pengguna tidak merasa wajib punya akun. | Ya |
| 3 | Mikrofon | Penjelasan kenapa butuh mic → tombol "Izinkan mikrofon" (memicu prompt sistem). Setelah diizinkan: pilih mic + meter level "Coba bicara". | Tidak |
| 4 | Mic virtual | Penjelasan BlackHole dalam 2 kalimat (apa itu, kenapa perlu). Status terdeteksi. Jika belum: perintah `brew install blackhole-2ch` dengan tombol salin, atau tautan installer resmi. Catatan: tanpa ini hanya mode Teks. | Ya |
| 5 | Aplikasi meeting | Tab Zoom / Google Meet / Teams, masing-masing 3 langkah teks memilih "BlackHole 2ch" sebagai mikrofon. Tombol **Tes mic virtual** (FR-DEV-6). Penjelasan passthrough (FR-OUT-8) dan saran memakai headphone. | Ya |
| 6 | Subtitle peserta | Penjelasan izin "Rekam Audio Sistem" dan untuk apa dipakai → tombol izin. Pengingat persetujuan (FR-TRN-5). | Ya |
| 7 | Selesai | Ringkasan status semua prasyarat. Tombol **Buka Easy Meeting**. Tautan sekunder "Siapkan suara saya" (ke layar Suara). | — |

### 5.2 Sesi
Tujuan: menyiapkan dan memulai sesi dalam ≤ 3 klik, dan memantau keadaan bila jendela dibuka.

Tata letak (atas ke bawah, kolom 640 px):

```
┌ Sesi ─────────────────────────────────────────── [● Live 12:04] ┐
│                                                                 │
│  [Banner bila ada masalah yang memblokir]                       │
│                                                                 │
│  Bahasa saya          Bahasa mereka                             │
│  [Indonesia     ▾]  ⇄ [Jepang       ▾]        [   Mulai   ]     │
│                                                                 │
│  Yang didengar peserta                                          │
│  [ Asli | Teks | Suara ]                       [Bisukan]        │
│  "Peserta hanya mendengar terjemahan dengan suara sistem."      │
│                                                                 │
│  Tempo terjemahan                                               │
│  [ Langsung | Per kalimat ]                                     │
│  "Diterjemahkan per frasa sambil Anda bicara."                  │
│                                                                 │
│  Model AI   [Offline ▾]   STT Apple · MT Apple · TTS Apple      │
│                                                                 │
│  Subtitle peserta                              [ toggle ]       │
│  Sumber: [Otomatis (Zoom) ▾]                                    │
│                                                                 │
│  ─────────────────────────────────────────────────────────────  │
│  Mic   ▮▮▮▮▮▯▯▯▯▯   Ke meeting ▮▮▯▯▯▯▯▯▯▯   Latensi 0,8 dtk      │
│                                                                 │
│  Terakhir                                                       │
│  Saya    Baik, saya kirim besok.                                │
│          明日お送りします。                         [Salin]       │
│  Mereka  よろしくお願いします。                                  │
│          Mohon kerja samanya.                                   │
│                                   [Lihat transkrip lengkap →]   │
└─────────────────────────────────────────────────────────────────┘
```

Elemen dan aturan:
- **Header**: judul layar + status badge sesi dengan durasi (tabular, `mm:ss`, `h:mm:ss` setelah 1 jam).
- **Bahasa**: dua select dan tombol tukar (⇄, ikon `arrow-left-right`, tooltip "Tukar bahasa"). Selama sesi, select bahasa saya tetap aktif untuk berpindah antara bahasa utama dan sekunder (FR-SES-5); select bahasa mereka nonaktif dengan teks bantu "Berhentikan sesi untuk mengganti bahasa mereka."
- **Tombol Mulai/Berhenti**: ukuran besar (32 px), lebar tetap 120 px. Mulai = primary. Berhenti = secondary. Saat Menyiapkan: label "Menyiapkan…" dengan spinner, nonaktif. Shortcut ⌘↩ dan hotkey global ⌃⌥S.
- **Yang didengar peserta**: segmented Asli/Teks/Suara dengan keycap kecil (⌃⌥1/2/3) di tooltip. Kalimat penjelas di bawahnya selalu sesuai kombinasi mode × sumber suara × bisu (tabel copy §9.3). Segmen Asli dan Suara nonaktif tanpa BlackHole, dengan tooltip "Pasang BlackHole untuk mengirim suara ke meeting."
- **Bisukan**: tombol toggle; saat aktif berubah menjadi badge merah "Bisu — tidak ada suara yang dikirim" dan tombol "Nyalakan suara".
- **Tempo**: segmented + kalimat penjelas.
- **Model AI** (0.5+): select profil + ringkasan provider per tahap dalam satu baris. Tahap yang memakai cloud diberi ikon `cloud` dan warna `--status-cloud`. Tautan "Atur" ke layar Model AI.
- **Subtitle peserta** (0.2+): toggle + select sumber. Bila izin belum diberikan, toggle membuka langkah izin.
- **Bar meter**: meter mic dan meter ke meeting (FR-DEV-5), latensi ucapan terakhir (FR-MET-2). Saat tidak ada sesi, meter tetap aktif (passthrough) dengan label "Ke meeting (mic asli)".
- **Terakhir**: 2 ucapan terakhir per arah, dengan tombol Salin muncul pada baris (selalu terlihat untuk keyboard/VoiceOver, opasitas rendah sampai hover). Tautan ke layar Transkrip.

State:
| State | Tampilan |
|---|---|
| Prasyarat memblokir (mic ditolak) | Banner danger dengan aksi "Buka Pengaturan Sistem"; tombol Mulai nonaktif dengan teks bantu. |
| BlackHole tidak ada | Banner warn "Hanya mode Teks yang tersedia" + aksi "Cara memasang". Mulai tetap aktif. |
| Belum mulai | Bagian Terakhir: empty state "Ucapan dan terjemahan akan muncul di sini setelah sesi dimulai." |
| Menyiapkan | Tombol loading; badge "Menyiapkan…"; jika > 3 dtk, teks tahap ("Mengunduh model dikte Indonesia… 40%"). |
| Live | Badge hijau "Live" + durasi. |
| Fallback aktif (clone gagal, helper restart) | Banner warn non-blok, misal "Suara saya tidak tersedia, terjemahan memakai suara sistem." Aksi: "Coba lagi". |
| Gagal | Badge merah "Gagal", banner danger dengan alasan + "Mulai ulang" + "Salin detail". |

### 5.3 Transkrip (FR-TRN)
- Toolbar atas: judul sesi ("Sesi hari ini, 14.02 · 32 mnt"), filter segmented **Semua / Saya / Mereka**, kolom cari (⌘F), tombol **Ekspor** (menu: Markdown, Teks, SRT), tombol **Salin semua**, menu ⋯ (Bersihkan).
- Daftar: setiap ucapan satu blok. Kolom kiri 72 px: waktu relatif (`12:04`) dan label arah. Kanan: teks asli (`--text-secondary`), terjemahan (`--text-primary`). Ucapan sementara miring dengan opasitas .6; dibatalkan dicoret dengan label "dibatalkan".
- Auto-scroll ke bawah hanya bila pengguna sudah berada di bawah; jika pengguna menggulir ke atas, tampilkan tombol mengambang kecil "Ucapan baru ↓".
- Virtualisasi daftar wajib di atas 500 baris.
- "Bersihkan" meminta konfirmasi bila transkrip belum diekspor.
- Empty state: "Belum ada percakapan di sesi ini."
- Riwayat (1.1, bila FR-TRN-3 nyala): kolom kiri daftar sesi per tanggal.

### 5.4 Suara (FR-VOI)
Tiga grup:

**Grup 1 — Suara terjemahan**
- Segmented **Suara sistem | Suara saya**. Bila Suara saya dipilih tapi belum siap, teks bantu "Sampai suara saya siap, terjemahan memakai suara sistem." dan status badge warn.
- Untuk tiap bahasa mereka yang dipakai: select voice sistem (nama + kualitas: "Kyoko (Ditingkatkan)") + tombol pratinjau (ikon `play`). Opsi "Unduh voice lain…" membuka Pengaturan Sistem → Aksesibilitas → Konten Lisan.

**Grup 2 — Mesin suara (clone)**
- Baris status: badge + teks.

| State mesin | Badge | Teks | Aksi |
|---|---|---|---|
| Belum dipasang | neutral "Belum dipasang" | "Butuh ±4 GB ruang disk. Diunduh sekali dari Hugging Face dan PyPI, lalu berjalan offline." | **Pasang mesin suara…** (membuka dialog konfirmasi yang mencantumkan ukuran, lokasi, sumber) |
| Mengunduh | warn "Mengunduh" | Progress determinate per tahap: Python → paket → model | **Batalkan** |
| Memuat | warn "Memuat model" | "Biasanya 5–10 detik." | — |
| Perlu suara | warn "Perlu rekaman" | "Rekam suara Anda di bawah." | — |
| Siap | live "Siap" | Memori terpakai ("2,1 GB RAM") | **Matikan** (plain) |
| Gagal | danger "Gagal" | Alasan singkat + "Detail" (isi `sidecar.log` terakhir, bisa disalin) | **Coba lagi** |

**Grup 3 — Rekaman suara saya**
- Sebelum rekaman pertama: kotak persetujuan (FR-VOI-5) dengan checkbox; tombol Rekam nonaktif sampai dicentang.
- Select naskah (Inggris (disarankan) / Indonesia).
- Naskah dalam blok kutipan `--text-headline`, line-height 1.5, maks 60 karakter per baris.
- Saat merekam: border kiri naskah merah, titik rekam berdenyut, timer `0:12 / 0:25`, meter level besar (8 px), tombol **Selesai** (nonaktif < 8 dtk, tooltip "Minimal 8 detik") dan **Batal**. Otomatis berhenti di 30 dtk.
- Setelah selesai: hasil pemeriksaan kualitas (FR-VOI-7) sebagai daftar ✓/! ("Durasi 14 dtk ✓", "Volume cukup ✓", "Ada clipping !"). Tombol **Putar rekaman**, **Dengarkan contoh** (dalam bahasa mereka), **Rekam ulang**, dan **Hapus suara saya** (destructive, dengan konfirmasi).
- Teks bantu permanen: "Rekaman hanya disimpan di Mac ini: ~/Library/Application Support/…" dengan tombol "Tampilkan di Finder".

### 5.4a Model AI (FR-PRV)
Tujuan: memilih di mana setiap tahap diproses, dengan konsekuensi privasi dan biaya yang selalu jelas.

**Grup 1 — Profil**
- Empat kartu pilihan (radio) dalam satu baris: **Offline**, **Seimbang**, **Cloud simultan**, **Kustom**. Tiap kartu: nama, satu kalimat ("Semua di Mac ini. Tanpa internet."), dan tiga label fakta: Privasi (Lokal / Sebagian cloud / Cloud), Biaya (Gratis / Bayar per pemakaian), Latensi tipikal. Kartu yang butuh key yang belum ada tetap bisa dipilih, tapi menampilkan "Butuh API key" dan mengarahkan ke Grup 3.

**Grup 2 — Tahap** (aktif penuh di Kustom, hanya-baca di profil lain)
- Tabel: baris = tahap (Ucapan → teks, Terjemahan, Suara, atau satu baris Speech-to-speech bila S2S dipilih), kolom = Arah keluar, Arah masuk. Tiap sel adalah select provider dengan label Lokal/Cloud. Provider yang tidak mendukung bahasa sesi tampil nonaktif dengan alasan (FR-PRV-9).
- Untuk provider MT berbasis LLM: disclosure "Gaya terjemahan" berisi formalitas (Normal / Sopan / Sangat sopan, mis. keigo), jumlah ucapan konteks, dan tautan ke glosarium.

**Grup 3 — Provider cloud**
- Satu baris per provider: logo **tidak** dipakai (hindari aset merek pihak ketiga), cukup nama + status badge (Belum diatur / Key tersimpan ··· a1B2 / Key ditolak) + tombol **Atur…**.
- Sheet "Atur provider": kolom API key (input password, tempel diizinkan, tidak pernah ditampilkan ulang), base URL untuk endpoint kustom, tombol **Tes key** dengan hasil inline, tautan "Cara mendapatkan API key" dan "Kebijakan privasi provider", tombol **Hapus key** (destructive).
- Persetujuan pertama (FR-PRV-6) tampil sebagai dialog saat provider dipakai pertama kali: "Kirim audio ke Google Gemini?" — isi menyebut data yang dikirim, bahwa biaya ditanggung akun Anda, dan tautan kebijakan. Tombol: Batal / Izinkan.

**Grup 4 — Model lokal** (FR-PRV-13)
- Daftar model: nama, fungsi, ukuran, status (Terpasang / Belum / Mengunduh x%), tombol Unduh/Hapus. Total ruang disk terpakai di bawahnya.

**Grup 5 — Pemakaian cloud** (FR-PRV-10)
- Sesi ini dan 30 hari terakhir per provider: menit audio, karakter, perkiraan biaya ("perkiraan, tagihan resmi ada di akun provider"). Batas per sesi (opsional).

State penting:
| State | Tampilan |
|---|---|
| Cloud gagal, fallback aktif | Banner warn di layar ini dan Sesi: "Gemini tidak terjangkau. Terjemahan memakai Apple sampai koneksi pulih." Aksi: "Coba sekarang". |
| Key ditolak (401/403) | Badge danger di baris provider + banner dengan aksi "Perbarui key". Tidak dicoba ulang otomatis sampai key diganti. |
| Kuota habis (429) | Banner warn dengan waktu coba lagi bila diketahui. |
| Mode privat aktif | Banner info "Mode privat: semua tahap memakai model lokal." + tombol "Matikan". Grup 2 hanya-baca. |

### 5.5 Perangkat (FR-DEV)
Grup:
1. **Mikrofon**: select perangkat input (BlackHole dan perangkat agregat berisi BlackHole tidak muncul / nonaktif dengan alasan), meter level, toggle "Teruskan mic ke meeting saat tidak ada sesi" (FR-OUT-8).
2. **Mic virtual**: status BlackHole (badge + nama perangkat), tombol **Tes mic virtual**, instruksi per aplikasi meeting (disclosure "Cara memilih di Zoom / Meet / Teams").
3. **Monitor**: toggle "Dengarkan yang dikirim ke meeting", select output, slider volume (FR-OUT-13).
4. **Audio peserta** (0.2+): daftar aplikasi yang terdeteksi sedang memutar audio, dengan radio pilihan + "Otomatis".
5. **Izin**: daftar izin (Mikrofon, Rekam Audio Sistem) dengan status dan tombol "Buka Pengaturan Sistem".
- Peringatan headphone (FR-DEV-4) tampil sebagai banner warn di layar ini dan di Sesi.

### 5.6 Pengaturan
Navigasi sub-bagian dengan segmented/tab di atas: **Umum · Overlay · Hotkey · Bahasa · Privasi & data · Lanjutan**.

- **Umum**: bahasa antarmuka (Otomatis/Indonesia/English), buka saat login, tampilkan di Dock, periksa pembaruan otomatis (default mati, FR-SET-6), "Tampilkan onboarding lagi".
- **Overlay**: tampilkan overlay saat sesi dimulai, ukuran teks (S/M/L/XL dengan pratinjau langsung), opasitas latar (slider 40–90%), jumlah baris (1–5), tampilkan teks asli, tampilkan latensi, sembunyikan dari share screen (default nyala, FR-OVL-2), klik tembus, tombol "Kembalikan posisi default".
- **Hotkey**: tabel aksi × kombinasi. Klik sel → mode rekam ("Tekan kombinasi baru…", Esc batal, ⌫ hapus). Konflik ditampilkan merah di baris dengan alasan. Tombol "Kembalikan default".
- **Bahasa**: bahasa sekunder untuk tukar cepat; daftar bahasa dengan status aset dikte dan paket Translate; glosarium (1.1).
- **Privasi & data**: simpan riwayat transkrip (1.1), log verbose (dengan peringatan bahwa log akan berisi teks ucapan), lokasi data + ukuran per kategori (suara, model, riwayat, log) dengan tombol hapus masing-masing, **Hapus semua data…** (FR-SET-3).
- **Lanjutan**: ambang pemotongan (FR-OUT-12) dengan nilai default yang terlihat dan "Kembalikan default", nama perangkat mic virtual (1.1), **Salin info diagnostik** (FR-SET-5), "Buka folder log".

### 5.7 Tentang
Nama aplikasi, versi + commit, tautan Repositori / Laporkan masalah / Kebijakan privasi (`PRIVACY.md`), daftar lisensi pihak ketiga (dapat digulir), pernyataan singkat: "Easy Meeting tidak punya server dan tidak memakai telemetri. Data hanya dikirim ke provider cloud yang Anda pilih sendiri."

### 5.8 Dialog dan alur khusus
- **Keluar saat sesi berjalan**: "Hentikan sesi dan keluar?" — "Peserta meeting tidak akan mendengar Anda sampai Anda memilih mikrofon lain di aplikasi meeting." Tombol: Batal / Keluar.
- **Pasang mesin suara**: judul "Pasang mesin suara?" — daftar: ukuran ±4 GB, lokasi, sumber unduhan, "Setelah ini, semuanya berjalan offline." Tombol: Batal / Pasang.
- **Hapus suara saya**: "Hapus suara saya?" — "Rekaman dan data clone akan dihapus dari Mac ini. Terjemahan akan memakai suara sistem." Tombol: Batal / Hapus.
- **Hapus semua data**: daftar kategori + total ukuran; tombol "Hapus semua" baru aktif setelah 2 detik.

### 5.9 Notifikasi sistem
Notifikasi macOS (Notification Center) hanya untuk kejadian saat jendela tidak terlihat dan butuh perhatian: sesi gagal, BlackHole/mic terputus selama sesi, unduhan mesin suara selesai/gagal. Tidak untuk hal rutin.

### 5.10 Menu bar extra (FR-MB)
- Ikon template dengan varian: idle (outline), live (terisi), bisu (dicoret), suara AI aktif (titik kecil), cloud aktif (lengkung awan kecil), error (tanda seru). Bentuk harus terbedakan tanpa warna.
- Menu:
```
● Live · Indonesia → Jepang · 12:04
─────────────────────────────
Berhenti                        ⌃⌥S
─────────────────────────────
✓ Suara          ⌃⌥3
  Teks           ⌃⌥2
  Asli           ⌃⌥1
Bisukan          ⌃⌥M
Tukar ke Inggris ⌃⌥L
Mode privat (semua lokal) ⌃⌥P
Profil model         ▸
─────────────────────────────
Sembunyikan overlay   ⌃⌥H
Buka Easy Meeting
─────────────────────────────
Keluar                          ⌘Q
```

## 6. Overlay

### 6.1 Tujuan
Dibaca dalam satu lirikan saat menatap jendela meeting. Menjawab tiga hal: apa yang mereka katakan (terjemahan), apa yang saya katakan dan sudah terkirim, dan apa yang sedang didengar peserta.

### 6.2 Tata letak
```
┌─────────────────────────────────────────────────────────────────────┐
│ MEREKA  この件は来週までに確認します                                  │
│         Hal ini akan kami cek sebelum minggu depan.                 │
│ SAYA    Baik, saya tunggu kabarnya.                                 │
│         承知しました。ご連絡をお待ちしております。       ▶ berbicara   │
│─────────────────────────────────────────────────────────────────────│
│ ● Live  ID→JA   [SUARA AI]  [CLOUD]   Langsung   0,8 dtk            │
└─────────────────────────────────────────────────────────────────────┘
```
- Ukuran default 900 × 168 px, di tengah bawah layar utama, 48 px di atas Dock. Ukuran minimum 480 × 96.
- Latar `rgba(20,20,20,var(--overlay-opacity))` default .72, radius 14, padding 12/16. Tidak ada border; bayangan tidak ada (sudah transparan).
- Baris ucapan: label arah (kolom 64 px, `--text-caption` kapital-kecil, opasitas .65, "MEREKA"/"SAYA"; bukan bendera), lalu teks.
  - Untuk **Mereka**: teks terjemahan (bahasa saya) besar, teks asli kecil di atasnya (bisa disembunyikan).
  - Untuk **Saya**: teks asli saya kecil, terjemahan yang dikirim besar.
- Baris terbaru di bawah. Baris lama memudar (opasitas .5) dan keluar di atas; jumlah baris sesuai pengaturan (default 2 ucapan).
- Teks panjang dipotong di 2 baris dengan elipsis di awal (yang terlihat bagian terbaru), bukan di akhir.
- Footer 20 px: status sesi, pasangan bahasa (kode kapital), **chip apa yang didengar peserta**, tempo, latensi (opsional).

### 6.3 Tipografi overlay
| Ukuran setting | Teks utama | Teks sekunder |
|---|---|---|
| S | 15 / 20, 600 | 11 / 14 |
| M (default) | 19 / 25, 600 | 12 / 16 |
| L | 24 / 31, 600 | 14 / 18 |
| XL | 30 / 38, 600 | 16 / 21 |
- Warna teks utama `#FFFFFF`, sekunder `rgba(255,255,255,.70)`. Kontras terhadap latar terburuk (opasitas 40% di atas latar putih) harus tetap ≥ 4.5:1; untuk itu, teks diberi `text-shadow: 0 1px 2px rgba(0,0,0,.6)`.
- Teks CJK memakai font sistem yang sama (fallback otomatis ke Hiragino); jangan memaksa font Latin yang merusak glyph.

### 6.4 Chip "yang didengar peserta"
Selalu terlihat saat sesi berjalan (prinsip 2).

| Kondisi | Chip | Warna |
|---|---|---|
| Mode Suara, sumber Suara saya, mesin siap | `SUARA AI (SAYA)` | `--status-ai` |
| Mode Suara, suara sistem atau fallback | `SUARA SISTEM` | `--status-ai` |
| Mode Teks | `SUARA ASLI · teks` | neutral |
| Mode Asli | `SUARA ASLI` | neutral |
| Bisu | `BISU` | `--status-danger` |
| Tanpa BlackHole | `MIC FISIK` | warn |

Chip **`CLOUD`** (ikon `cloud`, warna `--status-cloud`) tampil di sebelahnya selama ada tahap aktif yang memakai provider cloud (FR-PRV-7); tooltip/VoiceOver menyebut provider dan tahapnya. Saat Mode privat aktif, chip berganti `PRIVAT` (neutral, ikon `lock`).

### 6.5 State overlay
| State | Tampilan |
|---|---|
| Tidak ada sesi | Overlay disembunyikan (default) atau, bila pengguna memilih tetap tampil, satu baris "Easy Meeting siap · ⌃⌥S untuk mulai". |
| Live, belum ada ucapan | "Silakan bicara…" opasitas .6. |
| Pengguna sedang bicara | Partial teks asli muncul langsung, miring opasitas .7; titik "mendengar" kecil di label SAYA. |
| Menerjemahkan | Baris final teks asli; tempat terjemahan menampilkan tiga titik statis (bukan spinner) sampai terjemahan datang. |
| Suara terjemahan diputar | Ikon `volume-2` + "berbicara" di kanan baris; hilang saat selesai. |
| Dibatalkan (⌃⌥X) | Terjemahan dicoret 1 detik lalu memudar. |
| Fallback aktif | Chip footer berubah + teks footer warn singkat ("suara sistem: mesin suara berhenti") selama 5 dtk. |
| Umpan balik hotkey (FR-KEY-3) | Pill di tengah atas overlay selama 1,2 dtk: "Mode: Suara", "Bisu", "Bahasa: Inggris". |
| Error sesi | Footer merah dengan alasan singkat; isi transkrip tetap. |

### 6.6 Interaksi
- Seluruh overlay area geser (drag region "deep", sudah ada).
- Hover memunculkan tombol kecil di kanan atas: **Sembunyikan** dan menu ⋯ (ukuran teks, klik tembus, buka jendela utama). Tidak muncul saat klik tembus aktif.
- Klik dua kali pada baris menyalin terjemahannya, dengan umpan balik "Disalin".
- Overlay tidak mencuri fokus dari aplikasi meeting saat muncul atau diperbarui.

## 7. Pola perilaku lintas layar

### 7.1 Umpan balik aksi
- Aksi < 100 ms: tanpa indikator.
- 100 ms–1 dtk: state pressed + kontrol nonaktif sementara.
- > 1 dtk: spinner di tombol + teks tahap.
- Aksi tidak boleh dijalankan ganda karena klik berulang.

### 7.2 Loading dan proses panjang
- Sebutkan apa yang dilakukan ("Mengunduh model dikte Indonesia"), bukan "Memuat".
- Bila > 10 dtk dan durasi diketahui, tampilkan perkiraan sisa waktu.
- Proses panjang harus bisa dibatalkan dan tidak memblokir navigasi ke layar lain.

### 7.3 Format pesan error
Setiap error yang tampil ke pengguna punya tiga bagian:
1. **Apa yang terjadi**, dalam bahasa pengguna, satu kalimat. ("Mikrofon tidak bisa dibuka.")
2. **Kenapa (bila diketahui)** dan **apa yang harus dilakukan**, dengan tombol aksi bila ada. ("Easy Meeting belum diberi izin mikrofon. [Buka Pengaturan Sistem]")
3. **Detail teknis** tersembunyi di balik "Detail", bisa disalin, untuk dilampirkan di issue.

Katalog error disimpan sebagai kode stabil `SCREAMING_SNAKE_CASE` di `crates/em-core/src/error.rs` (mis. `MIC_MISSING`, `INPUT_IS_VIRTUAL_MIC`, `VIRTUAL_MIC_LOST`, `HELPER_STOPPED`, `TRANSLATE_FAILED`, `VOICE_UV_MISSING`, `VOICE_ENGINE_STOPPED`, `EXPORT_FAILED`, dan untuk provider `PROVIDER_AUTH`, `PROVIDER_QUOTA`, `PROVIDER_NETWORK`, `PROVIDER_UNSUPPORTED_LANG`, …). Backend mengirim kode + detail; teks pengguna berasal dari file i18n. Backend tidak boleh mengirim kalimat UI dalam bahasa tertentu (saat ini pesan Rust berbahasa Indonesia; harus dipindahkan).

### 7.4 Status disinkronkan
- Status dari backend adalah satu-satunya sumber kebenaran (event `status`). UI tidak menyimpan salinan state yang bisa berbeda (contoh yang harus dihindari: `myLang` lokal di ControlPanel yang tidak sinkron dengan hotkey).
- Perubahan dari hotkey atau menu bar tercermin di semua jendela ≤ 100 ms.

### 7.5 Ukuran jendela
- Semua layar berfungsi di ukuran minimum 760 × 540 tanpa scroll horizontal. Scroll vertikal hanya di area konten, sidebar dan header tetap.

## 8. Aksesibilitas (NFR-A)

| ID | Requirement |
|---|---|
| A1 | Semua kontrol bisa dijangkau dengan Tab/Shift-Tab (dengan "Navigasi keyboard" macOS aktif) dan dioperasikan dengan Space/Enter/panah. Urutan fokus mengikuti urutan visual. |
| A2 | Semua kontrol punya nama aksesibel. Segmented control memakai `radiogroup`/`radio`; toggle memakai `switch`; meter memakai `meter`/`progressbar`. |
| A3 | Perubahan status penting diumumkan lewat live region `polite`: sesi mulai/berhenti, mode berubah, bisu, fallback, error. Terjemahan baru di layar Sesi **tidak** diumumkan otomatis (terlalu berisik) kecuali pengguna menyalakan "Bacakan terjemahan peserta" (untuk pengguna VoiceOver). |
| A4 | Overlay dapat diakses VoiceOver sebagai jendela dengan label "Subtitle Easy Meeting"; isinya bisa dibaca. |
| A5 | Kontras sesuai §3.2. Lulus pemeriksaan otomatis (axe) di test UI untuk setiap layar, mode terang dan gelap. |
| A6 | Menghormati `prefers-reduced-motion`, `prefers-contrast`, dan ukuran teks sistem (Dynamic Type tidak tersedia di web; sediakan skala UI 100/115/130% di Pengaturan → Umum). |
| A7 | Target klik minimum 24 × 24 px (WCAG 2.2 2.5.8). |
| A8 | Tidak ada informasi yang hanya tersedia lewat hover. |

## 9. Pedoman bahasa (copy)

### 9.1 Nada
- Sapaan **"Anda"** di seluruh UI berbahasa Indonesia. README dan dokumen pengguna disesuaikan (saat ini README memakai "kamu").
- Kalimat pendek, kata kerja aktif, tanpa jargon teknis di layar utama (tidak ada "sidecar", "PCM", "epoch", "helper"). Istilah teknis boleh di Lanjutan dan Detail error.
- Tombol berupa kata kerja: "Mulai", "Rekam suara", "Ekspor", bukan "OK".
- Tidak memakai tanda seru, kecuali tidak ada.
- Satuan: "dtk", "mnt", "GB" (versi Inggris: "s", "min", "GB"). Desimal mengikuti locale.

### 9.2 Glosarium label (id / en)
| Konsep | Indonesia | English |
|---|---|---|
| Session | Sesi | Session |
| Start / Stop | Mulai / Berhenti | Start / Stop |
| My language | Bahasa saya | My language |
| Their language | Bahasa mereka | Their language |
| What participants hear | Yang didengar peserta | What participants hear |
| Mode: passthrough | Asli | Original |
| Mode: text | Teks | Text |
| Mode: voice | Suara | Voice |
| Mute | Bisukan / Bisu | Mute / Muted |
| Cancel speech | Batalkan suara | Cancel speech |
| Pace: live / sentence | Langsung / Per kalimat | Live / Per sentence |
| System voice / My voice | Suara sistem / Suara saya | System voice / My voice |
| Voice engine | Mesin suara | Voice engine |
| Virtual mic | Mic virtual | Virtual mic |
| Participant subtitles | Subtitle peserta | Participant subtitles |
| Transcript | Transkrip | Transcript |
| Me / Them (overlay) | SAYA / MEREKA | ME / THEM |
| AI model / profile | Model AI / Profil | AI models / Profile |
| Provider | Provider | Provider |
| Local / Cloud | Lokal / Cloud | Local / Cloud |
| API key | API key | API key |
| Private mode | Mode privat | Private mode |
| Speech-to-speech | Speech-to-speech | Speech-to-speech |

Label kode lama `off`/"Mati" diganti "Asli" karena "Mati" terdengar seperti mic dimatikan, padahal suara asli tetap dikirim.

### 9.3 Kalimat penjelas "yang didengar peserta"
| Kondisi | Kalimat |
|---|---|
| Suara + suara saya siap | "Peserta hanya mendengar terjemahan dengan suara Anda (AI). Suara asli Anda tidak dikirim." |
| Suara + suara sistem | "Peserta hanya mendengar terjemahan dengan suara sistem. Suara asli Anda tidak dikirim." |
| Suara + suara saya belum siap | "Peserta mendengar terjemahan dengan suara sistem sampai suara Anda siap." |
| Teks | "Peserta mendengar suara asli Anda. Terjemahan hanya tampil di layar Anda." |
| Asli | "Peserta mendengar suara asli Anda tanpa terjemahan." |
| Bisu | "Peserta tidak mendengar apa pun dari Anda." |
| Bahasa sama | "Bahasa Anda sama dengan bahasa mereka, jadi suara asli diteruskan." |
| Tanpa BlackHole | "Aplikasi meeting memakai mic fisik Anda. Terjemahan hanya tampil di layar." |

## 10. Implementasi frontend

| Topik | Keputusan |
|---|---|
| Struktur | `ui/src/screens/` (satu folder per layar), `ui/src/components/` (komponen dasar §3.7), `ui/src/overlay/`, `ui/src/i18n/{id,en}.json`, `ui/src/styles/tokens.css`. |
| Styling | CSS Modules atau CSS biasa dengan token; tanpa framework utility besar dan tanpa library komponen web generik (tampilannya bukan Mac). Komponen ditulis sendiri sesuai §3.7. |
| Ikon | `lucide-react`, impor per ikon. |
| i18n | Library ringan (mis. `i18next` atau implementasi kecil sendiri); kunci bertingkat per layar; test yang gagal bila ada kunci hilang di salah satu bahasa. |
| State | Status backend lewat satu hook (`useStatus`), tanpa duplikasi state lokal (§7.4). Pengaturan UI lokal (ukuran overlay dsb.) disimpan lewat backend (FR-SET-1). |
| Routing | Tanpa router berbasis URL; state layar aktif sederhana + ⌘1…6. |
| Test | Vitest + Testing Library untuk setiap komponen dasar (semua state), test snapshot terkontrol untuk overlay di semua state §6.5, `axe-core` untuk A5. |
| Performa | Overlay tidak boleh re-render seluruh daftar untuk setiap partial; target ≤ 4 ms per update di M1. |
| Tauri | `contentProtected` untuk overlay (FR-OVL-2), `titleBarStyle: Overlay` untuk jendela utama, CSP aktif (NFR-S4), state jendela disimpan (plugin window-state). |

## 11. Definition of Done untuk perubahan UI

Sebelum PR UI di-merge:
- [ ] Mengikuti token (§3); tidak ada nilai literal warna/ukuran/radius baru.
- [ ] Tidak melanggar daftar X1–X16 (§2).
- [ ] Semua state komponen/layar yang disentuh sudah dibuat: kosong, memuat, error, nonaktif (dengan alasan), sukses.
- [ ] Bekerja di mode terang dan gelap, dan di ukuran jendela minimum.
- [ ] Bisa dioperasikan dengan keyboard saja; VoiceOver membacakan nama dan status dengan benar.
- [ ] Semua teks lewat i18n, ada di `id` dan `en`, mengikuti glosarium §9.2.
- [ ] Screenshot sebelum/sesudah (terang dan gelap) dilampirkan di PR.
- [ ] Test komponen ditambahkan/diperbarui; `npm test` dan pemeriksaan axe lulus.
