# Easy Meeting — Product Requirements (PRD)

| | |
|---|---|
| Versi dokumen | 1.0 |
| Tanggal | 2026-11-26 |
| Status | Draft untuk ditinjau pemilik. Kolom Status diperbarui 2026-11-26 setelah implementasi tahap 0.2–0.5 |
| Menggantikan | Bagian "Pengguna" dan "Non-goals: distribusi publik" di `docs/superpowers/specs/2026-11-25-easy-meeting-design.md`. Keputusan arsitektur di §11–12 spec itu tetap berlaku. |
| Dokumen terkait | `02-ui-ux-spec.md` (seluruh requirement UI), `03-open-source-readiness.md` (repo, rilis, lisensi, kontribusi) |

Cara membaca:
- Setiap requirement punya ID (`FR-…`, `NFR-…`) supaya bisa dirujuk di issue, PR, dan test.
- Prioritas memakai MoSCoW: **M** = wajib untuk rilis yang ditandai, **S** = sebaiknya ada, **C** = boleh menyusul, **W** = sengaja tidak dikerjakan di rilis ini.
- Kolom **Rilis** merujuk ke roadmap di §9.
- **Status** saat dokumen ditulis: ✅ sudah ada di kode, 🟡 ada sebagian, ⬜ belum ada.
- Kata "harus" berarti wajib. Kata "sebaiknya" berarti boleh dilanggar dengan alasan tertulis di PR.

---

## 1. Ringkasan produk

Easy Meeting adalah aplikasi desktop macOS, open source, yang membuat meeting lintas bahasa bisa berjalan dua arah tanpa penerjemah manusia, dan tanpa harus memakai cloud:

- **Arah keluar (saya → mereka).** Pengguna bicara dalam bahasanya. Peserta Zoom, Google Meet, atau Microsoft Teams mendengar terjemahan dalam bahasa mereka, dengan suara pengguna sendiri (clone lokal) atau suara sistem macOS. Audio masuk ke meeting lewat mic virtual.
- **Arah masuk (mereka → saya).** Suara peserta lain ditangkap dari aplikasi meeting, lalu tampil sebagai subtitle terjemahan di overlay.

Prinsip yang membedakan Easy Meeting dari produk lain:
1. **Local-first, cloud opsional.** Secara default pengenalan suara, terjemahan, dan sintesis suara berjalan di Mac tanpa akun, API key, atau biaya. Pengguna yang menginginkan kualitas atau kecepatan lain bisa menambahkan provider cloud dengan API key miliknya sendiri (BYOK), per tahap, dan selalu tahu kapan cloud dipakai (FR-PRV).
2. **Tanpa bot meeting.** Tidak ada peserta tambahan yang ikut join. Aplikasi meeting cukup melihat mic biasa.
3. **Suara sendiri, bukan suara orang lain.** Clone hanya untuk suara pemilik Mac, dengan persetujuan eksplisit.

## 2. Masalah dan tujuan

### 2.1 Masalah
- Profesional di Indonesia sering meeting dengan klien atau rekan yang bahasanya berbeda (contoh utama: Jepang). Penerjemah manusia mahal dan tidak selalu ada.
- Fitur terjemahan bawaan Zoom, Meet, dan Teams umumnya berbayar, hanya berupa caption, terikat satu platform, dan mengirim audio ke cloud.
- Solusi berbasis bot (asisten AI yang ikut join) mengganggu peserta dan sering dilarang kebijakan perusahaan klien.

### 2.2 Tujuan produk (diukur di rilis 1.0)

| ID | Tujuan | Ukuran keberhasilan |
|---|---|---|
| G1 | Lawan bicara memahami pengguna dalam bahasa mereka | Di uji meeting sungguhan id→ja, ≥ 90% frasa terjemahan dinilai "dapat dimengerti" oleh penutur asli. |
| G2 | Percakapan tetap mengalir | Jeda dari akhir frasa sampai suara terjemahan mulai di meeting: p50 ≤ 1,0 dtk, p95 ≤ 2,0 dtk (NFR-P1). |
| G3 | Pengguna memahami lawan bicara | Subtitle terjemahan tampil ≤ 1,5 dtk setelah frasa mereka selesai (NFR-P3). |
| G4 | Privasi bisa diverifikasi | Dengan profil Offline: nol koneksi jaringan keluar selama sesi. Dengan cloud: koneksi hanya ke host provider yang dipilih. Keduanya terbukti oleh test otomatis (NFR-S1, NFR-S10). |
| G5 | Orang lain bisa memasang tanpa bantuan | Pengguna baru selesai dari unduh sampai sesi pertama ≤ 15 menit (di luar waktu unduh model) tanpa membaca kode. |

### 2.3 Anti-goals (gagal walaupun fitur "jalan")
- **AG1.** Suara asli pengguna bocor ke meeting saat mode Suara aktif.
- **AG2.** Ada audio, teks, atau metadata percakapan yang keluar dari Mac tanpa pengguna memilih provider cloud secara eksplisit, atau terkirim ke pihak selain provider yang dipilih (termasuk server milik proyek ini).
- **AG3.** Feedback loop: audio yang diputar aplikasi (atau suara lawan bicara dari speaker) masuk lagi ke jalur terjemahan keluar.
- **AG4.** Meeting tiba-tiba hening karena komponen gagal. Setiap kegagalan harus jatuh ke perilaku aman (suara sistem atau mic asli).
- **AG5.** Fitur clone dipakai untuk meniru suara orang lain.
- **AG6.** Overlay subtitle ikut terlihat oleh peserta saat pengguna share screen.

## 3. Persona dan skenario

| Persona | Deskripsi | Kebutuhan utama |
|---|---|---|
| **P1 — Rina, konsultan** (persona utama) | Bahasa Indonesia, bahasa Inggris pasif. Meeting mingguan dengan klien Jepang lewat Zoom. Tidak menulis kode. | Bicara bahasa Indonesia, klien mendengar bahasa Jepang yang sopan. Memahami jawaban klien lewat subtitle. Pemasangan tanpa Terminal. |
| **P2 — Dimas, engineer** | Bahasa Inggris lancar tapi lebih nyaman berbahasa Indonesia saat menjelaskan hal teknis. Daily standup di Google Meet. | Mode Teks untuk sesekali membaca terjemahan, hotkey yang tidak mengganggu, transkrip untuk catatan. |
| **P3 — Kontributor open source** | Developer macOS/Rust yang ingin menambah bahasa atau memperbaiki bug. | Build dari source dalam satu dokumen, test yang bisa jalan tanpa perangkat audio, arsitektur yang jelas. |

Skenario acuan (dipakai untuk test penerimaan manual, lihat §10):
- **S1.** Rina membuka aplikasi untuk pertama kali, menyelesaikan onboarding, lalu memulai meeting Zoom dengan klien Jepang memakai suara sistem.
- **S2.** Rina merekam suaranya, lalu meeting berikutnya memakai suaranya sendiri.
- **S3.** Klien Jepang bicara; Rina membaca subtitle bahasa Indonesia di overlay, lalu menjawab.
- **S4.** Di tengah meeting Rina share screen. Overlay tidak terlihat oleh klien.
- **S5.** Mesin suara clone crash di tengah kalimat. Kalimat itu tetap terdengar dengan suara sistem, dan Rina melihat pemberitahuan yang jelas.
- **S6.** Dimas mengganti bahasanya ke Inggris lewat hotkey tanpa meninggalkan jendela Meet.
- **S7.** Setelah meeting, Rina mengekspor transkrip dan menghapus semua data sesi.

## 4. Ruang lingkup

### 4.1 Platform
- **M** macOS 26 (Tahoe) atau lebih baru, Apple Silicon saja. Alasan: `SpeechAnalyzer`/`DictationTranscriber` dan Core Audio process tap memerlukan versi ini; Qwen3-TTS via MLX memerlukan Apple Silicon.
- **W** Intel Mac, Windows, Linux. Arsitektur tidak boleh menutup kemungkinan port, tetapi tidak ada pekerjaan khusus untuk itu.
- Catatan build yang sudah diketahui: helper Swift harus di-build dengan SDK macOS 27. Dengan SDK 26, Apple Translate melaporkan bahasa terpasang sebagai `notInstalled`. Requirement minimum OS runtime dan SDK build harus dicek ulang dan dicatat di `CONTRIBUTING.md`.

### 4.2 Di luar lingkup (semua rilis yang direncanakan)
- Bot meeting atau integrasi API Zoom/Meet/Teams.
- Membedakan beberapa pembicara di pihak lawan (diarization). Semua suara dari aplikasi meeting dianggap "Mereka".
- Ringkasan atau notulen otomatis dengan LLM.
- Backend atau proxy milik proyek. Aplikasi tidak punya server; panggilan cloud langsung dari Mac ke provider memakai key pengguna (FR-PRV-5).
- Akun pengguna, langganan, atau penjualan kredit API.

### 4.3 Distribusi
- Aplikasi didistribusikan sebagai `.dmg` (arm64) berisi `.app` yang ditandatangani Developer ID dan dinotarisasi Apple, di-host di **GitHub Releases**.
- Website (landing page, dokumentasi, tombol unduh) di-host terpisah, misalnya di **Vercel**, sebagai situs statis. Website tidak memproses data pengguna dan tidak menyimpan file `.dmg`; tombol unduh mengarah ke GitHub Releases. Detail di `03-open-source-readiness.md` §6–§6a.
- Driver mic virtual buatan sendiri. Aplikasi memakai BlackHole (lihat FR-DEV-3).

## 5. Konsep dan istilah

Istilah di bawah dipakai konsisten di kode, UI, dan dokumentasi. Daftar label UI lengkap ada di `02-ui-ux-spec.md` §9.

| Istilah | Arti |
|---|---|
| **Sesi** | Rentang waktu antara klik Mulai dan Berhenti. Penerjemahan hanya terjadi di dalam sesi. |
| **Arah keluar** | Ucapan pengguna → terjemahan → meeting. |
| **Arah masuk** | Audio aplikasi meeting → subtitle terjemahan di overlay. |
| **Mode keluar** | Apa yang dikirim ke meeting: **Asli** (mic diteruskan tanpa terjemahan), **Teks** (mic diteruskan, terjemahan hanya tampil di layar), **Suara** (hanya terjemahan yang dikirim). Label kode lama `off` = Asli. |
| **Bisu** | Tidak ada audio apa pun yang dikirim ke meeting, apa pun modenya. |
| **Tempo** | Cara memotong ucapan: **Langsung** (per frasa, jeda ≥ 0,18 dtk) atau **Per kalimat** (jeda ≥ 0,6 dtk). |
| **Sumber suara** | Suara yang dipakai untuk terjemahan: **Suara sistem** (AVSpeechSynthesizer) atau **Suara saya** (clone Qwen3-TTS lokal). |
| **Mesin suara** | Proses sidecar Python yang menjalankan model clone. |
| **Helper Apple** | Proses Swift yang menjalankan dikte, terjemahan, dan suara sistem. |
| **Ucapan (utterance)** | Satu potongan teks final dari dikte. Satu ucapan = satu terjemahan = satu klip suara. |
| **Epoch batal** | Penghitung yang naik setiap pembatalan; ucapan dari epoch lama tidak boleh diputar. |
| **Tahap** | Satu langkah pipeline: STT, MT, TTS, atau S2S (speech-to-speech). |
| **Provider** | Implementasi satu atau beberapa tahap, lokal (Apple, Qwen3, Whisper, LLM lokal) atau cloud (Gemini, OpenAI, dll.). |
| **Profil model** | Kombinasi provider per tahap per arah: Offline, Seimbang, Cloud simultan, atau Kustom. |
| **BYOK** | Bring your own key: pengguna memakai API key dan akun provider miliknya sendiri. |
| **Mode privat** | Sakelar yang memaksa semua tahap memakai provider lokal. |

## 6. Functional requirements

### 6.1 Onboarding dan pemeriksaan sistem (FR-ONB)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-ONB-1 | Saat pertama kali dibuka, aplikasi menampilkan onboarding bertahap (detail layar di UI spec §5.1). Onboarding bisa dilewati per langkah dan dibuka lagi dari Pengaturan. | M | 1.0 | ✅ |
| FR-ONB-2 | Aplikasi memeriksa dan menampilkan status setiap prasyarat: versi macOS, chip Apple Silicon, izin Mikrofon, izin Rekam Audio Sistem (untuk arah masuk), BlackHole terpasang, paket bahasa Apple Translate untuk pasangan yang dipilih, aset dikte untuk bahasa pengguna. | M | 1.0 | 🟡 (mic, BlackHole; paket bahasa belum dicek otomatis) |
| FR-ONB-3 | Setiap prasyarat yang gagal punya satu aksi perbaikan yang jelas: tombol "Buka Pengaturan Sistem" yang langsung membuka panel yang tepat (`x-apple.systempreferences:` URL), tautan unduhan, atau instruksi yang bisa disalin. | M | 1.0 | 🟡 |
| FR-ONB-4 | Pemeriksaan diulang otomatis saat jendela aplikasi kembali fokus, sehingga pengguna tidak perlu restart setelah memberi izin atau memasang BlackHole. | M | 1.0 | ✅ |
| FR-ONB-5 | Onboarding menyertakan langkah "Atur aplikasi meeting" dengan instruksi memilih BlackHole 2ch sebagai mikrofon untuk Zoom, Meet, dan Teams, plus tombol **Tes mic virtual** (FR-DEV-6). | S | 1.0 | ✅ |
| FR-ONB-6 | Aplikasi tidak pernah meminta izin sistem sebelum pengguna sampai di langkah yang menjelaskan alasannya. | M | 1.0 | ✅ |

### 6.2 Sesi (FR-SES)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-SES-1 | Pengguna memilih **bahasa saya** dan **bahasa mereka**, lalu menekan **Mulai**. Status sesi: Belum mulai → Menyiapkan → Live → (Gagal). | M | 0.1 | ✅ |
| FR-SES-2 | Daftar bahasa diambil saat runtime dari kemampuan sistem: bahasa saya = irisan locale `DictationTranscriber` yang didukung dan bahasa sumber Apple Translation; bahasa mereka = bahasa target Apple Translation (dan, untuk arah masuk, locale dikte yang didukung). Daftar hardcode `id/en/ja` dihapus. | M | 1.0 | ⬜ |
| FR-SES-3 | Bahasa yang didukung tetapi asetnya belum terunduh tampil di daftar dengan tanda "Perlu diunduh" beserta aksi untuk mengunduh (dikte: otomatis via `AssetInventory`; Translate: arahkan ke Pengaturan Sistem). | M | 1.0 | ⬜ |
| FR-SES-4 | Jika bahasa saya = bahasa mereka, sesi tetap bisa dimulai tetapi mode keluar efektif menjadi Asli, dan UI menjelaskan alasannya. | M | 0.1 | ✅ |
| FR-SES-5 | Bahasa saya bisa ditukar ke bahasa sekunder selama sesi (hotkey ⌃⌥L dan tombol di UI). Pengguna memilih bahasa sekunder di Pengaturan; default Inggris. | M | 1.0 | ✅ |
| FR-SES-6 | Tempo **Langsung** / **Per kalimat** bisa diganti kapan saja dan berlaku seketika untuk sesi yang berjalan. | M | 0.1 | ✅ |
| FR-SES-7 | Pilihan terakhir (bahasa, mode, tempo, sumber suara) disimpan dan dipulihkan saat aplikasi dibuka lagi. | M | 1.0 | ✅ |
| FR-SES-8 | Jika helper Apple crash selama sesi, aplikasi merestart helper paling banyak 3 kali dalam 60 detik dengan bahasa dan tempo yang sama. Selama restart, mode efektif turun ke Asli sehingga meeting tetap mendengar mic asli (AG4). Setelah 3 kali gagal, sesi masuk status Gagal dengan alasan yang bisa dibaca. | M | 1.0 | ⬜ |
| FR-SES-9 | Menutup jendela utama tidak menghentikan sesi; aplikasi tetap hidup di menu bar (FR-MB). Keluar dari aplikasi (⌘Q) saat sesi berjalan meminta konfirmasi. | S | 1.0 | ✅ |

### 6.3 Arah keluar — terjemahan ucapan pengguna (FR-OUT)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-OUT-1 | Mic → PCM16 16 kHz → dikte Apple on-device → teks final per ucapan → Apple Translate → sintesis suara → mixer → BlackHole. | M | 0.1 | ✅ |
| FR-OUT-2 | Mode **Asli**: mic diteruskan ke BlackHole tanpa diubah, tanpa terjemahan yang diputar. | M | 0.1 | ✅ |
| FR-OUT-3 | Mode **Teks**: mic diteruskan ke BlackHole; terjemahan hanya tampil di layar dan bisa disalin sekali klik. | M | 0.1 | ✅ |
| FR-OUT-4 | Mode **Suara**: hanya audio terjemahan yang dikirim ke BlackHole. Sampel mic tidak boleh sampai ke BlackHole dalam kondisi apa pun selama mode ini aktif (AG1), termasuk saat transisi mode. Harus ada test unit di router/mixer yang membuktikannya. | M | 0.1 | ✅ |
| FR-OUT-5 | **Bisu** (⌃⌥M): output ke BlackHole hening total dan antrean terjemahan dibuang. | M | 0.1 | ✅ |
| FR-OUT-6 | **Batalkan suara** (⌃⌥X): menghentikan klip yang sedang diputar, membuang antrean clone, memanggil `cancel_speak`, dan menaikkan epoch batal. Teks yang sudah tampil tetap ada di transkrip dengan tanda "dibatalkan". | M | 0.1 | ✅ |
| FR-OUT-7 | Jika mesin suara clone tidak siap, gagal, atau melewati batas waktu 3 dtk untuk audio pertama, ucapan itu diucapkan dengan suara sistem. Pengguna diberi tahu sekali per kejadian (bukan per kalimat). | M | 0.1 | ✅ |
| FR-OUT-8 | Saat tidak ada sesi, mic tetap diteruskan ke BlackHole (passthrough) selama aplikasi terbuka, agar meeting tidak pernah hening. Perilaku ini bisa dimatikan di Pengaturan ("Teruskan mic saat tidak ada sesi", default nyala) dan dijelaskan di onboarding. | M | 1.0 | ✅ |
| FR-OUT-9 | Aplikasi menolak memakai BlackHole sebagai perangkat input (AG3) dan menampilkan penjelasan. | M | 0.1 | ✅ |
| FR-OUT-10 | Dikte Apple tidak memberi tanda baca untuk bahasa Indonesia; aplikasi menambahkan titik di akhir ucapan sebelum diterjemahkan. Aturan normalisasi per bahasa diletakkan di satu modul yang bisa diuji. | M | 0.1 | ✅ |
| FR-OUT-11 | **Glosarium**: pengguna bisa mendefinisikan pasangan istilah (mis. nama produk, nama orang) yang tidak boleh diterjemahkan atau harus diterjemahkan dengan cara tertentu. Diterapkan sebelum/sesudah terjemahan dengan placeholder. | S | 1.1 | ⬜ |
| FR-OUT-12 | Pemotongan di mode Langsung: potong di jeda ≥ 0,18 dtk; setelah 4 dtk tanpa jeda, potong di jeda ≥ 0,12 dtk berikutnya; paksa potong setelah 10 dtk nonstop. Angka ini konfigurasi, bukan konstanta tersebar, dan bisa diubah di Pengaturan → Lanjutan. | M | 0.1 | 🟡 (bisa diatur belum) |
| FR-OUT-13 | **Monitor**: opsi mendengar audio yang dikirim ke meeting di headphone pengguna, dengan pengatur volume terpisah (default mati). | S | 1.0 | ⬜ |

### 6.4 Arah masuk — subtitle lawan bicara (FR-IN)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-IN-1 | Menangkap audio dari aplikasi meeting memakai Core Audio process tap, per proses, tanpa menangkap audio aplikasi lain. | M | 0.2 | ✅ |
| FR-IN-2 | Sumber yang dikenali otomatis: Zoom (`us.zoom.xos`), Microsoft Teams (`com.microsoft.teams2`), Google Chrome, Safari, Arc, Microsoft Edge, Firefox. Selain itu, pengguna bisa memilih aplikasi apa pun yang sedang mengeluarkan suara. Bundle ID yang tepat harus diverifikasi saat implementasi. | M | 0.2 | ✅ |
| FR-IN-3 | Mode sumber **Otomatis** (default) memilih aplikasi meeting yang sedang aktif mengeluarkan audio; jika lebih dari satu, pengguna diminta memilih. | S | 0.2 | 🟡 (Otomatis menyadap semua aplikasi meeting yang dikenal, tanpa memilih yang aktif) |
| FR-IN-4 | Audio tap → dikte Apple (bahasa mereka) → Apple Translate (ke bahasa saya) → overlay dan transkrip. Hasil sementara (partial) teks asli tampil, lalu diganti teks final + terjemahan. | M | 0.2 | ✅ |
| FR-IN-5 | Helper Apple mendukung dua aliran dikte paralel (saya dan mereka). Protokol JSON-line ditambah field `stream: "me" | "them"` pada `start_speech`, `audio`, `stop_speech`, `partial`, `final`. Perubahan protokol diberi nomor versi dan dicek saat handshake `ready`. | M | 0.2 | ✅ |
| FR-IN-6 | Audio yang diputar Easy Meeting sendiri tidak pernah masuk ke jalur arah masuk maupun keluar (AG3). Tap tidak boleh menyertakan proses Easy Meeting. | M | 0.2 | ✅ |
| FR-IN-7 | Arah masuk bisa dinyalakan/dimatikan terpisah dari arah keluar. | M | 0.2 | ✅ |
| FR-IN-8 | **Dubbing masuk** (opsional): terjemahan lawan bicara diucapkan dengan suara sistem ke headphone pengguna, volume terpisah, default mati. Tidak pernah dikirim ke BlackHole. | C | 1.1 | ⬜ |

### 6.5 Suara dan clone (FR-VOI)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-VOI-1 | Pengguna memilih sumber suara: **Suara sistem** atau **Suara saya**. | M | 0.1 | ✅ |
| FR-VOI-2 | Suara sistem: pengguna bisa memilih voice spesifik per bahasa dari daftar `AVSpeechSynthesisVoice` yang terpasang, dengan tombol pratinjau. Default: voice kualitas tertinggi yang tersedia (Premium > Enhanced > Default). | S | 1.0 | ⬜ (hardcode Kyoko/Samantha) |
| FR-VOI-3 | Mesin suara diaktifkan secara eksplisit oleh pengguna. Sebelum unduhan pertama, UI menampilkan ukuran unduhan (±4 GB), lokasi penyimpanan, dan sumber (Hugging Face `mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit`, PyPI). Unduhan hanya dimulai oleh pengguna. | M | 1.0 | ✅ |
| FR-VOI-4 | Unduhan menampilkan progres nyata (byte terunduh / total, kecepatan, sisa waktu), bisa dibatalkan, dan bisa dilanjutkan setelah gagal tanpa mengulang dari nol. | M | 1.0 | ⬜ |
| FR-VOI-5 | **Persetujuan clone**: sebelum merekam pertama kali, pengguna harus mencentang pernyataan "Ini suara saya sendiri, dan saya akan memberi tahu peserta meeting bahwa mereka mendengar suara hasil AI." Persetujuan disimpan dengan tanggal. | M | 1.0 | ✅ |
| FR-VOI-6 | Perekaman referensi: naskah ditampilkan, timer berjalan, **meter level input** tampil, dan rekaman 10–25 dtk. Tombol Selesai nonaktif sebelum 8 dtk. Otomatis berhenti di 30 dtk. | M | 0.1 | 🟡 (batas 8–30 dtk; meter level belum) |
| FR-VOI-7 | Pemeriksaan kualitas rekaman setelah selesai: terlalu pendek, terlalu pelan (RMS rendah), clipping, atau terlalu bising. Jika gagal, tampilkan alasan spesifik dan sarankan rekam ulang; pengguna tetap boleh memakai rekaman itu. | S | 1.0 | ⬜ |
| FR-VOI-8 | Pengguna bisa memutar ulang rekaman referensinya sendiri, mendengar contoh suara clone dalam bahasa mereka, dan **menghapus** suara clone (wav + teks + cache) dengan konfirmasi. | M | 1.0 | ✅ |
| FR-VOI-9 | Mesin suara dimatikan otomatis saat aplikasi keluar atau crash (watch-stdin), dan bisa dimatikan manual untuk membebaskan memori. | M | 0.1 | ✅ |
| FR-VOI-10 | Pengguna bisa menghapus model yang sudah diunduh dari Pengaturan → Penyimpanan, dengan ukuran yang ditampilkan. | M | 1.0 | 🟡 (lihat FR-PRV-13) |
| FR-VOI-11 | Selama mode Suara dengan sumber Suara saya, overlay selalu menampilkan indikator "Suara AI" yang jelas (UI spec §6). | M | 1.0 | ✅ |

### 6.6 Overlay (FR-OVL)

Spesifikasi visual lengkap di UI spec §6.

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-OVL-1 | Jendela overlay transparan, always-on-top, muncul di semua Space, bisa digeser dari area mana pun, dan bisa diubah ukurannya. | M | 0.1 | ✅ |
| FR-OVL-2 | **Disembunyikan dari share screen dan rekaman layar** secara default (Tauri `contentProtected` / `NSWindow.sharingType = .none`). Harus diverifikasi di Zoom, Meet (Chrome), dan Teams, karena ScreenCaptureKit di versi macOS tertentu bisa mengabaikan pengaturan ini. Hasil verifikasi dicatat di README. Bisa dimatikan di Pengaturan. | M | 1.0 | 🟡 (aktif default; verifikasi di Zoom/Meet/Teams belum) |
| FR-OVL-3 | Posisi, ukuran, dan layar (multi-monitor) disimpan dan dipulihkan. Jika layar tersebut sudah tidak ada, overlay kembali ke posisi default di layar utama. | M | 1.0 | ⬜ |
| FR-OVL-4 | Mode **klik tembus** (click-through) bisa dinyalakan; saat nyala, overlay tidak menerima input mouse. Keluar dari mode ini lewat hotkey (⌃⌥O) atau menu bar, karena overlay tidak bisa diklik. | S | 1.0 | ✅ |
| FR-OVL-5 | Ukuran teks (4 tingkat), opasitas latar (40–90%), jumlah baris (1–5), dan tampilan teks asli (tampil/sembunyi) bisa diatur. | M | 1.0 | ✅ |
| FR-OVL-6 | Overlay bisa disembunyikan/ditampilkan dengan hotkey (⌃⌥H) dan dari menu bar. | M | 1.0 | ✅ |

### 6.7 Transkrip (FR-TRN)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-TRN-1 | Transkrip sesi berjalan menampilkan setiap ucapan: arah (Saya/Mereka), waktu, teks asli, terjemahan, dan status (sementara, final, dibatalkan). | M | 0.1 | ✅ |
| FR-TRN-2 | Ekspor ke Markdown, teks biasa, dan SRT (waktu relatif terhadap awal sesi). Default folder `~/Documents/Easy Meeting/`, tetapi pengguna memilih lokasi lewat dialog simpan. Nama file `easy-meeting-YYYY-MM-DD-HHmm.<ext>` (bukan unix timestamp). | M | 1.0 | 🟡 (md/txt/srt, nama tanggal; dialog simpan belum) |
| FR-TRN-3 | Riwayat sesi **tidak disimpan** secara default. Jika pengguna menyalakan "Simpan riwayat transkrip", sesi disimpan lokal (SQLite di Application Support), bisa dicari, dan bisa dihapus per sesi atau semuanya. | S | 1.1 | ⬜ |
| FR-TRN-4 | Salin satu baris (asli atau terjemahan) sekali klik; salin seluruh transkrip. | M | 1.0 | ✅ |
| FR-TRN-5 | Pengingat persetujuan: saat arah masuk pertama kali dinyalakan, aplikasi mengingatkan bahwa menyimpan transkrip ucapan orang lain bisa memerlukan persetujuan mereka sesuai hukum setempat. | S | 1.0 | ✅ |

### 6.8 Perangkat audio (FR-DEV)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-DEV-1 | Pengguna memilih mikrofon input secara eksplisit (default: input default sistem). | M | 1.0 | ⬜ (selalu default) |
| FR-DEV-2 | Aplikasi bereaksi saat perangkat dicabut/dipasang (mis. AirPods): jika mic terpilih hilang, pindah ke default sistem dan beri tahu; jika BlackHole hilang, mode turun ke Teks dan beri tahu. Tidak boleh crash. | M | 1.0 | ⬜ |
| FR-DEV-3 | Aplikasi tidak membundel BlackHole (lisensi GPL-3.0). Aplikasi mendeteksi "BlackHole 2ch" dan memberi instruksi pemasangan (Homebrew atau installer resmi). | M | 0.1 | ✅ |
| FR-DEV-4 | Peringatan headphone: jika output sistem adalah speaker internal/eksternal saat arah keluar aktif, tampilkan peringatan risiko feedback (AG3). | M | 0.1 | ✅ |
| FR-DEV-5 | Meter level mic dan level output ke meeting tampil di layar Sesi. | M | 1.0 | ⬜ |
| FR-DEV-6 | **Tes mic virtual**: memutar nada/kalimat pendek ke BlackHole dan menampilkan instruksi "buka Zoom → Settings → Audio → Test Mic" agar pengguna bisa memastikan rute audio benar. | S | 1.0 | ⬜ |
| FR-DEV-7 | Nama perangkat mic virtual bisa dikonfigurasi (mendukung BlackHole 16ch, Loopback, dll.), default "BlackHole 2ch". | C | 1.1 | ⬜ |

### 6.9 Hotkey global (FR-KEY)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-KEY-1 | Hotkey default: ⌃⌥1/2/3 mode Asli/Teks/Suara, ⌃⌥M bisu, ⌃⌥X batalkan suara, ⌃⌥L tukar bahasa saya, ⌃⌥H tampil/sembunyi overlay, ⌃⌥O klik tembus overlay, ⌃⌥S mulai/berhenti sesi. | M | 1.0 | ✅ |
| FR-KEY-2 | Semua hotkey bisa diubah dan dinonaktifkan di Pengaturan. Kombinasi yang bentrok dengan hotkey lain di aplikasi atau gagal didaftarkan ke sistem ditampilkan sebagai error di baris itu. | M | 1.0 | ✅ |
| FR-KEY-3 | Setiap aksi hotkey memberi umpan balik visual singkat di overlay (mis. "Mode: Suara"), karena pengguna sedang fokus di aplikasi meeting. | M | 1.0 | ✅ |

### 6.10 Menu bar (FR-MB)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-MB-1 | Ikon menu bar dengan status (idle, live, bisu, error) dan menu: Mulai/Berhenti, mode keluar, Bisu, tampilkan overlay, buka jendela utama, Keluar. | M | 1.0 | ✅ |
| FR-MB-2 | Opsi "Sembunyikan dari Dock" (aplikasi hanya di menu bar). | C | 1.1 | ⬜ |
| FR-MB-3 | Opsi "Buka saat login". | S | 1.0 | ⬜ |

### 6.11 Pengaturan, data, dan diagnostik (FR-SET)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-SET-1 | Semua pengaturan disimpan dalam satu file versi-terkontrol (`settings.json` di Application Support) dengan migrasi skema. File rusak → kembali ke default + backup file lama, bukan crash. | M | 1.0 | ✅ |
| FR-SET-2 | Bahasa antarmuka: Indonesia dan Inggris, default mengikuti bahasa sistem. Semua string UI ada di file terjemahan, tidak ada string hardcode di komponen. | M | 1.0 | ✅ |
| FR-SET-3 | **Hapus semua data**: suara clone, model, riwayat, log, dan pengaturan, dengan daftar apa saja yang akan dihapus dan ukurannya. | M | 1.0 | ⬜ |
| FR-SET-4 | Log aplikasi (`~/Library/Logs/dev.easymeeting.app/`) dirotasi (maks 5 file × 5 MB). Secara default log **tidak berisi teks ucapan atau terjemahan**; hanya event, durasi, dan error. Mode "log verbose" (berisi teks) harus dinyalakan manual dan mati otomatis saat aplikasi restart. | M | 1.0 | 🟡 (tanpa teks ucapan; rotasi belum) |
| FR-SET-5 | **Salin info diagnostik**: menyalin versi aplikasi, versi macOS, chip, status prasyarat, dan 200 baris log terakhir (tanpa teks ucapan) ke clipboard untuk ditempel di issue GitHub. | S | 1.0 | ✅ |
| FR-SET-6 | Pemeriksaan pembaruan **opt-in** (mati secara default), memakai Tauri updater dengan tanda tangan. Pemeriksaan hanya mengunduh manifest rilis; tidak mengirim identitas atau data penggunaan. | S | 1.0 | ⬜ |
| FR-SET-7 | Tidak ada telemetri, analitik, atau crash reporter yang mengirim data ke proyek atau pihak mana pun (provider cloud yang dipilih pengguna hanya menerima data tahap yang ditugaskan). | M | semua | ✅ |

### 6.12 Instrumentasi latensi (FR-MET)

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-MET-1 | Setiap ucapan mencatat timestamp: akhir ucapan terdeteksi, final dikte diterima, terjemahan diterima, audio pertama ke mixer, audio selesai. | M | 1.0 | 🟡 (final→terjemahan, final→audio) |
| FR-MET-2 | Overlay (opsional) dan layar Sesi menampilkan latensi ucapan terakhir dan median sesi. | S | 1.0 | ✅ |
| FR-MET-3 | Ringkasan latensi (p50/p95 per tahap) ditulis ke log saat sesi berakhir, tanpa teks ucapan. Dipakai untuk memverifikasi NFR-P. | M | 1.0 | ✅ |

### 6.13 Provider model AI: lokal dan cloud (FR-PRV)

Pipeline dibagi menjadi **tahap**: STT (ucapan → teks), MT (terjemahan teks), TTS (teks → suara), dan S2S (speech-to-speech langsung, menggantikan ketiga tahap sekaligus). Setiap tahap, untuk tiap arah (keluar/masuk), bisa memakai provider lokal atau cloud.

**Katalog provider awal.** Nama model tidak boleh di-hardcode di kode; disimpan di file katalog provider yang bisa diperbarui. Provider berlabel *kandidat* harus diverifikasi API dan lisensinya saat implementasi.

| Provider | Jenis | STT | MT | TTS | S2S | Catatan |
|---|---|---|---|---|---|---|
| Apple Dictation / Translation / suara sistem | Lokal | ✓ | ✓ | ✓ | — | Default. Sudah ada. |
| Qwen3-TTS (MLX) | Lokal | — | — | ✓ clone | — | Sudah ada. |
| Whisper (whisper.cpp / `whisper-rs`, Metal) | Lokal | ✓ | — | — | — | Untuk bahasa yang tidak didukung dikte Apple. Kandidat. |
| LLM lokal via endpoint kompatibel OpenAI (Ollama, LM Studio, llama.cpp server) | Lokal | — | ✓ | — | — | Terjemahan dengan konteks, tingkat formalitas, glosarium. |
| Google Gemini | Cloud | ✓ | ✓ | ✓ | ✓ Live Translate | Pernah diuji di proyek ini (rev. awal): id→ja simultan, audio pertama ±3 dtk. |
| OpenAI | Cloud | ✓ | ✓ | ✓ | ✓ Realtime | Kandidat. |
| DeepL | Cloud | — | ✓ | — | — | Kandidat. |
| ElevenLabs | Cloud | — | — | ✓ + clone | — | Kandidat. Clone cloud tunduk pada FR-PRV-11. |
| Endpoint kompatibel OpenAI kustom | Cloud/lokal | — | ✓ | — | — | Base URL + key dari pengguna (mis. OpenRouter, Groq, server sendiri). |

| ID | Requirement | Prio | Rilis | Status |
|---|---|---|---|---|
| FR-PRV-1 | Abstraksi provider di `em-core`: trait per tahap (`SttProvider`, `MtProvider`, `TtsProvider`, `S2sProvider`) dengan kemampuan yang dideklarasikan (bahasa, streaming, latensi tipikal, butuh jaringan atau tidak). Jalur Apple dan Qwen3 yang ada sekarang di-refactor menjadi provider pertama. Menambah provider = satu modul + registrasi + test dengan server tiruan. | M | 0.5 | ✅ |
| FR-PRV-2 | **Default selalu lokal.** Tidak ada tahap yang memakai cloud sebelum pengguna menambahkan API key **dan** memilih provider itu secara eksplisit. Instalasi baru tidak pernah membuat koneksi ke provider cloud. | M | 0.5 | ✅ |
| FR-PRV-3 | **Profil** siap pakai: *Offline* (semua lokal, default), *Seimbang* (STT & TTS lokal, MT cloud/LLM), *Cloud simultan* (S2S cloud, mis. Gemini Live), dan *Kustom* (pilih provider per tahap per arah). Profil aktif bisa diganti dari layar Sesi dan menu bar; perubahan berlaku di ucapan berikutnya. | M | 0.5 | ✅ |
| FR-PRV-4 | **BYOK (bring your own key).** API key per provider disimpan di macOS Keychain. Key tidak pernah ditulis ke `settings.json`, log, info diagnostik, transkrip, atau event ke UI; UI hanya menampilkan 4 karakter terakhir. Ada tombol **Tes key** (permintaan minimal) dan **Hapus key**. | M | 0.5 | ✅ |
| FR-PRV-5 | Aplikasi memanggil provider **langsung dari Mac**. Proyek tidak menjalankan backend/proxy (Vercel, server, dll.) yang dilewati audio, teks, atau key pengguna. | M | 0.5 | ✅ |
| FR-PRV-6 | **Persetujuan per provider** sebelum pemakaian cloud pertama: dialog menyebut data apa yang dikirim (audio mic, audio peserta, teks), ke siapa, tautan kebijakan privasi provider, dan bahwa biaya ditanggung akun pengguna. Persetujuan disimpan dengan tanggal dan bisa dicabut. | M | 0.5 | ✅ |
| FR-PRV-7 | **Indikator cloud selalu terlihat** saat ada tahap aktif yang memakai cloud: chip `CLOUD` di overlay, varian ikon menu bar, dan daftar tahap di layar Sesi yang menyebut provider tiap tahap. | M | 0.5 | ✅ |
| FR-PRV-8 | **Fallback otomatis ke lokal** per tahap bila cloud gagal (offline, 401/403, 429, 5xx, atau tanpa respons > 3 dtk). Pengguna diberi tahu sekali per kejadian. Aplikasi mencoba kembali ke cloud dengan backoff (5, 15, 60 dtk) dan kembali otomatis bila pulih. Meeting tidak boleh hening (AG4). Sesi S2S cloud yang putus memakai session resumption bila provider mendukung. | M | 0.5 | ✅ |
| FR-PRV-9 | UI hanya menawarkan kombinasi provider × bahasa yang didukung. Bila pasangan bahasa tidak didukung provider terpilih, jelaskan dan sarankan provider lain. | M | 0.5 | ✅ |
| FR-PRV-10 | **Transparansi biaya**: per sesi dan per provider, tampilkan pemakaian (menit audio, karakter) dan perkiraan biaya bila tarif diketahui di katalog. Opsi batas per sesi; bila terlampaui, tahap itu pindah ke lokal dengan pemberitahuan. | S | 1.0 | 🟡 (pemakaian per provider; estimasi biaya & batas belum) |
| FR-PRV-11 | **Clone suara di cloud** (mis. ElevenLabs, replikasi suara Gemini) memerlukan persetujuan FR-VOI-5 **ditambah** konfirmasi unggah eksplisit yang menyebut provider tujuan. Rekaman referensi tidak pernah diunggah tanpa itu. Aplikasi menyediakan tombol hapus suara di provider bila API-nya mendukung. | C | 1.1 | ⬜ |
| FR-PRV-12 | Provider MT berbasis LLM menerima instruksi yang bisa diatur: tingkat formalitas (mis. keigo untuk Jepang), glosarium (FR-OUT-11), dan N ucapan sebelumnya sebagai konteks (default 3). Prompt bawaan ada di file yang bisa ditinjau, bukan tersebar di kode. | S | 1.0 | ✅ |
| FR-PRV-13 | **Pengelola model lokal**: daftar model yang terunduh (Qwen3-TTS, Whisper, dll.), ukuran, revisi yang dipin, tombol unduh/hapus. Menggantikan FR-VOI-10. | M | 0.5 | 🟡 (status Apple & Qwen3; unduh/hapus model belum) |
| FR-PRV-14 | **Mode privat**: satu tombol dan hotkey (⌃⌥P) yang langsung memaksa semua tahap ke lokal, misalnya saat membahas hal sensitif. Ditampilkan jelas di overlay. | S | 1.0 | ✅ |
| FR-PRV-15 | Build resmi menyertakan provider cloud (tidak aktif secara default). Cargo feature `cloud` memungkinkan build khusus offline tanpa kode jaringan cloud sama sekali. | C | 1.0 | ⬜ |
| FR-PRV-16 | Instrumentasi FR-MET mencatat provider tiap tahap, sehingga latensi lokal vs cloud bisa dibandingkan di ringkasan sesi. | S | 0.5 | ⬜ |
| FR-PRV-17 | **Semua provider setara.** Tidak ada fitur inti yang hanya bisa jalan dengan satu provider tertentu (mis. hanya Gemini). Pengguna bebas mencampur provider antar tahap, misalnya STT Apple + MT DeepL + TTS ElevenLabs, atau S2S Gemini/OpenAI. UI dan kode tidak memberi perlakuan khusus pada provider mana pun selain urutan default di katalog. | M | 0.5 | ✅ |
| FR-PRV-18 | **Menambah provider tanpa mengubah inti.** Provider yang memakai API standar (kompatibel OpenAI untuk MT/STT/TTS) cukup ditambahkan lewat entri katalog (nama, base URL, model, bahasa, host jaringan, tautan kebijakan privasi), tanpa kode Rust baru. Provider dengan API khusus (mis. ElevenLabs, Gemini Live) memakai satu modul adaptor yang mengimplementasikan trait FR-PRV-1. Panduan ada di `docs/adding-a-provider.md`. | M | 0.5 | 🟡 (satu endpoint kustom; katalog berbasis file belum) |
| FR-PRV-19 | Pengguna bisa menambahkan provider kustom sendiri dari UI (endpoint kompatibel OpenAI: base URL, model, API key) tanpa menunggu rilis baru. | S | 1.0 | ✅ |

## 7. Non-functional requirements

### 7.1 Performa (NFR-P)
Diukur di Mac Apple Silicon kelas M1 16 GB sebagai baseline minimum dan M4 sebagai referensi. Angka dari FR-MET.

| ID | Requirement | Target |
|---|---|---|
| NFR-P1 | Akhir frasa → audio terjemahan pertama di BlackHole, suara sistem, tempo Langsung | p50 ≤ 1,0 dtk, p95 ≤ 2,0 dtk |
| NFR-P2 | Sama, sumber Suara saya (clone, mesin sudah hangat) | p50 ≤ 1,3 dtk, p95 ≤ 2,5 dtk |
| NFR-P3 | Akhir frasa lawan bicara → terjemahan tampil di overlay | p50 ≤ 1,0 dtk, p95 ≤ 1,5 dtk |
| NFR-P4 | Partial teks asli tampil setelah kata diucapkan | ≤ 0,5 dtk |
| NFR-P5 | Latensi passthrough mic → BlackHole (mode Asli/Teks) | ≤ 40 ms tambahan, tanpa glitch terdengar selama 60 menit |
| NFR-P6 | Klik Mulai → status Live (aset sudah ada) | ≤ 2 dtk |
| NFR-P7 | Aplikasi dibuka → jendela utama interaktif | ≤ 1,5 dtk |
| NFR-P8 | CPU tanpa sesi (passthrough saja) | ≤ 3% satu core (rata-rata 60 dtk) |
| NFR-P9 | Memori tanpa mesin suara | ≤ 400 MB total semua proses aplikasi |
| NFR-P10 | Memori mesin suara aktif | ≤ 3 GB RSS sidecar (diverifikasi dan dicatat; ubah target jika model memang butuh lebih) |
| NFR-P11 | Sesi panjang | 2 jam tanpa kenaikan memori > 10% dan tanpa penurunan latensi |
| NFR-P12 | S2S cloud (profil Cloud simultan): mulai bicara → audio terjemahan pertama | p50 ≤ 3,0 dtk (bergantung jaringan; dicatat, bukan dijamin) |
| NFR-P13 | MT cloud per ucapan (setelah teks final) | p95 ≤ 1,5 dtk; lebih dari 3 dtk memicu fallback (FR-PRV-8) |

### 7.2 Keandalan (NFR-R)
| ID | Requirement |
|---|---|
| NFR-R1 | Crash helper Apple, sidecar, atau perangkat audio tidak pernah mematikan aplikasi utama. |
| NFR-R2 | Semua jalur gagal punya fallback yang mempertahankan suara di meeting (AG4): clone gagal → suara sistem; helper gagal → mic asli; BlackHole hilang → mode Teks. |
| NFR-R3 | Proses anak (helper, sidecar) selalu mati saat aplikasi keluar atau crash. Tidak boleh ada proses yatim setelah `kill -9` pada aplikasi utama (diuji). |
| NFR-R4 | Tidak ada `unwrap()`/`expect()` pada jalur yang bergantung pada input eksternal (perangkat, proses anak, file, jaringan lokal). Clippy lint `unwrap_used` aktif untuk crate non-test. |

### 7.3 Privasi dan keamanan (NFR-S)
| ID | Requirement |
|---|---|
| NFR-S1 | Selama sesi dengan profil Offline (atau Mode privat), tidak ada koneksi jaringan keluar dari proses mana pun milik aplikasi, **termasuk saat API key cloud tersimpan**. Dibuktikan oleh test integrasi yang menjalankan sesi dengan helper asli dan memeriksa socket terbuka (mis. `lsof -i`), plus pemeriksaan manual dengan firewall aplikasi sebelum setiap rilis. |
| NFR-S2 | Sidecar hanya mendengarkan di `127.0.0.1`, port acak, dan **mewajibkan token acak per peluncuran** (header `Authorization: Bearer …`) yang diberikan lewat stdin atau env, bukan argumen baris perintah. Tanpa token → 401. Alasan: halaman web di browser atau proses lokal lain tidak boleh bisa memakai suara clone pengguna. |
| NFR-S3 | Endpoint sidecar `POST /voice` hanya menerima path di dalam folder `voice/` milik aplikasi; path lain ditolak. |
| NFR-S4 | Content Security Policy webview diaktifkan (bukan `null`), hanya mengizinkan aset lokal; tidak ada `eval`, tidak ada skrip remote. Capability Tauri dibatasi per jendela seminimal mungkin. |
| NFR-S5 | Rekaman suara, model, dan riwayat disimpan dengan permission file `0600`/`0700` di Application Support. |
| NFR-S6 | Dependensi Python dipin dengan hash (`uv.lock` di-commit); dependensi Rust dan npm dipin lewat lockfile dan diaudit di CI (`cargo audit`/`cargo deny`, `npm audit --omit=dev`). |
| NFR-S7 | Model diunduh dari revisi Hugging Face yang dipin (commit hash), bukan `main`. |
| NFR-S9 | API key hanya di Keychain (FR-PRV-4). Test otomatis memastikan key tidak muncul di log, `settings.json`, info diagnostik, maupun payload event UI. |
| NFR-S10 | Dengan provider cloud aktif, koneksi keluar hanya ke daftar host yang dideklarasikan provider tersebut, lewat TLS dengan verifikasi sertifikat sistem. Tahap yang disetel lokal tidak pernah mengirim data ke cloud. |
| NFR-S11 | Respons provider cloud diperlakukan sebagai data tidak tepercaya: teks hasil terjemahan tidak pernah dieksekusi atau ditafsirkan sebagai perintah, dan panjangnya dibatasi sebelum ditampilkan/diucapkan. |
| NFR-S8 | Info.plist memuat deskripsi penggunaan yang jujur untuk setiap izin: `NSMicrophoneUsageDescription`, `NSAudioCaptureUsageDescription` (rekam audio sistem), `NSSpeechRecognitionUsageDescription` bila diperlukan. Dalam dua bahasa (id, en) via `InfoPlist.strings`. |

### 7.4 Aksesibilitas (NFR-A)
Detail di UI spec §8. Ringkas: VoiceOver bisa mengoperasikan semua fungsi; semua fungsi bisa dijangkau keyboard; kontras WCAG 2.2 AA; menghormati Reduce Motion, Increase Contrast, dan ukuran teks.

### 7.5 Kemudahan pemeliharaan (NFR-M)
| ID | Requirement |
|---|---|
| NFR-M1 | Logika tanpa perangkat (router, mixer, resampler, segmentasi, protokol, antrean) ada di `em-core` dan punya unit test. Target cakupan baris `em-core` ≥ 80%. |
| NFR-M2 | Helper Swift dan sidecar punya implementasi palsu (fake) untuk test integrasi Rust tanpa model/perangkat (sudah ada; dipertahankan). |
| NFR-M3 | CI menjalankan: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `swift test`, `vitest`, `tsc --noEmit`, `pytest`, lint TS (ESLint) dan Python (ruff). |
| NFR-M4 | Protokol helper dan sidecar didokumentasikan di `docs/protocol/` dan punya nomor versi. |
| NFR-M5 | Setiap keputusan arsitektur penting dicatat sebagai ADR singkat di `docs/adr/`. |

### 7.6 Lokalisasi (NFR-L)
| ID | Requirement |
|---|---|
| NFR-L1 | UI dalam Bahasa Indonesia dan Inggris saat 1.0. Menambah bahasa UI cukup dengan menambah satu file terjemahan. |
| NFR-L2 | README utama dalam bahasa Inggris (jangkauan kontributor global) dengan `README.id.md` sebagai versi Indonesia yang setara. |
| NFR-L3 | Format angka, waktu, dan durasi mengikuti locale UI (mis. "0,8 dtk" vs "0.8 s"). |

## 8. Batasan dan dependensi eksternal

| Dependensi | Peran | Lisensi | Catatan |
|---|---|---|---|
| Apple Speech (`SpeechAnalyzer`, `DictationTranscriber`) | Dikte on-device | Sistem | Tidak memberi tanda baca untuk id-ID; tidak memfinalkan sendiri saat jeda (helper memakai deteksi hening). |
| Apple Translation | Terjemahan on-device | Sistem | Paket bahasa diunduh pengguna lewat Pengaturan Sistem. |
| AVSpeechSynthesizer | Suara sistem | Sistem | Kualitas tergantung voice yang terpasang. |
| BlackHole 2ch | Mic virtual | GPL-3.0 | Tidak dibundel; dipasang pengguna. |
| Qwen3-TTS 0.6B (MLX 8-bit) | Clone suara | Cek lisensi model di kartu model Hugging Face sebelum rilis | ±3,7 GB. |
| mlx-audio | Runtime TTS | Cek | Dipin `0.6.8`. |
| uv | Lingkungan Python sidecar | MIT/Apache-2.0 | Lihat FR-VOI-3: untuk rilis 1.0, uv dibundel atau diunduh oleh aplikasi; pengguna non-developer tidak boleh diminta memakai Homebrew. |
| Tauri v2, cpal, React | Shell aplikasi, audio, UI | MIT/Apache-2.0 | — |
| Provider cloud (Gemini, OpenAI, DeepL, ElevenLabs, dll.) | Tahap STT/MT/TTS/S2S opsional | Syarat layanan masing-masing | Tidak dibundel. Pengguna tunduk pada ketentuan provider; nama model dan endpoint di katalog provider, bukan hardcode. |

Semua lisensi harus dicantumkan di layar Tentang → Lisensi pihak ketiga (dihasilkan otomatis, mis. `cargo about` + `license-checker`).

## 9. Roadmap rilis

| Rilis | Tema | Isi minimum | Kriteria keluar |
|---|---|---|---|
| **0.1** (sekarang) | Arah keluar offline | FR-OUT-1..10, FR-VOI-1, FR-VOI-6 dasar, FR-OVL-1, FR-TRN-1 dasar, FR-KEY 6 hotkey | Sudah tercapai untuk pemakaian pribadi. |
| **0.2** | Arah masuk | FR-IN-1..7, perubahan protokol helper | Uji meeting Zoom & Meet 30 menit dua arah tanpa crash. |
| **0.3** | Pengalaman pengguna | Redesain UI sesuai UI spec, FR-ONB, FR-SET-1/2, FR-OVL-2..6, FR-DEV-1/2/5, FR-MB-1, FR-KEY-2/3, FR-SES-2/3/7 | Pengguna uji (non-developer) menyelesaikan S1 tanpa bantuan. |
| **0.4** | Keamanan & keandalan | NFR-S2..S8, FR-SES-8, NFR-R*, FR-MET, FR-VOI-3..5/7/8/10 | Semua NFR-S lulus; sesi 2 jam lulus NFR-P11. |
| **0.5** | Provider fleksibel | FR-PRV-1..9, 13, 16; NFR-S9..S11; minimal dua provider cloud dengan API berbeda (mis. Gemini untuk S2S dan ElevenLabs untuk TTS) agar abstraksi terbukti tidak terikat satu vendor, + satu LLM lokal | Profil Offline lulus NFR-S1 dengan key tersimpan; fallback cloud→lokal teruji dengan memutus jaringan di tengah sesi. |
| **1.0** | Rilis publik | Sisa item **M**; app ditandatangani & dinotarisasi; dokumen `03-open-source-readiness.md` selesai | Semua skenario S1–S7 lulus di 2 Mac berbeda; semua NFR-P terukur dan tercatat. |
| **1.1+** | Penyempurnaan | FR-OUT-11 glosarium, FR-TRN-3 riwayat, FR-IN-8 dubbing, FR-DEV-7, FR-MB-2 | — |

## 10. Penerimaan dan pengujian

- **Unit/integrasi otomatis**: lihat NFR-M3. Setiap FR berlabel M yang punya logika non-UI harus punya minimal satu test yang namanya merujuk ID-nya (mis. `fr_out_4_voice_mode_never_leaks_mic`).
- **Uji manual per rilis**: checklist berbasis skenario S1–S7 di `docs/qa/release-checklist.md`, dijalankan di Mac bersih (akun pengguna macOS baru) agar izin dan unduhan benar-benar diuji dari nol.
- **Uji meeting nyata**: minimal satu meeting 30 menit di masing-masing Zoom, Google Meet (Chrome), dan Teams per rilis minor, dengan hasil latensi (FR-MET-3) dilampirkan di catatan rilis.
- **Uji AG1 (kebocoran suara asli)**: rekam output BlackHole selama mode Suara sambil pengguna bicara; tidak boleh ada suara asli terdengar, termasuk saat ganti mode berulang kali dan saat helper direstart.

## 11. Pertanyaan terbuka

1. Lisensi proyek: Apache-2.0 (disarankan, ada perlindungan paten) atau MIT? Lihat `03-open-source-readiness.md` §2.
2. Nama "Easy Meeting" cukup generik; perlu dicek bentrok merek/nama aplikasi di App Store dan GitHub sebelum rilis publik.
3. Apakah ada bahasa prioritas selain id/en/ja untuk 1.0 (mis. ko, zh)? Bergantung pada dukungan `DictationTranscriber` di sistem.
4. Distribusi uv + Python untuk pengguna non-developer: bundel di dalam `.app` (ukuran +±50 MB) atau unduh saat mesin suara pertama kali diaktifkan?
5. Provider cloud mana yang diprioritaskan setelah Gemini (OpenAI, DeepL, ElevenLabs)? Prioritas sebaiknya berdasarkan kebutuhan pengguna nyata setelah rilis 0.5.
6. Domain website (untuk Vercel) dan apakah website berada di repo yang sama (`website/`) atau repo terpisah.
7. Apakah pengumuman "suara AI" ke peserta perlu dibantu aplikasi (mis. tombol yang mengucapkan kalimat pembuka standar dalam bahasa mereka)? Disarankan **ya** sebagai fitur S di 1.0.
