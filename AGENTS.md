# 📜 AGENTS.md — Peraturan & Panduan Proyek Cliptzy (Tauri Desktop App)

Dokumen ini adalah **sumber kebenaran utama (single source of truth)** untuk seluruh AI Model dan pengembang yang bekerja pada proyek **Cliptzy Desktop** — sebuah aplikasi YouTube Clipper & Auto Uploader yang dibangun menggunakan arsitektur **Murni Rust & Tauri (Native)**.

> ⚠️ **BACA SELURUH DOKUMEN INI SEBELUM MENULIS SATU BARIS KODE PUN.**
> Setiap asumsi yang tidak diverifikasi dari dokumen ini dianggap **halusinasi** dan harus dihindari.

---

## 📐 BAGIAN 0: GROUND TRUTH — STATUS PROYEK SAAT INI

> **Bagian ini WAJIB dibaca terlebih dahulu.**

### 0.1 Apa yang SUDAH ADA (Fakta)

| Komponen                       | Status                | Detail                                                                                                                                                                                                             |
| ------------------------------ | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Tauri + Vue 3 + TypeScript** | ✅ Scaffold dasar     | Proyek Tauri v2 sudah diinisialisasi.                                                                                                                                                                              |
| **Rust Backend (Tauri)**       | ✅ Pengembangan Aktif | Autentikasi, config, sesi Supabase (`supabase.rs`), pipeline render klip (`orchestrator/clip/`), kompilasi reaksi (`orchestrator/compilation/`), transkripsi Whisper, face tracking, dan crop/burn FFmpeg — semuanya native Rust. |
| **Video Engine**               | ✅ Selesai            | Ekstraksi Metadata & Stream URL menggunakan native Rust via binding CLI `yt-dlp` (di `youtube.rs`), dengan pengiriman data _frontend_ via IPC Tauri commands.                                                      |
| **Arsitektur Orkestrator**     | ✅ Modular            | File monolitik (`compilation.rs`, `clip.rs`, `cropper.rs`, `utils.rs`) sudah dipecah menjadi folder modul per _concern_ / fase pipeline.                                                                          |
| **Studio Editor UI**           | ✅ Fungsional         | Sinkronisasi mutakhir antara YouTube IFrame Player (Center Cropped 9:16) dan Timeline Editor berbasis durasi klip, Multi-track rendering untuk Teks (Subtitle) & Video, serta Auto-Looping batas pemutaran segmen. |
| **Python Engine (Legacy)**     | 🗑️ Akan Dihapus       | Sebelumnya aplikasi menggunakan Python FastAPI server di-spawn sebagai child process. **Pendekatan ini dibatalkan** demi performa dan kemudahan distribusi. Seluruh logic akan ditulis ulang dalam Rust murni.     |

### 0.2 Apa yang BELUM ADA (Belum Diimplementasi)

Logika Python lama sudah sebagian besar digantikan Rust native. Sisa pekerjaan utama:

- Auto-uploader ke YouTube/TikTok/Instagram (modul `uploaders/` masih dalam pengembangan).
- Integrasi penuh UI untuk semua command backend baru (mis. `is_supabase_available` belum dipanggil frontend).
- Penghapusan total _legacy Python engine_ (`src-tauri/engine/`) setelah audit final.

---

## 🏗️ BAGIAN 1: ARSITEKTUR SISTEM (BARU)

Seluruh sistem sekarang terdiri dari dua lapisan saja (Frontend dan Native Backend).

```
┌─────────────────────────────────────────────────────────────┐
│                    Tauri Window (Webview)                    │
│  ┌───────────────────────────────────────────────────────┐  │
│  │              Vue 3 + Pinia + Tailwind               │  │
│  │  ┌──────────┐ ┌──────────┐ ┌────────────────────┐   │  │
│  │  │Dashboard │ │Compiler  │ │ Settings/Upload    │   │  │
│  │  └──────────┘ └──────────┘ └────────────────────┘   │  │
│  └───────────────────┬─────────────────────────────────┘  │
│                      │ invoke() / listen()                  │
│  ┌───────────────────▼─────────────────────────────────┐  │
│  │             Native Rust Backend (Tauri)              │  │
│  │  ┌────────────┐ ┌────────┐ ┌──────────────────┐    │  │
│  │  │supabase.rs │ │video.rs│ │  audio/ai.rs     │    │  │
│  │  │(Auth & DB) │ │(FFmpeg)│ │ (Whisper / dll)  │    │  │
│  │  └────────────┘ └────────┘ └──────────────────┘    │  │
│  └─────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────┘
```

---

## 🚫 BAGIAN 2: LARANGAN UTAMA (STRICT PROHIBITIONS)

### 2.1 Larangan Umum

1. **DILARANG MENGGUNAKAN PYTHON** — Kita tidak lagi menggunakan server Python (FastAPI). Jangan pernah mengusulkan atau menambahkan kembali kode Python untuk fungsi backend. Semuanya harus native Rust.
2. **DILARANG hardcode path absolut** — Gunakan modul `crate::paths` di Rust untuk mendapatkan lokasi AppData dan direktori kerja.
3. **DILARANG menambah dependensi besar tanpa alasan yang kuat** — Cari implementasi crate Rust terkecil yang bisa menyelesaikan tugas, hindari crate monolithic jika tidak perlu.
4. **SELALU cek ekosistem sebelum membangun dari awal** — Sebelum menulis modul logika kompleks secara manual, selalu telusuri _Tauri Plugins_ resmi atau _Crates_ Rust di internet. Gunakan solusi komunitas jika memungkinkan untuk mempermudah implementasi.

### 2.2 Larangan Frontend (Vue + TypeScript)

1. **DILARANG menggunakan fetch() ke localhost** — Semua komunikasi dengan logic AI/backend **HARUS** melalui `invoke()` dari `@tauri-apps/api/core`.
2. **State Management** — Hanya gunakan Pinia.
3. **Desain Sistem (STRICT)** — WAJIB mematuhi `UI_DESIGN.md`. **DILARANG** menggunakan radius melengkung (`rounded-md`, `rounded-lg`, `rounded-full`), semua komponen antarmuka harus tajam (`rounded-none`). **DILARANG** menggunakan palet warna sembarangan (seperti `bg-blue-500`, `text-red-400`); selalu gunakan semantic tokens dari daisyUI (`base-200`, `primary`, `secondary`, `accent`, `error`). **DILARANG** menggunakan animasi transisi ukuran berlebihan (`hover:scale-110`).

### 2.3 Larangan Rust (Tauri Backend)

1. **Jangan block main thread Tauri** — Gunakan `async` / `await` (`tokio`) untuk semua I/O dan operasi berat (transkripsi, render video).
2. **Error Handling** — Gunakan `Result<T, CliptzyError>` untuk command Tauri baru. `CliptzyError` mengimplementasikan `Serialize` sebagai string sehingga frontend tetap bisa menangkap error via `catch`. Jangan gunakan `unwrap()` di production path.
3. **Pemisahan Modul (Separation of Concerns)** — DILARANG keras mencampur fungsi (_dirty code_) ke dalam file yang tidak sesuai dengan ranahnya. Contoh: Fungsi untuk membuat file ASS (subtitle/debug) harus diletakkan di `transcription/ass_writer.rs`, jangan dicampur di file orkestrator seperti `orchestrator/clip/`. Pastikan struktur kode selalu rapi.

---

## 📋 BAGIAN 3: CHECKLIST AI SEBELUM MULAI BEKERJA

Sebelum menulis kode, AI Model WAJIB menjawab pertanyaan berikut:

1. ✅ Apakah saya sadar bahwa aplikasi ini **100% Native Rust + Vue** dan kita telah membuang Python?
2. ✅ Apakah saya menggunakan Crate Rust (seperti `reqwest`, `tokio`, dsb) atau CLI (seperti memanggil `ffmpeg.exe` via `std::process::Command`) alih-alih server Python?
3. ✅ Apakah semua perintah di-_expose_ ke Frontend melalui `#[tauri::command]`?
4. ✅ Apakah saya sudah menelusuri **Tauri Plugin** resmi atau **Rust Crate** yang relevan di internet sebelum memutuskan untuk menulis ulang fungsionalitas secara manual?

---

## 🛠️ BAGIAN 4: LOG IMPLEMENTASI & PENYELESAIAN MASALAH (WORK LOG)

### 4.1. YouTube Bypass (Error 429 & PO Token)

- **Problem**: YouTube secara agresif memblokir _request_ dari `yt-dlp` menggunakan deteksi Bot, Error 429, dan kewajiban menyertakan PO Token / Visitor Data untuk _client_ Web standar.
- **Solusi**:
  1. Melakukan _spoofing client_ menggunakan kombinasi `android,web,default` via argumen `--extractor-args`.
  2. Mengaktifkan _External JavaScript_ (`--remote-components ejs:github`) yang secara otomatis menggunakan `Node.js` / `Deno` lokal pengguna untuk memecahkan _challenge_ enkripsi YouTube (mengadopsi kesuksesan _engine_ Python lama).
- **Catatan Penting pada `rusty_ytdl`**: Crate `rusty_ytdl` memiliki _bug_ dimana argumen khusus (`self.args`) diabaikan pada fase `fetch_video_infos`. Karenanya, fungsi `analyze_youtube_video` di-refactor menggunakan _raw_ `tokio::process::Command` untuk memanggil `yt-dlp -J` secara independen, memastikan argumen bypass 100% tereksekusi dengan benar dan heatmap JSON bisa diekstrak sempurna.

### 4.2. Manajemen Cookies YouTube Terintegrasi

- **Problem**: Kebutuhan mem-bypass otentikasi YouTube mengharuskan penggunaan file `cookies.txt` yang valid.
- **Solusi**:
  1. Menambahkan tombol "Pilih File Cookies" dan "Test yt-dlp" di halaman `SettingsView.vue` (Profile Section).
  2. Implementasi Tauri command `copy_cookies_file` untuk mengimpor file _cookies_ ke dalam `app_data_dir()/cred/cookies.txt`.
  3. Implementasi command `validate_cookies_file` (Cek format Netscape & kedaluwarsa) serta `test_youtube_cookies` (Membuktikan _cookies_ tersebut valid untuk _fetch_ yt-dlp secara nyata, bukan sekadar tes format).

### 4.3. Optimasi Kecepatan Face Detector (Downscaling)

- **Problem**: Ekstraksi _face keyframes_ menggunakan OpenCV (`rustface`) pada video 1080p memakan waktu sangat lambat (bermenit-menit) karena ukuran matriks gambar yang masif.
- **Solusi**: Menyuntikkan perintah `-vf scale=-1:360` ke dalam _spawn_ FFmpeg saat mengekstrak _frame_ berformat JPEG ke _tempdir_. Proses dekompresi, _I/O storage_, dan kalkulasi wajah menjadi ~9x lipat lebih cepat.
- **Justifikasi**: Algoritma perhitungan koordinat wajah kita sudah ternormalisasi (`cx` dan `cy` berada di interval `0.0 - 1.0`). Hasil deteksi wajah di resolusi 360p bisa di- _mapping_ sempurna kembali ke video _source_ 1080p saat proses _cropping_ tanpa kehilangan keakuratan.

### 4.4. Manajemen Pembatalan Proses (Aggressive Process Killing)

- **Problem**: Ketika _user_ menekan tombol "Batal" di Global Status Bar, proses anak (_child process_) yang di-_spawn_ oleh `tokio` (seperti `ffmpeg` dan `yt-dlp`) kerap menjadi _orphan_ (zombie process) dan terus membebani RAM/CPU.
- **Solusi**: Mengimplementasikan `killall ffmpeg` dan `killall yt-dlp` (`taskkill /F /IM ffmpeg.exe` di Windows) via Command saat proses dibatalkan di `cancel_processing()`. Hal ini menjamin pembatalan bekerja bersih dan tuntas secara OS-level.

### 4.5. Pelaporan Progres Latar Belakang (UI Updates)

- Menambahkan emisi `ProgressEvent` via Tauri `app_handle.emit()` di dalam _looping_ Face Tracker dan modul lainnya. _Frontend_ sekarang menampilkan persentase progres pemrosesan secara _real-time_ di `GlobalStatusBar.vue`.

### 4.6. Deteksi GPU Fisik & Sinkronisasi Hardware Acceleration

- **Problem**: Pengaturan _Hardware Acceleration_ sebelumnya bergantung pada `ffmpeg -hwaccels` yang hanya mengembalikan _flag_ saat di-kompilasi (misal `nvenc` atau `qsv` selalu muncul jika _binary_ mendukungnya, walau GPU fisiknya tidak ada). Hal ini menyebabkan _error_ rendering atau opsi palsu di UI.
- **Solusi**: Mengimplementasi `crate::system::gpu::get_system_gpus()` (sebelumnya di `utils.rs`) untuk melakukan _polling_ akurat ke OS level (`powershell WMI` di Windows, `system_profiler` di Mac). Menyamakan validasi OS dengan kapabilitas _binary_ `ffmpeg`, lalu membuat antarmuka Vue (Pinia) agar otomatis melakukan _fallback_ ke mode `CPU` bila GPU yang dikonfigurasi tidak terdeteksi.

### 4.7. Background Monitor Utilisasi GPU Tanpa Blocking (Zero-Cost Sharing)

- **Problem**: Penggunaan _resource_ GPU (`gpu_usage`) di dashboard (_monitor.rs_) selalu nol karena `sysinfo` belum memiliki kapabilitas membaca GPU bawaan.
- **Solusi**: Membuat `std::thread::spawn` yang akan menjalankan perintah `typeperf` secara asinkron di belakang layar (khusus Windows), membaca metrik secara konstan dan menyimpan nilai `max_val` persentase penggunaannya. Agar pengiriman UI tidak menjadi lambat, hasil tersebut disimpan ke `std::sync::atomic::AtomicU32` sehingga `get_system_metrics()` bisa menarik angka secara kilat tanpa _lock_ (zero-cost).

### 4.8. Optimasi Performa I/O dengan Refaktor DRY (Dependency Injection)

- **Problem**: File `AppConfig::load()` dibaca berkali-kali dari disk pada saat _rendering_ panas (seperti saat spawn FFmpeg di `cropper.rs` dan `burner.rs`) yang melanggar prinsip _Don't Repeat Yourself_ (DRY) dan menyebabkan _bottleneck I/O_.
- **Solusi**: Memperbaiki arsitektur aplikasi sehingga _Config_ ditarik satu kali di level orkestrator (`orchestrator/clip/mod.rs`) dan kemudian nilai konfigurasi yang diperlukan (`HwAccel`) dipassing ke bawah secara beruntun (_pass-by-value/reference_) via `OutputConfig` dan `VideoBurnerConfig`. Selain itu, merombak deteksi utilitas murni agar seluruh pemanggilan `tokio::process::Command::new("ffmpeg")` difilter secara ketat melalui implementasi pembaca `find_executable` (_which_ crate).

### 4.9. Sistem Job Management berbasis Video ID & Caching Segmen

- **Problem**: Penggunaan `uuidv4` untuk _job directory_ menyebabkan video mentah (`source.mp4`) didownload ulang setiap kali _user_ merender segmen dari video YouTube yang sama, sehingga sangat boros bandwidth dan waktu.
- **Solusi**: Mengganti _job ID_ menggunakan format `video_id` dari metadata YouTube. File-file intermediet (seperti video sumber, audio WAV, dan _subtitles_) kini dinamai berdasarkan urutan/indeks segmennya (misal `source_1.mp4`, `subtitles_2.ass`). Ini memungkinkan aplikasi menggunakan mekanisme _cache_ sehingga video yang sama tidak diunduh ulang di render klip berikutnya.

### 4.10. Implementasi Multi-Mode Pelacakan Wajah (Face Tracking Modes)

- **Problem**: Proses _face tracking_ menggunakan _Optical Flow_ sangat presisi namun berat, sementara _user_ mungkin menginginkan opsi yang lebih cepat atau statis.
- **Solusi**: Menambahkan opsi dropdown "Metode Pelacakan Wajah" di UI Inspector yang tersinkronisasi permanen ke file konfigurasi `AppConfig` Rust:
  1. **Sinematik (Mulus & Lambat)**: Memakai `optical-flow-lk` dengan _Exponential Moving Average_ untuk gerakan kamera yang halus.
  2. **Dinamis (Standard AI)**: Memakai `rustface` murni untuk deteksi presisi namun statis yang diekstrak per detik (_fast_).
  3. **Statis (Kunci Posisi Awal)**: Mengekstrak eksklusif _1 frame_ pertama saja (`-vframes 1`) untuk mencari wajah dan menguncinya selamanya guna kecepatan render ultra-tinggi.

### 4.11. Optimasi Ukuran File Output FFmpeg (Bitrate & CRF Control)

- **Problem**: FFmpeg melakukan _re-encoding_ (crop, burn subtitle) tanpa batas _bitrate_ yang jelas, menyebabkan output membengkak ekstrem (contoh: _source_ 20MB menjadi _output_ 204MB dengan _bitrate_ di atas 20.000 kbps).
- **Solusi**: Menyuntikkan limitasi ukuran secara proaktif di `HwAccel::encode_args()` pada `hwaccel.rs`.
  - Untuk _CPU Encoder_ (`libx264`): Menggunakan `-crf 26` dipadukan dengan limitasi maksimum `-maxrate 4000k` dan `-bufsize 8000k`.
  - Untuk _Hardware Encoder_ (NVENC, QSV, AMF): Secara paksa menggunakan target `-b:v 3000k` dengan `-maxrate 4000k`. Ini akan menekan ukuran file tetap kecil (cocok untuk distribusi Shorts/Reels) tanpa kompromi kualitas yang tampak.

### 4.12. Penyatuan Sistem Warna dan Estetika Terminal (Dark-First)

- **Problem**: Inkonsistensi warna dan gaya membulat (_rounded_ / _bento_) di banyak komponen sebelumnya menyulitkan perombakan desain secara merata, serta kurang mencerminkan nuansa aplikasi teknis profesional.
- **Solusi**: Mengadopsi pedoman desain `UI_DESIGN.md` yang ketat (Terminal-tool aesthetic). Mengganti seluruh kelas _hardcoded_ dengan sistem token bawaan daisyUI (`base-100`, `base-content`, `accent`, dll). Seluruh _primitive components_ kini mengimplementasikan ujung tajam absolut (`rounded-none` / 0px radius) dan menghilangkan warna _vivid_ agar tidak mendistraksi mata (kecuali pada elemen kritis).

### 4.13. Standarisasi Komponen Primitif UI (Pure Vue + Tailwind)

- **Problem**: Kebutuhan komponen yang solid sempat memicu wacana penggunaan _framework_ eksternal seperti Nuxt UI atau penggunaan variabel CSS manual yang berantakan.
- **Solusi**:
  1. Menolak penggunaan library komponen eksternal sepenuhnya.
  2. Merancang primitif kustom (`CButton.vue`, `CInput.vue`, `CCard.vue`, `CSlider.vue`, dsb.) yang membungkus token daisyUI secara efisien.
  3. Mendaftarkan komponen-komponen utama secara global di `main.ts` agar dapat diakses bersih tanpa impor berulang di seluruh _view_.

### 4.14. Ekstraksi Komponen ScanResultCard & Perbaikan peer-checked

- **Problem**:
  1. Kode iterasi daftar hasil _scan_ (AI & Heatmap) berulang (_duplicate_) secara panjang lebar di `SourceSegmentsPanel.vue`.
  2. Implementasi gaya Tailwind `peer-checked:opacity-100` gagal menargetkan elemen `<IconCheck>` karena spesifikasi hierarki penyeleksi turunan saudara (_descendant of a sibling_) di Tailwind yang kaku.
- **Solusi**: Mengabstraksi keseluruhan baris menjadi komponen `ScanResultCard.vue` dan menggunakan reaktivitas _state_ Vue (`:class`) ketimbang CSS _pseudo-selectors_, membuat panel sumber segmen jauh lebih pendek dan elegan.

### 4.15. Perbaikan Dinamis Padding & Minimal Durasi Klip

- **Problem**: Pengaturan padding dan durasi minimum di UI tidak mengubah hasil akhir klip karena segmen dipotong secara statis mengikuti data analisis awal (heatmap). Terjadi bug pada padding bernilai negatif akibat definisi variabel Rust bertipe `u32`.
- **Solusi**: Mengubah tipe `padding` menjadi `i32` di `models.rs`, dan mengimplementasikan injeksi ulang perhitungan `start`/`end` langsung pada `ClipVideoUseCase::execute` di `orchestrator/clip/mod.rs`. Sistem sekarang secara otomatis memekarkan klip (_deficit allocation_) beserta penjagaan batas (_underflow shifting_) ke ujung lawannya jika titik potong awal melampaui detik `0.0`.

### 4.16. Penyelamatan Kompilasi GitHub Actions & Pemendekan Path Windows

- **Problem**: Path kompilasi `whisper-rs-sys` pada OS Windows melampaui limit _MAX_PATH_ (260 karakter), dan setelan _default feature_ Vulkan menyebabkan kegagalan build otomatis pada _runner_ Mac/Ubuntu yang tidak menginstal Vulkan SDK.
- **Solusi**:
  1. Menerapkan pengalihan `target-dir = "../t"` pada _local cache_ khusus lingkungan Windows.
  2. Modifikasi `release.yml` GitHub Actions untuk menghilangkan _default features_ secara global, lalu mem-_passing_ argumen spesifik `--features gpu-metal` khusus macOS dan menginjeksi dependensi GitHub Action `humbletim/install-vulkan-sdk` agar _runner_ Windows/Ubuntu dapat meng- _compile_ _shader_ Vulkan secara mulus demi 100% stabilitas rilis distribusi.

### 4.17. Standarisasi Logging Terpusat via Tauri Plugin

- **Problem**: Implementasi logging sebelumnya dilakukan secara manual menggunakan kombinasi `tracing-subscriber` dan `tracing-appender`, serta kurang terintegrasi secara praktis dengan konsol webview frontend.
- **Solusi**:
  1. Menghapus manajemen log manual dan menggantinya dengan pustaka resmi `tauri-plugin-log` (v2).
  2. Mengganti seluruh pemanggilan macro `tracing::info!` dan kawan-kawannya di seluruh _codebase_ Rust menjadi `log::info!` (pustaka standar `log`), serta mencabut dependensi `tracing` sepenuhnya. Hal ini dikarenakan `tauri-plugin-log` berintegrasi secara _native_ dan menangkap event dari _facade_ `log` untuk ditulis ke file dan diteruskan ke _webview_.
  3. Memanggil fungsi `attachConsole()` di dalam `main.ts` Vue untuk meneruskan seluruh riwayat logging backend ke antarmuka _Developer Tools_ browser tanpa merusak integrasi pelaporan progres `GlobalStatusBar.vue` yang berjalan murni via Tauri Event Emitter.

### 4.18. Peningkatan Akurasi Deteksi Emosi (ViT) & Modularisasi ONNX

- **Problem**: Model ONNX FERPlus (30MB) yang sebelumnya digunakan untuk mendeteksi emosi wajah sangat tidak akurat dalam menangani variasi mikro-ekspresi _Youtuber Gaming_ karena arsitektur lawas dan limitasi input gambar yang sangat kecil (64x64 Grayscale). Selain itu, logika pengunduhan dan manajemen sesi ort::session::Session terkunci keras di dalam visual.rs, menyulitkan ekspansi fitur AI di masa depan.
- **Solusi**:
  1. Melakukan migrasi model ke **Vision Transformer (ViT)** (Xenova/facial_emotions_image_detection berukuran ~330MB) yang dilatih menggunakan dataset modern.
  2. Menyesuaikan ulang pipa pra-pemrosesan (_preprocessing_) gambar di Rust agar mengubah _frame_ menjadi ukuran 224x224 RGB, menerapkan normalisasi mean/std ImageNet, dan me-_mapping_ output label secara akurat.
  3. Mengabstraksi logika _download_, _hardware acceleration_ (DirectML), dan _caching session_ ke dalam _struct_ mandiri OnnxModelManager pada crate::ai::onnx. Hal ini membuat seluruh model AI berformat .onnx di masa depan (seperti _SpeechBrain_ atau _Voice Cloning_) dapat di-_spawn_ hanya dengan satu baris instansiasi global.

### 4.19. Kurasi Konfigurasi Subtitle & Sinkronisasi Settings ↔ Studio Inspector

- **Problem**: Pengaturan subtitle di `SubtitleSection.vue` dan `InspectorPanel.vue` membingungkan karena tiga kontrol tumpang tindih (`style`, `animation`, `border_style`). Field `subtitle.style` ada di `config.json` tetapi **tidak dipakai** backend ASS (`ass_writer.rs` hanya membaca `animation` + `border_style`). Font masih berupa input teks bebas, warna masih format ASS mentah, dan UI kedua lokasi tidak selaras.
- **Solusi**:
  1. Membuat **single source of truth** frontend di `src/constants/subtitle.ts` (preset, font, lokasi, konversi warna ASS ↔ hex) dan komponen bersama `SubtitleStyleControls.vue` + `AssColorPicker.vue`.
  2. Mengganti tiga kontrol terpisah menjadi satu **Preset Gaya**: Plain (`animation=none`, `border_style=1`), Hormozi, Karaoke, Brutalist Box (`border_style=3`). Field `style` legacy tetap disinkronkan saat preset dipilih agar kompatibel dengan `config.json` lama.
  3. Font diubah menjadi **dropdown** (Arial, Impact, Bangers, Inter, TheBoldFont, Courier New). Warna teks & background memakai **color picker** native dengan konversi otomatis ke format ASS `&HAABBGGRR`; background mendukung slider opasitas.
  4. `PreviewPanel.vue` memakai utilitas warna yang sama agar preview real-time konsisten dengan output render.

### 4.20. Toggle Burn Watermark & Burn Subtitle (Preview + Pipeline Render)

- **Problem**: Watermark dan subtitle selalu ditampilkan di preview Studio dan selalu di-burn saat render, tanpa opsi mematikan salah satunya secara independen dari aset/transkripsi yang ada.
- **Solusi**:
  1. Menambahkan field config `burn_watermark: bool` dan `burn_subtitle: bool` (default `true`) di `models.rs`, `defaults.rs`, dan `settings.ts`.
  2. **Inspector Studio** — kartu Branding: toggle **Burn Watermark**; kartu Kustomisasi Subtitle: toggle **Burn Subtitle**. Kontrol terkait (posisi watermark / gaya subtitle) dinonaktifkan saat toggle off.
  3. **Preview** — overlay watermark/subtitle disembunyikan jika toggle masing-masing `false`.
  4. **Backend** — `clip/mod.rs` dan `clip/subtitle.rs` hanya memproses watermark/subtitle jika flag burn aktif. `TimelinePanel.vue` meneruskan `use_subtitle` dari `burn_subtitle`.
  5. **Pemisahan tanggung jawab**: `subtitle.enabled` = Whisper AI / generate transkripsi; `burn_subtitle` = preview + burn ASS ke video output.

### 4.21. Cache Global Restreamer (Fingerprint DB Lintas Match / Job)

- **Problem**: Setiap match/VOD utama memakai `job_dir` berbeda (`jobs/{video_id}/`). Saat meng-clip match 2 dari live stream yang sama, aplikasi mengunduh ulang audio restreamer 8 jam dan membangun ulang fingerprint database (`build_or_load_fingerprint_db`) — proses paling lambat — meskipun restreamer VOD identik.
- **Solusi**:
  1. Modul baru `orchestrator/restreamer_cache.rs` menyimpan aset restreamer secara **global per `restreamer_video_id`**:
     ```
     AppData/cache/restreamers/{restreamer_id}/
     ├── audio.m4a
     ├── audio_16k.wav
     ├── fingerprint.bin      ← generate_db sekali, dipakai ulang
     └── sync/{main_video_id}_{moments_hash}.json
     ```
  2. `audio_sync.rs` memakai path global tersebut, bukan `job_dir`. Hasil sinkronisasi per kombinasi video utama + momen epik tetap di-cache terpisah.
  3. **Migrasi otomatis** dari cache lama di `jobs/{video_id}/` ke cache global saat file legacy terdeteksi.

### 4.22. Pencarian Restreamer Multi-Query (Judul Clickbait / Non-Literal)

- **Problem**: Pencarian restreamer hanya memakai satu kueri `ytsearch` berdasarkan judul VOD resmi (mis. `AE vs RRQ`). Restreamer Indonesia sering memakai judul clickbait yang tidak menyebut kedua tim secara literal (mis. _"Nobar MPL ID S18"_, _"Akankah AE wangi hari ini?"_). Parameter `search_keywords` dari frontend juga diabaikan (`_custom_keywords`).
- **Solusi**:
  1. **Ekspansi heuristik** — dari judul match diekstrak tim (`vs`), liga (`MPL`, `MSC`, `MDL`), lalu dibuat hingga 8 kueri: `{timA} {timB} nobar`, `live reaction`, `reaksi`, `{liga} nobar`, dll.
  2. **Ekspansi AI opsional** — jika provider AI dikonfigurasi, AI menghasilkan ~6 kueri tambahan yang realistis untuk konteks nobar/reaksi MLBB Indonesia.
  3. Pencarian dijalankan **bertahap**; hasil digabung & deduplikasi per channel/video ID; berhenti setelah ~10 kandidat. Filter durasi (>1 jam) dan jendela tanggal upload tetap berlaku.
  4. Cache pencarian (`restreamer_search.json`) memakai `queries_hash` agar invalidasi akurat saat kueri berubah.
  5. **UI Studio** — field kata kunci restreamer ditampilkan juga di mode Reaksi (`AE RRQ MPL S18`), tidak hanya mode meme shorts.
  6. Verifikasi akhir tetap via **audio fingerprinting** saat sinkronisasi — judul clickbait tidak masalah selama audionya cocok.

### 4.23. Refactor Audit Backend — Modularisasi `orchestrator/compilation/`

- **Problem**: File `orchestrator/compilation.rs` (~1800 baris) menjadi _god file_ yang mencampur model data, helper, ekstraksi audio, deteksi momen epik, pencarian restreamer, sinkronisasi audio, dan clipping.
- **Solusi**: Memecah menjadi folder `orchestrator/compilation/`:
  ```
  orchestrator/compilation/
  ├── mod.rs              # PrepareCompilationUseCase + execute orchestration
  ├── models.rs           # EpicMoment, RestreamerInfo, cache entries
  ├── helpers.rs          # emit_stage, utilitas bersama
  ├── audio_extraction.rs
  ├── moment_detection.rs
  ├── restreamer_search.rs
  ├── audio_sync.rs
  └── clipping.rs
  ```
  API publik (`PrepareCompilationResult`, `EpicMoment`, dll.) di-_re-export_ dari `mod.rs`. Command `prepare_compilation` / `execute_compilation` di `commands/video.rs` tidak berubah.

### 4.24. Pemisahan `utils.rs` & Modularisasi Dependensi Sistem

- **Problem**: `utils.rs` menjadi tempat pembuangan kode yang tidak sesuai ranahnya (`AppDependencies`, deteksi GPU, browser, unduhan model ONNX).
- **Solusi**:
  1. `AppDependencies` → `deps/manager.rs`
  2. `get_system_gpus()` → `system/gpu.rs`
  3. `get_installed_browsers_list()` → `system/browser.rs`
  4. `ensure_model_downloaded()` → `ai/onnx.rs`
  5. `utils/` kini hanya berisi: `find_executable`, `kill_processes`, `date`
  6. Helper ASS (`build_render_config`, `apply_brutalist_box_style`, `try_generate_emotion_debug_ass`) dipindah ke `transcription/ass_writer.rs`

### 4.25. Refactor Face Tracker, Segment Audio & Perampingan Commands

- **Problem**: `face/tracker.rs` terlalu besar; logika analisis audio segmen bercampur di `commands/video.rs`; I/O WAV tersebar.
- **Solusi**:
  1. `face/tracker.rs` dipecah: `face/frame_extractor.rs`, `face/tracker_strategy.rs`, `face/tracker.rs` (orkestrasi tipis).
  2. `decode_wav` / `write_wav_segment` → `transcription/audio.rs`
  3. Logika `analyze_segment_audio` → `orchestrator/segment_audio.rs` (`AnalyzeSegmentAudioUseCase`)
  4. `commands/video.rs` menjadi _thin router_ dengan helper `build_pipeline_context()` — hanya meneruskan ke use case yang sesuai.

### 4.26. Modularisasi Cropper (Strategy Pattern)

- **Problem**: `processing/cropper.rs` monolitik dengan banyak mode crop dalam satu file.
- **Solusi**: Folder `processing/cropper/`:
  ```
  processing/cropper/
  ├── mod.rs           # create_crop_strategy() factory
  ├── default.rs
  ├── full.rs
  ├── full_face.rs
  ├── center_face.rs
  └── passthrough.rs
  ```
  Setiap mode crop adalah strategi terpisah yang mengimplementasikan trait `CropStrategy`.

### 4.27. Supabase Graceful Offline & Ekstraksi OAuth

- **Problem**: Aplikasi _panic_ saat startup jika env Supabase tidak dikonfigurasi; logika OAuth TCP listener bercampur di `supabase.rs`.
- **Solusi**:
  1. `SupabaseClient::offline()`, `is_available()`, `require_available()` — `lib.rs` tidak lagi panic; mode offline aman.
  2. OAuth TCP listener diekstrak ke `auth/oauth_server.rs` + `auth/mod.rs`
  3. Command baru `is_supabase_available` (belum dipakai UI, tersedia untuk deteksi offline di masa depan).

### 4.28. Standarisasi Error Supabase via `CliptzyError`

- **Problem**: Error Supabase masih berupa `String` atau `unwrap()` di beberapa path; tidak konsisten dengan error type terpusat.
- **Solusi**:
  1. Menambahkan variant `CliptzyError::Supabase(String)` di `error.rs`
  2. Seluruh method publik `supabase.rs` mengembalikan `Result<_, CliptzyError>`
  3. `commands/auth.rs` dan `commands/sync.rs` mengembalikan `CliptzyError` (bukan `String`)
  4. `CliptzyError` mengimplementasikan `serde::Serialize` sebagai string agar frontend tetap kompatibel via `catch (err)`

### 4.29. Modularisasi `orchestrator/clip/` (Folder per Fase Pipeline)

- **Problem**: Setelah refactor fase di `clip.rs`, file masih ~750 baris dan sulit dirawat — tidak konsisten dengan struktur `orchestrator/compilation/`.
- **Solusi**: Memecah `orchestrator/clip.rs` menjadi folder:
  ```
  orchestrator/clip/
  ├── mod.rs          # ClipVideoUseCase + execute() + re-export publik
  ├── models.rs       # ClipPayload, ClipResult, ClipPaths, cache entries
  ├── helpers.rs      # apply_segment_bounds, clip_paths, probe_output_dimensions
  ├── download.rs     # download_phase
  ├── emotion.rs      # emotion_phase
  ├── crop.rs         # crop_phase + face keyframes + debug ASS
  ├── subtitle.rs     # subtitle_phase + transkripsi/cache
  └── finalize.rs     # stack_phase + thumbnail_phase
  ```
  - `impl ClipVideoUseCase` tersebar per modul fase (pola Rust valid).
  - API publik tetap: `ClipPayload`, `ClipResult`, `ClipVideoUseCase` — `commands/video.rs` dan `TimelinePanel.vue` tidak perlu diubah.
  - Event progress `clip-progress` tetap dipancarkan via `orchestrator/pipeline.rs::emit_progress`.

### 4.30. Verifikasi Integritas IPC Frontend ↔ Backend

- **Konteks**: Setelah seluruh refactor audit, perlu dipastikan `src/` (Vue) masih berkomunikasi dengan backend.
- **Hasil Verifikasi** (Agustus 2026):
  1. `cargo check` (backend) dan `npm run build` (frontend) — **lulus tanpa error**.
  2. Semua `invoke()` di `src/` terdaftar di `lib.rs::invoke_handler` (25+ command).
  3. Payload `clip_video` dari `TimelinePanel.vue` (snake_case) cocok dengan `ClipPayload` Rust.
  4. Tauri v2 otomatis memetakan camelCase JS ↔ snake_case Rust untuk argumen command (`videoUrl` → `video_url`, dll.).
  5. Event `clip-progress` didengarkan `GlobalStatusBar.vue` — progres render real-time tetap berfungsi.

### 4.31. Implementasi Lanjutan Strategy Cropper & B-Roll UI

- **Konteks**: Telah dilakukan penambahan berbagai mode pemotongan video (*crop modes*) tingkat lanjut seperti `SplitFaceCrop`, `FullFaceCrop`, `MultiFaceCrop`, `SplitBrollCrop`, dan `PassthroughCrop` tanpa ada pembaharuan dokumentasi yang memadai sebelumnya.
- **Backend**:
  1. Penambahan file logika modul di `processing/cropper/` dan abstraksi factory `create_crop_strategy`.
  2. Implementasi `broll_manager.rs` untuk memilih klip stok latar secara acak dari direktori B-roll.
  3. Modifikasi fungsi `get_two_faces_normalized_centers` pada `face/tracker.rs` khusus untuk memfasilitasi kebutuhan podcast dua arah (`MultiFaceCrop`).
- **Frontend**:
  1. Pembuatan `BrollAssetsSection.vue` dalam layar *Settings* (disinkronisasi ke PINIA `broll_dir`).
  2. Ekstraksi spesifikasi metadata *crop mode* (`requiresFaces`, `requiresBroll`, icon, deskripsi) ke `src/constants/cropModes.ts`.
  3. Modifikasi `InspectorPanel.vue` guna memunculkan pesan peringatan UI dinamis tergantung syarat tiap mode.

### 4.32. Integrasi Cek & Instalasi Otomatis yt-dlp via Crate `yt-dlp`

- **Problem**: Panel "Dependensi Eksternal" di Settings (`EngineSection.vue`) sebelumnya hanya memeriksa dan memasang FFmpeg dan Deno. `yt-dlp` belum tercatat dalam UI maupun didukung instalasi otomatisnya, padahal `yt-dlp` adalah dependensi krusial untuk scraping video YouTube.
- **Solusi**:
  1. Memanfaatkan crate `yt-dlp` yang sudah ada di dependensi Rust (`yt_dlp::client::deps::LibraryInstaller`) untuk mengunduh binary resmi `yt-dlp` langsung dari GitHub release sesuai platform/arsitektur pengguna ke direktori `app_data_dir()/bin`.
  2. Memperluas struct `DependencyStatus` dengan field `ytdlp_installed: bool` dan `ytdlp_version: String`, serta mengoptimalkan fungsi `check_dependencies` di `deps/manager.rs` agar mendeteksi keberadaan binary di PATH maupun folder bin lokal aplikasi via `find_executable`.
  3. Mengekspos command baru `install_ytdlp` di `deps/manager.rs` dan mendaftarkannya di `lib.rs::invoke_handler` serta menyertakannya dalam pipeline `install_dependencies`.
  4. Menambahkan card `yt-dlp` di `EngineSection.vue` dengan tombol aksi responsif ("Pasang" / "Perbarui" / status checkmark) dan sinkronisasi progress instalasi secara real-time.

### 4.33. Integrasi Agen AI & Penanganan Bug rig-core (Custom Provider)

- **Problem**: Pengguna mendapati error `JsonError` ketika menjalankan test Agen AI di UI, model dropdown di settings sering hilang, serta command `ask_agent` mengalami panic pada state management.
- **Solusi**:
  1. **Perbaikan Tauri State**: Fungsi `ask_agent` memicu panic karena mencoba menarik `AppConfig` melalui `tauri::State`. Ini diperbaiki dengan memuat config langsung dari disk (`AppConfig::load()`), sejalan dengan arsitektur Rust kita.
  2. **Perbaikan UI Vue Lifecycle**: Model yang sedang aktif terhapus dari Vuex/Pinia state saat dropdown kosong. Diperbaiki di `AISection.vue` dengan menginjeksi opsi statis untuk nilai yang `tersimpan` (`<option :value="...">...</option>`) jika model belum di-fetch dari API.
  3. **Injeksi `stream: false` pada reqwest (rig-core)**: Proxy kustom milik pengguna memaksa *Server-Sent Events (SSE)* streaming karena rig-core mengomit atribut stream. Memperbaikinya dengan memodifikasi builder: `.additional_params(serde_json::json!({ "stream": false }))`, sehingga proxy mengembalikan format JSON biasa.
  4. **Migrasi API Legacy (rig-core 0.42.0)**: Update terbaru `rig-core` merubah endpoint default ke `Responses API` (mengharap `object: "response"`). Namun, mayoritas proxy masih memakai `Chat Completions` API (`chat.completion`). Diperbaiki dengan mengikat `client.completions_api()` saat inisialisasi Client builder.
  5. **Smart Fallback (Tanpa Tool)**: Menambahkan blok retry otomatis pada pemanggilan LLM. Jika AI Proxy gagal memproses parameter `tools` (biasanya terjadi karena model/proxy tidak support spesifikasi *Function Calling* milik OpenAI), aplikasi akan seketika mengulang request secara polos (hanya Prompt biasa) dan orchestrator `moment_detection.rs` akan fallback menggunakan `extract_json_array` untuk mengambil output.


### 4.34. Perbaikan Bias Pusat Pelacakan Wajah (Face Tracking Offset)

- **Problem**: Pengguna mendapati bahwa wajah di video akhir sedikit melenceng ke kanan, serta pada mode `split_face`, wajah terlalu kecil di paruh bawah kanvas.
- **Solusi**:
  1. **Pusat Geometris Wajah**: Daripada menerapkan offset statis yang bergantung pada dimensi kanvas, perbaikan diterapkan langsung di *engine* pelacakan wajah (`face/tracker.rs` & `face/tracker_strategy.rs`). Bounding box dari *SeetaFace/rustface* sering mencakup kuping/rambut. Oleh karena itu, kita menggeser _center_ X (`cx`) menjadi **55% dari lebar bounding box** (`bbox.x() + bbox.width() * 0.55`) untuk memastikan target terpusat presisi pada fitur tengah wajah (hidung).
  2. **Skala Mode `split_face`**: Memodifikasi _filter graph_ FFmpeg di `split_face.rs` untuk menerapkan _zoom_ ekstra (**1.3x**) khusus pada video `split_bottom`, dan **1.2x** pada `full_face.rs`, sehingga wajah terlihat lebih besar dan proporsional.

### 4.35. Perbaikan Kompilasi Lintas OS (Cross-Compilation macOS) & Dead Code

- **Problem**: Ketika pengguna melakukan _build_ untuk target macOS Apple Silicon (`aarch64-apple-darwin`) via GitHub Actions, _compiler_ Rust mengalami _error_ `file not found for module models` pada `src/ai/mod.rs` serta _warning_ `unreachable expression` di `hwaccel.rs`.
- **Solusi**:
  1. **Case-Sensitivity File System**: Menghapus deklarasi `pub mod models;` yang memanggil direktori kosong (`src/ai/models`) karena tidak digunakan. Hal ini menyelesaikan _error_ di OS dengan file system *case-sensitive* (seperti Linux/macOS runner) yang sensitif terhadap perubahan *case* folder Git.
  2. **Unreachable Code**: Memperbaiki makro kondisional kompilasi di `hwaccel.rs` menggunakan `#[cfg(not(target_os = "macos"))]` pada cabang *fallback* CPU, sehingga *compiler* macOS tidak membuang ekspresi tersebut sebagai kode mati (_dead code_).

### 4.36. Single Source of Truth (SSOT) Model ONNX & Command Manajemen UI

- **Problem**: Model ONNX (ViT, Wav2Vec2, AST, RoBERTa, SeetaFace) sebelumnya memiliki URL hardcoded tersebar di 5+ file analyzer (`visual.rs`, `voice.rs`, `audio.rs`, `text.rs`, `face/tracker.rs`). Tidak ada sinkronisasi metadata (nama, kategori, ukuran) antara backend dan frontend. UI Settings tidak memiliki halaman manajemen model (list/download/delete). Bug: tokenizer RoBERTa mengunduh file salah (`model.onnx` bukan `tokenizer.json`).

### 4.37. Perbaikan Job History Dashboard & Auto-Refresh (Event-Driven)

- **Problem**: Aktivitas terakhir di `DashboardView.vue` tidak muncul saat user memproses clip video. Root cause:
  1. Command `scan_video` (dipanggil oleh `previewVideo` di Studio) **tidak pernah** memanggil `upsert_job_history`, sehingga job tidak tersimpan saat URL dimuat.
  2. Composable `useJobHistory()` dipanggil manual via `loadHistory()` di `onMounted` setiap komponen, sehingga tidak reaktif lintas komponen/halaman.
  3. Tidak ada mekanisme real-time refresh saat backend menulis history baru.

- **Solusi**:
  1. **Backend (`scan_video`)**: Menambahkan parameter `app: tauri::AppHandle` dan memanggil `upsert_job_history` dengan status **"Draft"** setelah berhasil menganalisis video YouTube atau lokal. Untuk video lokal, `video_id` dibuat unik menggunakan `std::time::SystemTime` timestamp (`local_{timestamp}`).
  2. **Backend (`upsert_job_history`)**: Menambahkan `app.emit("job-history-updated", ())` setelah menyimpan ke store, sehingga frontend otomatis tahu ada perubahan tanpa polling.
  3. **Frontend (`useJobHistory.ts`)**: 
     - Refactor untuk mendengarkan event Tauri `job-history-updated` via `listen()` di dalam `onMounted`.
     - Setiap kali event diterima, otomatis memanggil `loadHistory()` untuk refresh data.
     - Cleanup listener di `onUnmounted` untuk mencegah memory leak.
  4. **Frontend (Komponen Dashboard)**: Menghapus semua `onMounted(() => loadHistory())` manual di `ActivityGrid.vue`, `StatsOverview.vue`, dan `LibraryView.vue` — composable sekarang auto-load dan auto-refresh.

- **Hasil**: 
  - Saat user memasukkan URL di Studio (`handleLoadVideo`), job langsung muncul di Dashboard dengan status "Draft".
  - Saat proses clip/compilation dimulai, status berubah menjadi "Processing".
  - Saat selesai atau gagal, status menjadi "Completed" atau "Failed".
  - Semua perubahan status **langsung terlihat** di Dashboard tanpa perlu refresh manual atau navigasi ulang.
  - User bisa klik job di Dashboard/Library untuk melanjutkan proses yang gagal atau diulang.

- **File yang diubah**:
  - **Backend**: `src-tauri/src/orchestrator/scan.rs` (tambah `AppHandle` param + panggil `upsert_job_history`), `src-tauri/src/commands/video.rs` (tambah `use tauri::Emitter` + emit event).
  - **Frontend**: `src/composables/useJobHistory.ts` (event listener), `src/components/dashboard/ActivityGrid.vue`, `src/components/dashboard/StatsOverview.vue`, `src/views/LibraryView.vue` (hapus manual `loadHistory`).
- **Solusi**:
  1. **Backend Registry (`src-tauri/src/ai/onnx.rs`)**:
     - Membuat `OnnxModelInfo` struct (Serialize) + const `ONNX_MODEL_REGISTRY` — 6 model: `visual` (emotion_vit.onnx, ~330MB), `voice` (wav2vec2_superb_er.onnx, ~380MB), `audio` (ast_audioset.onnx, ~350MB), `text` (twitter_roberta_emotion.onnx, ~500MB), `text_tokenizer` (twitter_roberta_tokenizer.onnx → **tokenizer.json**, ~3.6MB), `face` (seeta_fd_frontal_v1.0.bin, ~2MB).
     - Setiap entry: `id`, `file`, `url`, `display_name`, `category`, `description`, `approx_size`, `tags[]`.
     - Helper: `find_model(id)`, `find_model_by_file(file)`, `model_path_for(file)`, `models_dir()`, `model_statuses()`.
     - `ensure_model_downloaded` refactor: memprioritaskan URL dari registry by filename (backward-compatible, fallback ke arg `url`).
  2. **Tauri Commands** (registered `lib.rs` invoke handler):
     - `list_onnx_models` → `Vec<OnnxModelStatus>` (`{ id, exists, size_bytes, path }`) — status disk aktual untuk UI.
     - `download_onnx_model(id)` → streaming download via `reqwest::bytes_stream()` + `futures_util::StreamExt`, atomic write ke `.part` temp lalu rename; memancarkan event `onnx-download-progress` (ProgressEvent shape) untuk progress bar real-time.
     - `delete_onnx_model(id)` → hapus file dari `AppData/models/`.
  3. **Analyzer Refactor (SSOT Adoption)**:
     - Semua `OnnxModelManager::new(file, url)` di `analysis/{visual,voice,audio,text}.rs` dan `face/tracker.rs` (2 sites) kini memanggil `find_model(id).map(|m| m.url).unwrap_or("")` — menghilangkan hardcoded URL duplikat.
     - **Bug Fix**: `text.rs` tokenizer sekarang mengunduh `tokenizer.json` (sebelumnya salah pakai `model.onnx` URL).
  4. **Frontend (`src/`)**:
     - `constants/onnxModels.ts` — mirror registry backend (tokenizer URL diperbaiki, approx size → `~3.6 MB`).
     - `components/settings/ModelsSection.vue` — UI baru: list 6 model (status dot, nama, kategori, ukuran, tags), tombol Unduh/Hapus/Unduh Ulang per model, tombol "Unduh Semua", inline progress bar per model, summary strip (terpasang count), listener `onnx-download-progress` (onMounted, unlisten onUnmounted) untuk progress streaming real-time.
  5. **Cargo**: Menambahkan `futures-util = "0.3"` (sudah di lock, no version bump) untuk `StreamExt::next()`.
  6. **Verifikasi**: `cargo check` clean (6.6s), `npm run build` clean (1.6s).
- **Catatan**: File `.part` tidak dibersihkan otomatis saat download dibatalkan mid-way (next `list_onnx_models` mengabaikannya; retry overwrites). Registry sekarang SSOT tunggal untuk semua model ONNX — frontend hanya mirror pasif.

### 4.38. Perbaikan VFX Durasi, Normalisasi Audio Mix, & Debug Mode MSI Afterburner OSD HUD

- **Problem**:
  1. **Visual VFX Terpotong**: Efek meme video (mis. durasi 5 detik) terpotong secara visual hanya tampil 1-2 detik mengikuti *bounding window* emosi AI, meskipun audionya tetap lanjut berbunyi.
  2. **Audio Video Utama Redup Drastis**: Setiap penambahan efek video membuat audio utama game semakin pelan secara eksponensial.
  3. **Debug Mode Terbatas & Terpotong**: Mode debug lama hanya membakar *bounding box* wajah sebelum video di-crop ke 9:16 sehingga teks dan kotak terdistorsi/hilang, serta belum menampilkan telemetri analisis AI secara menyeluruh.

- **Solusi**:
  1. **Durasi Visual Penuh VFX (`vfx.rs`)**: Mengganti ekspresi enable pada filter `overlay` FFmpeg dari `'between(t, start, end)'` menjadi `'gte(t, start)'` dengan opsi `eof_action=pass`. Dengan ini, video efek berjalan sesuai durasi alaminya sampai EOF selesai secara independen. Selain itu, memberi jarak minimal 4 detik antar pemicu efek di `effects.rs`.
  2. **Single-Pass Audio Mix (`amix` dengan `normalize=0`)**: Membuang chaining pairwise `amix` berulang di `apply_vfx` yang membagi sinyal input ($1/2^N$). Seluruh *stream* audio efek yang telah diberi `adelay` dikumpulkan dan dicampur sekaligus bersama track audio utama (`0:a`) dalam satu node tunggal: `amix=inputs=N+1:duration=first:dropout_transition=0:normalize=0`. Volume asli game tetap 100% utuh tanpa redaman.
  3. **MSI Afterburner / RTSS OSD HUD (`ass_writer.rs` & `subtitle.rs`)**:
     - Memperluas `EmotionTimeline` dan `EmotionCacheEntry` untuk menyimpan seluruh modalitas AI (`fusion`, `visual`, `audio`, `voice`, `text`).
     - Mengimplementasikan `generate_msi_afterburner_osd(...)` yang menghasilkan subtitle ASS dengan style `MSI_OSD`: font monospace `Consolas`, `BorderStyle: 3` dengan box latar belakang gelap transparan (`&HA0101010`), teks label amber RTSS (`&H002080FF&`), nilai cyan (`&H00FFFF00&`), skor hijau (`&H0000FF00&`), dan cuplikan teks Whisper putih (`&H00FFFFFF&`).
     - Memindahkan pembakaran debug ASS dari fase *pre-crop* ke fase *post-crop* (setelah watermark) di `burn_video_effects` sehingga HUD selalu tajam, presisi pada resolusi vertikal (1080x1920), dan tidak tertutup elemen visual lainnya.
     - Memperbarui label deskripsi di `EngineSection.vue`.

### 4.39. Migrasi Model Visual ViT FER2013 & Audit Best Practice Arsitektur ONNX

- **Problem**:
  1. Model emosi visual lama dari Xenova perlu dimigrasi ke model komunitas modern `onnx-community/face-emotion-detection-ONNX` (fine-tuned pada FER2013). Urutan label output model baru (Angry=0, Disgust=1, Fear=2, Happy=3, Sad=4, Surprise=5, Neutral=6) berbeda dari model lama, sehingga jika tidak disesuaikan, deteksi emosi visual akan salah klasifikasi secara fatal.
  2. Audit arsitektur pada `src-tauri/src/ai/onnx.rs`:
     - *Separation of Concerns*: Handler Tauri IPC (`list_onnx_models`, `download_onnx_model`, `delete_onnx_model`) bercampur di dalam modul domain AI `ai/onnx.rs`, melanggar konvensi di mana semua perintah IPC berada di `commands/*.rs`.
     - *Concurrency Race Condition*: `OnnxModelManager::ensure_loaded` dapat melempar `CliptzyError` jika dua thread concurrent mencoba mengisi `OnceCell` secara simultan.
     - *Inefisiensi Memori (RAM Spikes)*: `ensure_model_downloaded` lama memuat 350-500 MB file model sekaligus ke dalam buffer RAM (`response.bytes()`) sebelum menulisnya secara blocking ke disk.
     - *Ketiadaan Fallback GPU*: Session builder DirectML langsung melempar error dan membatalkan analisis jika sistem/driver tidak kompatibel dengan DirectML, alih-alih fallback ke CPU.

- **Solusi**:
  1. **Update Registry & Frontend SSOT**:
     - Memperbarui entri `visual` di `ONNX_MODEL_REGISTRY` dan `src/constants/onnxModels.ts` ke URL `https://huggingface.co/onnx-community/face-emotion-detection-ONNX/resolve/main/onnx/model.onnx`, nama file `face_emotion_detection.onnx` (~343 MB), dan tag 7 emosi.
  2. **Penyesuaian Input/Output di `visual.rs`**:
     - Input tensor tetap `pixel_values` (224×224 RGB dengan normalisasi mean=[0.5, 0.5, 0.5] & std=[0.5, 0.5, 0.5]).
     - Output `logits` di-mapping akurat sesuai urutan FER2013: Index 0=Angry, 1=Unknown (Disgust), 2=Fear, 3=Happy, 4=Sad, 5=Shock (Surprise), 6=Neutral.
     - Menggunakan konstruktor cerdas `OnnxModelManager::from_registry("visual")`.
  3. **Refaktor Arsitektur & Best Practice Rust**:
     - **Separation of Concerns**: Memindahkan fungsi Tauri command decorator ke `src-tauri/src/commands/ai.rs`, dan mendaftarkannya seragam di `src-tauri/src/lib.rs` sebagai `commands::ai::*`. `ai/onnx.rs` tetap mengekspor fungsi tersebut untuk backward compatibility.
     - **Thread-Safety OnceCell**: Jika `OnceCell::set` mengembalikan error karena sudah diisi thread lain, aplikasi tidak lagi panik/gagal melainkan melanjutkan eksekusi dengan aman.
     - **Streaming Zero-Cost Download**: `ensure_model_downloaded` kini menggunakan stream chunking langsung ke file temporary `.part` dan rename atomik, menghilangkan alokasi RAM 500 MB dan mencegah file model korup.
      - **DirectML Graceful Fallback**: Jika DirectML execution provider gagal di Windows, sistem otomatis mencatat `log::warn!` dan fallback ke CPU session builder tanpa menggagalkan proses clip video.

### 4.40. Backend SSOT untuk Model ONNX & Eliminasi Duplikasi `onnxModels.ts`

- **Problem**: Metadata model ONNX didefinisikan ganda di backend Rust (`ONNX_MODEL_REGISTRY` di `src-tauri/src/ai/onnx.rs`) dan frontend TypeScript (`src/constants/onnxModels.ts`). Jika model diubah, ditambahkan, atau dihapus di backend, frontend rentan desinkronisasi atau membutuhkan pembaruan manual di dua tempat.
- **Solusi**:
  1. **Ekspansi Kontrak Data `OnnxModelStatus`**: Menjadikan struct `OnnxModelStatus` di Rust sebagai pembawa data lengkap (metadata registry: `id`, `file`, `url`, `display_name`, `category`, `description`, `approx_size`, `tags` + status disk: `exists`, `size_bytes`, `path`).
  2. **Penghapusan Total `src/constants/onnxModels.ts`**: Menghapus file konstanta frontend tersebut secara permanen.
  3. **Refaktor Frontend `ModelsSection.vue`**: Mengganti ketergantungan statis dengan pemanggilan asinkron `invoke<OnnxModelItem[]>("list_onnx_models")`. Semua aksi unduh, unduh ulang, hapus, dan unduh semua kini beroperasi langsung pada status dinamis yang dikembalikan backend.

### 4.41. Model Emosi Teks Multilingual (MiniLM) & Perbaikan Pipeline Spektrogram Audio (AST)

- **Problem**:
  1. `text: []` kosong di `emotions_{idx}.json`: `emotion_phase` berjalan mendahului transkripsi Whisper sehingga file transkrip belum ada di disk; path transkrip di-hardcode ke `transcript_{idx}_tiny.json` bukannya folder `cache/`; dan format deserialisasi JSON tidak cocok dengan objek pembungkus `SegmentTranscriptCacheEntry`. Selain itu, model teks lama (`twitter_roberta_emotion.onnx`) hanya mendukung bahasa Inggris.
  2. `audio: []` kosong di `emotions_{idx}.json`: Pemetaan label AudioSet pada `audio.rs` salah total (indeks 27 & 28 dimapping sebagai scream/yell padahal sebenarnya singing & choir; teriakan asli indeks 8..14 tidak terdaftar); perhitungan Mel filterbank lama belum mengimplementasikan proyeksi filterbank segitiga standar sehingga logits tidak mencapai threshold.
- **Solusi**:
  1. **Migrasi Model Teks Multilingual (`tanaos-emotion-detection-v1-ONNX`)**:
     - Mengganti model `text` di `ONNX_MODEL_REGISTRY` ke model Multilingual MiniLM-L12 (~180 MB) yang mendukung 100+ bahasa termasuk Bahasa Indonesia secara native.
     - Memperbarui `text.rs` untuk memetakan 8 kelas emosi (*joy, anger, fear, sadness, surprise, disgust, excitement, neutral*).
     - Mengimplementasikan parser transkrip fleksibel yang mendukung format objek `SegmentTranscriptCacheEntry` maupun array flat.
  2. **Sinkronisasi Pipeline Transkripsi & Audio 16kHz**:
     - Menyatukan ekstraksi audio menjadi `audio_16k_{idx}.wav` bersama yang digunakan baik oleh `emotion_phase` maupun `subtitle_phase`.
     - `emotion_phase` memicu pemuatan transkrip Whisper (`load_or_transcribe_segment`) terlebih dahulu jika analisis teks aktif. Hasilnya disimpan ke cache sehingga `subtitle_phase` langsung mendapatkan *cache hit* instan (0 ms).
  3. **Implementasi Spektrogram Mel Filterbank & AudioSet Mapping Lengkap**:
     - Mengimplementasikan `build_mel_filterbank` 128-bin segitiga kontinu (20 Hz - 8000 Hz) dengan proteksi filter sempit di frekuensi rendah.
     - Memperbaiki pemetaan AudioSet secara komprehensif: teriakan (*shout, bellow, yell, screaming*, grunt), tawa (*laughter, giggle, snicker, chortle*), tangis (*crying, whimper, moan, sigh*), dan ledakan/tembakan (*gunshot, explosion*).
     - Menyimpan beberapa emosi berbeda per chunk audio (multi-label) dengan threshold probabilitas > 0.15.

### 4.42. AI Context Arbiter & VFX Meme Director (Multimodal Fusion & Kurasi Efek Cerdas)

- **Problem**:
  1. `fusion.rs` sebelumnya menggunakan pembobotan linear statis (`visual: 0.4, audio: 0.2, voice: 0.3, text: 0.1`) tanpa pemahaman konteks semantik lintas modalitas. Sebagai contoh, ketika streamer mengucapkan ucapan menyerah *"udah bang / ampun bang"* dengan ekspresi wajah meringis ketakutan (ViT mendeteksi *Angry*), sistem linear secara salah mengklasifikasikannya sebagai *Angry*, mengabaikan konteks kepanikan/komedi.
  2. `effects.rs` memilih efek video (`video_effects.json`) secara acak murni hanya berdasarkan kecocokan string emosi (`matching.choose(&mut rng)`), tanpa memperhatikan timing komedi, punchline, maupun narasi momen.
- **Solusi**:
  1. **Modul `ContextArbiter` (`src-tauri/src/analysis/arbiter.rs`)**:
     - Mengumpulkan dan menyatukan 4 modalitas sensorik (*Visual Face & Bounding Box, Voice Acoustic Tone, Audio Events Sound Classifier, dan Transkrip Whisper*) ke dalam *multimodal timeline buckets*.
     - Memberikan katalog efek video lengkap (35+ meme) beserta deskripsi semantik humor, intensitas, dan emosinya kepada model AI.
     - **Integrasi LLM Provider**: Jika provider AI aktif (OpenAI / Gemini / Ollama), sistem memanggil model untuk mengarbitrase emosi sejati per segmen dan menentukan jadwal 0–2 VFX meme pada titik klimaks/punchline dengan jeda minimal (*cooldown*).
     - **Smart Contextual Heuristics Arbiter (Offline Engine)**: Jika pengguna tidak mengonfigurasi API key atau sedang offline, sistem deterministik kontekstual mengevaluasi frasa slang/gaming Indonesia (*"udah bang" / "ampun" / "mati gua"* meng-override wajah marah menjadi *Fear*; *"lah kok" / "gimana dah"* menjadi *Confused*; *"anjir" / "kaget"* menjadi *Shock*) serta memilih VFX yang relevan secara semantik (misal: menyerah → *GTA CJ Ah Shit Here We Go Again* atau *KSI NoNoNo*; kaget → *Vineboom* / *IShowSpeed Scream*; bingung → *The Rock Sus*).
  2. **Persistensi Cache & Dekopling Pembakaran Efek**:
     - `EmotionTimeline` dan `EmotionCacheEntry` kini menyimpan `scheduled_effects`.
     - Jadwal efek langsung terintegrasi dengan MSI Afterburner Debug OSD (`VFX MEME: {name} [ACTIVE]`) dan pembakaran greenscreen di `subtitle_phase` (terhubung ke toggle *"Auto B-Roll"*).

### 4.43. Penumpukan VFX Meme (VFX Stacking & Fast Reaction) & Kalibrasi Anti-False-Angry

- **Problem**:
  1. **Visual Emotion Terlalu Sering "Angry"**: Model FER2013 sering mendeteksi wajah fokus gamer/streamer (alis sedikit bertaut saat menatap layar) sebagai *Angry*, karena indeks probabilitas kelas 0 (Angry) lebih tinggi tipis dibanding Neutral, membanjiri klip dengan meme kemarahan (misal: *cat slamming table*) yang tidak sesuai situasi.
  2. **Efek Meme Terlalu Kaku & Lambat**: Jadwal efek video sebelumnya dibatasi jeda *cooldown* kaku sehingga efek tidak dapat saling tumpang tindih (*stacking*) dan membatasi variasi komedi cepat yang dinamis.

- **Solusi**:
  1. **Kalibrasi Margin Netral Emosi Visual (`src-tauri/src/analysis/visual.rs`)**:
     - Memperkenalkan threshold keyakinan minimum: Jika probabilitas tertinggi `< 0.28`, otomatis diklasifikasikan sebagai `Neutral`.
     - Untuk kelas *Angry* (indeks 0): wajib memiliki probabilitas `probs[0] >= 0.42` DAN selisih margin terhadap *Neutral* `(probs[0] - probs[6]) >= 0.10`. Wajah konsentrasi biasa kini secara akurat dideteksi sebagai `Neutral`.
     - Kalibrasi serupa pada *Disgust* (gerakan bibir saat berbicara) dan *Sad* (menunduk melihat keyboard/gamepad).
  2. **Supresi Multimodal Lintas Sensor (`src-tauri/src/analysis/arbiter.rs`)**:
     - Heuristik dan prompt AI Arbiter secara tegas menyaring wajah *Angry*: jika suara audio/nada vokal tenang dan transkrip tidak mengandung umpatan/teriakan, emosi sejati dikembalikan ke `Neutral`.
  3. **Penumpukan Efek Video Bersusun (VFX Stacking / Combo)**:
     - Mengizinkan penumpukan hingga 2 efek video bersamaan (`active_count < 2`) dengan interval pemicu cepat (0.8s – 1.5s), memungkinkan kombinasi *punchline* (contoh: SFX Vineboom seketika diikuti video reaksi FlightReacts tumpang tindih).
     - Menjaga batas variasi dengan memilih 2–6 efek berbeda per segmen tanpa duplikasi efek yang sama dalam jeda 4 detik.
  4. **Pembersihan Bersih FFmpeg Filtergraph (`vfx.rs` & `burner/mod.rs`)**:
     - Mengubah filter overlay dari `'gte(t, start)'` menjadi `'between(t, start, end)'` dengan durasi efek terhitung presisi (`effect.end_time`), sehingga layer efek yang selesai tidak menumpuk permanen di buffer video.
     - Mempertahankan mixing audio satu arah `amix` dengan `normalize=0` agar game audio tetap 100% lantang tanpa reduksi volume saat efek bersusun berbunyi bersamaan.

### 4.44. Efek Visual Kamera & Filter Bawaan FFmpeg (Zero-Asset Builtin VFX) & Proteksi Panjang Command Windows

- **Problem**:
  1. Penambahan banyak efek video pada klip Shorts berisiko menyebabkan *command-line buffer overflow* di OS Windows jika setiap filter ditambahkan sebagai node terpisah secara naif.
  2. Aset video greenscreen eksternal memerlukan dependensi storage dan I/O decode disk, sedangkan video gaming membutuhkan efek dinamis berbasis kamera (guncangan layar / *screen shake*, kilatan *flashbang*, desaturasi *black & white*, distorsi *deep-fried*, *punch zoom*, *red tint*, *negate*, *blur*, *sepia*, dan *rainbow cycling*) yang bereaksi langsung pada video utama.

- **Solusi**:
  1. **Modul `BuiltinVfx` (`src-tauri/src/processing/burner/builtin.rs`)**:
     - Mengimplementasikan 10 efek visual bawaan murni filter internal FFmpeg tanpa dependensi aset file:
       * **Screen Shake**: Guncangan rotasi sudut kamera 1.4 derajat pada frekuensi 45 rad/s (`rotate='sin(t*45)*0.025':ow=iw:oh=ih`) saat amarah/teriakan.
       * **White Flash**: Kilatan putih dramatis saat momen jumpscare/punchline (`eq=brightness='if(between(...),0.65,0.0)'`).
       * **Dramatic B&W**: Grayscale + vignette gelap saat menyerah / pasrah / mati (`hue=s=0,vignette=PI/4`).
       * **Deep-Fried**: Kontras 2.0x dan saturasi 3.0x saat momen kemarahan ekstrem / ear-rape scream (`eq=contrast=2.0:saturation=3.0`).
       * **Punch Zoom**: Snap zoom in 18% ke tengah kanvas saat momen bingung / canggung (`crop=w='...':h='...',scale=1080:1920`).
       * **Red Tint**: Nuansa merah pekat darah (`colorchannelmixer=rr=1.8:gg=0.4:bb=0.4`) saat amarah tinggi, bahaya, atau low HP.
       * **Negate**: Inversi warna negatif horor (`negate`) saat momen cursed, jumpscare menyeramkan, atau plot twist tak terduga.
       * **Focus Blur**: Gaussian blur dramatis (`gblur=sigma=12`) saat momen bengong, freeze otak, pusing, atau keheningan canggung.
       * **Sepia**: Nada hangat klasik sepia vintage (`colorchannelmixer=.393:.769:...`) untuk kilas balik sedih, refleksi kekalahan, atau kenangan.
       * **Rainbow Hue**: Rotasi siklus warna pelangi dinamis (`hue=H=8*PI*t`) saat momen kemenangan, selebrasi GG, atau tawa lepas renyah.
  2. **Proteksi Buffer Command Windows (Boolean Span Consolidation)**:
     - Menggabungkan seluruh rentang waktu aktif untuk tipe efek yang sama menjadi satu ekspresi boolean tunggal: `between(t, s1, e1) + between(t, s2, e2) + ...`.
     - Jumlah node filter yang disuntikkan ke FFmpeg **dijamin tidak pernah melebihi 11 node** bahkan jika ada puluhan kemunculan efek, dengan total panjang string command `< 800 karakter`, menghilangkan 100% risiko limit `CreateProcess` (32.767 karakter) di Windows.
  3. **Penjadwalan Cerdas di Arbiter (`arbiter.rs`)**:
     - Heuristik dan AI Arbiter otomatis memicu:
       * *Shock* → *WhiteFlash*, extreme shock (score >= 0.88) combo dengan *Negate*.
       * *Angry* → *ScreenShake*, kemarahan tinggi (score >= 0.80) combo dengan *RedTint*, dan amarah klimaks (score >= 0.88) combo dengan *DeepFried*.
       * *Confused* → *PunchZoom*, kebingungan tinggi (score >= 0.85) combo dengan *FocusBlur*.
       * *Sad / Surrender* → *DramaticBW*, kesedihan mendalam (score >= 0.85) combo dengan *Sepia*.
       * *Happy* → *RainbowHue*.
     - Durasi mikro (0.2s - 2.5s) dengan cooldown 3.0s antar efek sejenis dan batas maksimal 6 efek per klip.
  4. **Integrasi UI & Telemetri**:
     - Toggle baru `"use_builtin_fx"` di Settings (`AISection.vue`) dan Studio (`InspectorPanel.vue`).
     - MSI Afterburner Debug OSD HUD menampilkan telemetri kamera secara real-time (`VFX : ScreenShake [CAMERA FX]` / `sfx_vineboom + WhiteFlash [ACTIVE]`).

### 4.45. Perbaikan Sinkronisasi Render VFX Meme, FFmpeg Filter WhiteFlash, & Durasi Media Aktual

- **Problem**:
  1. Pada segmen render klip (misal `emotions_16.json`), OSD HUD menampilkan `VFX: the rock_sus [ACTIVE]` dan `VFX: flightreact_woah woah hey hey [ACTIVE]`, namun video overlay meme tidak muncul sama sekali di video hasil render.
  2. Efek `WhiteFlash` tidak terlihat (kecerahan video tidak berubah sama sekali).
  3. Efek kamera `ScreenShake` di detik ke-9 terasa tidak terasa / terlalu samar.
  4. Efek `the rock_sus` di OSD ditampilkan aktif hingga 37.5 detik, namun video aslinya berdurasi lebih pendek.

- **Penyebab Utama & Solusi**:
  1. **Desinkronisasi OSD vs Burner & Pengaturan `use_add_meme`**:
     - Di `config.json`, `"use_add_meme": false`. Di [`subtitle.rs`](file:///C:/cliptzy/src-tauri/src/orchestrator/clip/subtitle.rs), filter membuang seluruh `scheduled_effects` saat `use_add_meme == false` sehingga FFmpeg tidak menerima input meme sama sekali. Namun pembuatan teks OSD di [`ass_writer.rs`](file:///C:/cliptzy/src-tauri/src/transcription/ass_writer.rs) menerima daftar efek mentah sebelum difilter.
     - **Solusi**: Menyinkronkan variabel `effective_scheduled_effects` dan `effective_builtin_effects` ke OSD dan `VideoBurnerConfig`, mengaktifkan `"use_add_meme": true` di konfigurasi default, dan memperjelas label UI menjadi *"VFX Meme (Auto B-Roll)"*.
  2. **Evaluasi `eval=init` pada Filter `eq` FFmpeg**:
     - Filter `eq` pada FFmpeg secara default mengevaluasi ekspresi matematika satu kali di timestamp `t=0.0` (`eval=init`). Ekspresi `eq=brightness='if(between(t,...),0.65,0.0)'` menghasilkan `0.0` permanen karena pada `t=0.0` kondisi `between` bernilai salah, membuat kilatan putih 100% tidak tampak.
     - **Solusi**: Mengganti filter menjadi aktivasi linier timeline murni: `eq=brightness=0.85:enable='between(t,s,e)'`. Pengujian luminance (`signalstats`) membuktikan `YAVG` melonjak instan ke `255` (putih maksimal).
  3. **Durasi Aset Media Dinamis (`get_duration`)**:
     - Sebelumnya durasi setiap efek di-hardcode 3.5 detik di `arbiter.rs`. Namun file `the rock_sus.mp4` durasi aslinya hanya 2.02 detik, sehingga efek menghilang di detik ke-36.02 sementara HUD OSD terus menampilkan `[ACTIVE]` hingga detik ke-37.5.
     - **Solusi**: Menambahkan method [`VideoEffect::get_duration(&self)`](file:///C:/cliptzy/src-tauri/src/processing/effects.rs) yang memetakan durasi riil seluruh 38 aset media, dan menghitung `end_t` arbiter berdasarkan durasi aktual file.
  4. **Peningkatan Amplitudo `ScreenShake`**:
     - Menaikkan sudut getaran kamera dari `0.025` rad (~1.4°) menjadi `0.05` rad (~2.9° pada 50 rad/s) agar getaran terasa jelas di video Shorts vertikal.

### 4.46. Penanganan Error FFmpeg Exit Code 0xffffffef (EEXIST Overwrite Protection)

- **Problem**:
  - Saat merender ulang klip video yang sama tanpa menghapus folder `jobs/` sebelumnya, proses gagal tepat di akhir tahap stacking dengan pesan:
    `Command Error: FFmpeg { code: -1, message: "Process failed: Process execution failed: Process exited with status: exit code: 0xffffffef" }`
- **Root Cause**:
  - Kode exit `0xffffffef` merupakan representasi heksadesimal 32-bit dari `-17`, yaitu `-EEXIST` (POSIX `File exists`) dari FFmpeg `AVERROR(EEXIST)`.
  - Tahap pembuatan thumbnail ([`src-tauri/src/processing/thumbnail.rs`](file:///C:/cliptzy/src-tauri/src/processing/thumbnail.rs)) menggunakan `FFmpegBuilder` tanpa memanggil `.overwrite()`.
  - Ketika `thumbnail_16.jpg` sudah ada di disk dari proses render sebelumnya, FFmpeg menunggu konfirmasi interaktif `Overwrite? [y/N]` di stdin. Karena stdin tertutup/null, FFmpeg otomatis membatalkan eksekusi dengan pesan *"Not overwriting - exiting. Error opening output files: File exists"* dan melempar exit code `0xffffffef`.
- **Solusi**:
  1. Menambahkan pembersihan proaktif file lama (`if output_path.exists() { std::fs::remove_file(output_path); }`) dan pembuatan folder induk jika belum ada.
  2. Menyuntikkan method `.overwrite()` (flag `-y`) pada seluruh builder FFmpeg yang sebelumnya terlewat:
     - [`src-tauri/src/processing/thumbnail.rs`](file:///C:/cliptzy/src-tauri/src/processing/thumbnail.rs) (`generate_thumbnail`)
     - [`src-tauri/src/video/local.rs`](file:///C:/cliptzy/src-tauri/src/video/local.rs) (`cut_local_segment`)
     - [`src-tauri/src/processing/cropper/split_broll.rs`](file:///C:/cliptzy/src-tauri/src/processing/cropper/split_broll.rs) (`build_command`)

### 4.47. Perbaikan Build `bun tauri dev` — libclang, CMake, & ort-sys

- **Problem**: `bun tauri dev` gagal saat kompilasi backend dengan tiga error berurutan:
  1. `whisper-rs-sys v0.15.0`: `bindgen` panik *"Unable to find libclang"* karena `LIBCLANG_PATH` menunjuk ke `C:\Program Files\LLVM\bin` yang tidak ada (LLVM tidak terpasang).
  2. Setelah workaround env `WHISPER_DONT_GENERATE_BINDINGS`, `bindings.rs` bawaan memicu `E0080` (asersi ukuran `_IO_FILE` / `_G_fpos_t` CRT lama tidak cocok dengan toolchain MSVC terbaru).
  3. `ort-sys v2.0.0-rc.13`: panik di `copy_dylibs` karena Cargo 1.100 memakai layout `build/<crate>/<hash>/out`, sedangkan build script mengasumsikan layout lama sehingga menyalin DLL ke folder `build/examples` yang tidak ada. Selain itu CMake tidak terpasang sama sekali.
- **Solusi**:
  1. Memasang **LLVM** (memberikan `libclang.dll` di `LIBCLANG_PATH`) dan **CMake** via winget, lalu menambahkan keduanya ke user `PATH`. `bindgen` kini menghasilkan bindings yang sesuai toolchain.
  2. Upgrade `ort` dari `2.0.0-rc.13` → `2.0.0-rc.15` yang sudah memperbaiki `copy_dylibs` (memakai `vars::target_dir()` + pengecekan `out_dir.exists()`).
  3. Adaptasi API `ort` baru di [`src-tauri/src/ai/onnx.rs`](file:///C:/cliptzy/src-tauri/src/ai/onnx.rs): `Session::builder()` kini membutuhkan `&Environment`. Karena hanya satu environment yang diizinkan per proses, dibuat singleton `OnceLock<Result<Environment, String>>` (`ort::init().with_telemetry(false).build()`) yang dipakai bersama oleh jalur DirectML maupun fallback CPU.
- **Verifikasi**: `cargo check` bersih dan `bun tauri dev` berhasil membangun serta meluncurkan `cliptzy.exe` (log aplikasi muncul normal). Perbaikan ini tidak mengubah kontrak IPC frontend.

### 4.48. Audit & Pembaruan Dependensi Frontend/Backend

- **Frontend**: `bun update` + update mayor yang kompatibel. Semua package kini terkini, kecuali **TypeScript 7.0.2** yang sengaja ditunda karena `vue-tsc 3.4.1` belum secara resmi mendukung TS 7 (peer hanya `>=5.0.0`, belum teruji). Update mayor yang diterapkan: `@vueuse/core 14→15`, `unplugin-icons 23→24`; Tauri JS naik `2.11→2.13` selaras dengan Rust.
- **Backend**: `cargo update` memperbarui ~280 crate dalam rentang semver (termasuk `tauri 2.11.5→2.13.0`, plugin Tauri, `tokio`, `serde`, `zip`, `yt-dlp 2.11.0`). Update langsung tambahan: `reqwest 0.12→0.13`, `zip 2→9`, `dirs 6→7`, `optical-flow-lk 0.3→0.6` (adaptasi `TrackParams` dengan nilai identik: window 15, iterasi 30, eigen threshold default).
- **Sengaja tidak diupdate**: Tauri 3.x (alpha), `tokenizers 1.0.0-rc.5`, `rig-core 0.47.2` (17 error API breaking: client rename, `ToolDefinition.annotations`, tipe arguments — risiko mengubah perilaku provider AI), dan `sysinfo 0.40.5` (konstruktor kini `Result`, perlu refaktor `monitor.rs`).
- **Verifikasi**: `cargo check`, `bun run build` (vue-tsc + Vite), dan `bun tauri dev` semuanya sukses; aplikasi ter-launch dengan versi baru.

### 4.49. Workaround Regresi yt-dlp 2026.12.06 (`new_player_ytcfg`)

- **Problem**: Tombol "Test yt-dlp" gagal dengan `ERROR: cannot access local variable 'new_player_ytcfg' where it is not associated with a value`. Error ini muncul setelah installer mengunduh yt-dlp versi terbaru (2026.12.06).
- **Root Cause**: Bug upstream yt-dlp [#18196](https://github.com/yt-dlp/yt-dlp/pull/18196) (regresi dari rilis 2026.12.06). Pada `_extract_player_responses`, variabel `new_player_ytcfg` hanya diisi jika `client != webpage_client`, tetapi dipakai secara unconditional. Karena Cliptzy meminta `player-client=android,web,default` (memuat `web` = `webpage_client`), jalur tersebut selalu terkena `UnboundLocalError`. Patch sudah di-merge 6 Des 12:44 UTC, tetapi belum masuk rilis stabil.
- **Solusi**:
  1. Mengunci versi yt-dlp ke `2026.11.23` (rilis stabil terakhir sebelum regresi) via konstanta `YTDLP_PINNED_VERSION` di [`src-tauri/src/deps/manager.rs`](file:///C:/cliptzy/src-tauri/src/deps/manager.rs). Helper `pin_ytdlp_version()` menjalankan `yt-dlp --update-to stable@2026.11.23` setelah instalasi, dipanggil baik dari `install_dependencies` maupun `install_ytdlp`.
  2. Pesan error di [`src-tauri/src/commands/cookies.rs`](file:///C:/cliptzy/src-tauri/src/commands/cookies.rs) kini mendeteksi string `new_player_ytcfg` dan memberi instruksi untuk memperbarui yt-dlp lewat Settings → Dependensi Eksternal.
- **Verifikasi**: Binary lokal yang semula `2026.12.06` berhasil di-downgrade ke `2026.11.23`; perintah fetch uji dengan argumen project (`player-client=android,web,default`, `ejs:github`) kembali menghasilkan JSON metadata lengkap. `cargo check` bersih. Catatan: pin ini bersifat sementara dan perlu dihapus/setelah rilis stabil dengan fix #18196 tersedia.

### 4.50. Auto-Updater Tauri (Rilis & Pembaruan Aplikasi)

- **Konteks**: Mengadopsi mekanisme updater dari proyek `../mylpg`, dengan penyesuaian: artifact & `latest.json` dipublish ke repo sumber `cliptzy/cliptzy` (repo publik, bukan repo `*-dist` terpisah), **tanpa** login gate, dan pengecekan otomatis saat startup benar-benar dijalankan (myLpg hanya punya teks UI-nya).
- **Backend**:
  1. Dependensi `tauri-plugin-updater = "2"` (ter-resolve `2.14.1`), plugin didaftarkan di [`src-tauri/src/lib.rs`](file:///C:/cliptzy/src-tauri/src/lib.rs).
  2. Modul baru [`src-tauri/src/update.rs`](file:///C:/cliptzy/src-tauri/src/update.rs): `UpdateState` (serde camelCase) + `UpdateStateStore` (`Arc<Mutex<Option<...>>>`, wajib `Clone` untuk closure download).
  3. Command baru [`src-tauri/src/commands/update.rs`](file:///C:/cliptzy/src-tauri/src/commands/update.rs): `current_version`, `update_status`, `update_check`, `update_apply`. Progress `AtomicU64` → persentase; hasil `download_and_install` dicek eksplisit; `app.restart()` dipanggil setelah status `ready`.
  4. `AppState` mendapat field `update_state`; permission `updater:default` ditambahkan ke `capabilities/default.json`.
- **Config**: `bundle.createUpdaterArtifacts = "v1Compatible"`, target `nsis/app/dmg`, endpoint `https://github.com/cliptzy/cliptzy/releases/latest/download/latest.json`, `pubkey` dari keypair yang di-generate via `tauri signer generate`.
- **Frontend**: [`src/composables/useUpdater.ts`](file:///C:/cliptzy/src/composables/useUpdater.ts), komponen [`UpdateSection.vue`](file:///C:/cliptzy/src/components/settings/UpdateSection.vue) + tab baru di `SettingsView.vue`, dan `startAutoUpdateCheck()` dari `App.vue` (delay 1,5 dtk, cek maksimal sekali per 60 dtk). Status di-poll tiap 1,2 dtk saat download/install. Mengikuti `UI_DESIGN.md` (`rounded-none`, token daisyUI).
- **CI**: `.github/workflows/release.yml` ditulis ulang menjadi 4 job: `validate-updater-keys` (cocokkan minisign keynum sebelum build), `build-windows` (`--bundles nsis --features gpu-vulkan`), `build-macos` (`aarch64-apple-darwin`/Apple Silicon karena `ort-sys` tidak punya prebuilt x64 macOS, `--bundles app,dmg --features gpu-metal`), dan `updater-json` (gabung manifest, assert kedua platform, HEAD-check URL, upload `latest.json` dengan `--clobber`). Job build memakai `uploadUpdaterJson: false`.
- **Rilis**: tag `vX.Y.Z` memicu workflow. Versi di-bump manual di **4 file**: `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`.
- **Prasyarat operator**: GitHub Secrets `TAURI_SIGNING_PRIVATE_KEY` (wajib) dan opsional `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; `DOTENV` sudah dipakai workflow lama. Private key ada di `~/.tauri/cliptzy.key` **(jangan pernah di-commit)**.
- **Perbaikan saat uji rilis**: target macOS diubah ke `aarch64-apple-darwin` (`ort-sys` tidak punya prebuilt x64 macOS); `MACOSX_DEPLOYMENT_TARGET`/`CMAKE_OSX_DEPLOYMENT_TARGET` dinaikkan ke `14.0`; serta `rustflags = ["-Clink-arg=-fapple-link-rtlib"]` ditambahkan untuk vendor Apple agar simbol `___isPlatformVersionAtLeast` (CoreML/whisper Metal) tersedia saat link. `BUNDLE_DIR` macOS mengikuti `target-dir` kustom proyek (`../t/aarch64-apple-darwin/release/bundle`).
- **Verifikasi**: `cargo check`, `bun run build`, dan `bun tauri dev` sukses. Rilis uji `v0.1.5` (tag `v0.1.1`–`v0.1.4` sudah ditandai draft karena kegagalan build macOS) sukses: job validasi kunci ✅, Windows ✅, macOS arm64 ✅, `updater-json` ✅. Aset rilis: `.nsis.zip` + `.sig`, `.app.tar.gz` + `.sig`, `latest.json` dengan entri `windows-x86_64` dan `darwin-aarch64`. Endpoint `https://github.com/cliptzy/cliptzy/releases/latest/download/latest.json` dapat di-fetch publik.

### 4.51. Halaman Aset & Download SFX MyInstants

- **Problem**: Manajemen aset B-roll masih berada di halaman Settings; SFX/VFX tidak bisa dikelola, dan SFX harus diunduh satu per satu.
- **Solusi**:
  1. Halaman baru `/assets` (route + IconRail **Assets**) dengan 3 tab: **SFX**, **VFX**, **B-Roll**. Tab B-Roll di Settings dihapus; komponen lama `settings/BrollAssetsSection.vue` diganti `components/assets/BrollPanel.vue`.
  2. Modul baru [`src-tauri/src/assets/`](file:///C:/cliptzy/src-tauri/src/assets): `models`, `catalog`, `manager`, `myinstants`. Katalog efektif = file AppData `assets/video_effects.json` + `assets/sfx.json`, dengan fallback ke katalog bawaan `include_str!`. Config baru `sfx_dir` / `vfx_dir` (default `assets/sfx`, `assets/video_effects`); `broll_dir` tetap.
  3. Command baru [`src-tauri/src/commands/assets.rs`](file:///C:/cliptzy/src-tauri/src/commands/assets.rs): `list_assets`, `import_asset`, `delete_asset`, `set_asset_emotions`, `toggle_asset`, `search_myinstants`, `download_myinstants_sfx`, `open_assets_folder`, `read_asset_audio` (data URL untuk preview).
  4. **MyInstants**: primary `https://myinstants-api.page.gd/search`, fallback otomatis ke `https://myinstants.thakur.dev/api/search` karena primary (InfinityFree) sering membalas halaman anti-bot HTML. Download banyak SFX dengan konkurensi 3, streaming `.part` → rename atomik, skip duplikat, event `assets-download-progress`, atribusi MyInstants di UI.
  5. **Render**: SFX (MP3) tidak masuk jalur chromakey/overlay. [`burner/vfx.rs`](file:///C:/cliptzy/src-tauri/src/processing/burner/vfx.rs) mendapat `apply_sfx_audio()` (adelay), dan [`burner/mod.rs`](file:///C:/cliptzy/src-tauri/src/processing/burner/mod.rs) memisahkan efek video vs audio sebelum `amix`.
  6. **AI**: `EffectsManager` memakai katalog dinamis; arbiter punya fallback deskripsi untuk SFX user; prompt metadata tidak lagi hardcode nama efek. SFX baru **default nonaktif** — user harus menyalakan toggle agar ikut auto-selection.
- **Verifikasi**: `cargo check` & `bun run build` sukses. Endpoint fallback `myinstants.thakur.dev` teruji mengembalikan JSON `{page,data:[{id,name,url}]}` dan MP3 langsung (`audio/mpeg`) dapat diunduh.

### 4.52. Scraper MyInstants Native (Tanpa API Pihak Ketiga sebagai Primary)

- **Problem**: API `myinstants-api.page.gd` membalas anti-bot HTML; API `myinstants.thakur.dev` bekerja tetapi merupakan pihak ketiga. Keduanya menjadi single point of failure.
- **Analisis**: `robots.txt` MyInstants tidak melarang `/en/search/` maupun `/media/sounds/`. Halaman pencarian di-render server dengan blok `div.instant`, `a.instant-link` (judul + slug), dan `button.small-button[onclick="play('/media/sounds/...mp3', ...)"]`. Parameter pencarian yang benar adalah `name` (bukan `q`).
- **Solusi**:
  1. Dependency `scraper = "0.29"` untuk parsing HTML via CSS selector; `regex` hanya untuk menarik argumen pertama dari `play(...)`.
  2. [`src-tauri/src/assets/myinstants.rs`](file:///C:/cliptzy/src-tauri/src/assets/myinstants.rs): `scrape_search()` mengambil `https://www.myinstants.com/en/search/?name=<query>&page=<n>`; `parse_search_html()` (murni, unit-testable) mengekstrak `id`, `title`, `mp3`, `url` dan membuang duplikat; `duration` dikosongkan dan diisi `ffprobe` setelah unduh.
  3. Primary → fallback: scraper native dulu, lalu `myinstants.thakur.dev` hanya jika scraper gagal. Endpoint `page.gd` dibuang.
  4. Cache hasil pencarian 30 menit di `AppData/cache/myinstants/<sha256>.json` (atomik via `.part`), jeda 300 ms per halaman, konkurensi unduh tetap ≤3.
  5. Unit test fixture HTML ditambahkan (`cargo test --lib assets::myinstants`).
- **Verifikasi**: `cargo test --lib assets::myinstants` ✅ (1 test). `cargo check` ✅. Atribusi MyInstants di UI tetap dipertahankan.

### 4.53. Katalog VFX Tanpa Hardcoded + Sumber Klip Tanpa API Key

- **Problem**: 38 nama VFX di-hardcode di `video_effects.json` + `include_str!`, peta deskripsi ~39 nama dan array heuristik di `arbiter.rs`, serta contoh prompt. Tidak ada sumber unduhan VFX massal tanpa API key.
- **Sumber terpilih**: `https://reaction-meme-server-api.vercel.app` — REST publik tanpa key: `/search?query=&media_type=video&page=&per_page=`, field `name`, `tags`, `fileExt`, `url` (MP4 Cloudinary, teruji `200 video/mp4`). Tanpa API berbayar.
- **Solusi**:
  1. File `src-tauri/assets/video_effects.json` dan konstanta `EFFECTS_CATALOG`/`EFFECTS_CATALOG_JSON` dihapus. `catalog::load_vfx()` mengembalikan vektor kosong bila file AppData belum ada — instalasi baru mulai tanpa VFX.
  2. `VideoEffect` ditambah field `description`, `tags`; deskripsi arbiter sepenuhnya dari metadata katalog (`effect_description`). Peta `get_effect_semantic_description()` dihapus.
  3. Heuristik arbiter diganti `candidate_effects(&[VideoEffect], EmotionLabel, surrender)` yang memfilter katalog berdasarkan emosi/tag/deskripsi — bukan daftar nama literal. Prompt & contoh di `ai/prompts.rs` digeneric. Test arbiter ditulis ulang dengan fixture katalog.
  4. Modul baru [`src-tauri/src/assets/vfx_source.rs`](file:///C:/cliptzy/src-tauri/src/assets/vfx_source.rs): search + download massal (cache 30 menit, jeda 300 ms, konkurensi 3, `.part` → rename, event `vfx-download-progress`). Tag provider dipetakan ke emosi via [`assets/tags.rs`](file:///C:/cliptzy/src-tauri/src/assets/tags.rs).
  5. Command baru `search_vfx`, `download_vfx`, `update_vfx_metadata`. UI tab VFX mendapat pencarian, unduh multi-pilih, dan editor nama/key_color/emosi/deskripsi.
  6. Builtin 10 filter FFmpeg tetap di kode (algoritma, bukan aset).
- **Verifikasi**: `cargo test --lib` 17/17 ✅ (termasuk test `candidate_effects` berbasis metadata), `bun run build` ✅. Grep nama efek lama di `src-tauri` = 0 hasil.

### 4.54. Sentralisasi State ke SQLite

- **Problem**: State tersebar di `config.json`, `assets/*.json`, cache `myinstants`/`vfx`, `jobs/*/cache/*.json`, dan job history `tauri-plugin-store`. Sulit di-query dan bisa diedit di luar.
- **Solusi**:
  1. Dependency `rusqlite 0.43` (bundled). Modul baru [`src-tauri/src/db/mod.rs`](file:///C:/cliptzy/src-tauri/src/db/mod.rs) + `migrations.sql`: tabel `settings`, `assets`, `asset_emotions`, `jobs`, `cache_entries`, `download_queue`; WAL + `busy_timeout`.
  2. File media tetap di disk; DB menyimpan `file_path` + metadata.
  3. `AppConfig::load/save()` kini dari/ke DB dengan mirror memory `OnceLock<RwLock>`; `config.json` lama dimigrasi sekali dan disimpan sebagai `config.json.bak`.
  4. Katalog SFX/VFX di `assets/catalog.rs` baca/tulis tabel `assets` (termasuk helper `find_matching(kind, emotion, max_duration)` untuk on-demand SFX). File JSON lama hanya dibaca saat migrasi pertama (guard: hanya bila tabel kosong).
  5. `orchestrator/job_cache.rs`: `read_json_cache`/`write_json_cache` kini ke `cache_entries` dengan signature lama dipertahankan. Cache pencarian MyInstants/VFX juga ke DB.
  6. Job history pindah ke tabel `jobs`; frontend `useJobHistory.ts` kini memanggil command `list_job_history` (bukan plugin-store).
  7. Command admin [`commands/database.rs`](file:///C:/cliptzy/src-tauri/src/commands/database.rs): `database_info`, `list_tables`, `export_database` (VACUUM INTO), `import_database`, `vacuum_database`, `clear_cache`, `get_setting`/`set_setting`. UI tab **Database** di Settings.
- **Catatan**: Query async lewat `spawn_blocking`; `MutexGuard` tidak pernah ditahan lintas `.await`. File DB lokal: `cliptzy.sqlite3` (+ `-wal`/`-shm`), masuk `.gitignore`.
- **Verifikasi**: `cargo check` ✅, `cargo test --lib` 17/17 ✅, `bun run build` ✅. `bun tauri dev` sukses: `cliptzy.sqlite3` terbuat, migrasi terbukti (`config.json.bak` terbuat, tabel `settings=1`, `assets`, `cache_entries` terisi).

### 4.55. SFX On-Demand dari MyInstants Saat Clipping

- **Problem**: Momen singkat (mis. kaget 2 detik) tidak bisa memakai SFX lokal yang terlalu panjang (mis. 10 detik). Tidak ada mekanisme fetch SFX yang pas saat render.
- **Solusi**:
  1. Config AI baru `auto_fetch_sfx` (default `true`) dan `max_auto_sfx_per_clip` (default `3`) di `config/{models,defaults}.rs`, `stores/settings.ts`, dan toggle di `AISection.vue`.
  2. `VideoEffect` mendapat field `duration_sec` (dari DB/probe) + method `duration()`. Katalog memuatnya dari kolom `duration_sec`.
  3. [`assets/myinstants.rs`](file:///C:/cliptzy/src-tauri/src/assets/myinstants.rs): `fetch_sfx_for_emotion(emotion, max_duration)` — cari via scraper dengan keyword emosi generik, unduh kandidat (maks. 6 dicoba), `ffprobe` durasi nyata, simpan hanya yang `≤ jendela + 0.25s` sebagai aset **aktif**, catat ke `download_queue` (dedupe by id). Kandidat yang kepanjangan **tidak dihapus**: disimpan sebagai aset nonaktif agar bisa dipakai ulang (diaktifkan otomatis saat jendela berikutnya muat) atau diaktifkan manual di tab SFX.
  4. [`analysis/arbiter.rs`](file:///C:/cliptzy/src-tauri/src/analysis/arbiter.rs): `arbitrate(&mut self, ...)` memanggil `ensure_sfx_for_buckets()` sebelum arbitrase AI/heuristik — mengelompokkan run emosi dominan per bucket (jendela = panjang run), mengecek `catalog::find_matching()`, fetch bila kosong, lalu **reload** `EffectsManager`. Seluruh fase dibatasi timeout 15 detik dan batas unduhan per klip.
  5. `candidate_effects()` kini sadar-durasi: kandidat yang muat jendela segmen diurutkan lebih dulu (paling pas = durasi terbesar yang masih muat). Jalur AI membatasi `end_time` SFX ke ujung segmennya.
  6. Render: `apply_sfx_audio()` kini menyisipkan `atrim` sepanjang segmen sebelum `adelay`, sehingga SFX yang terpaksa lebih panjang tidak bocor ke audio berikutnya.
- **Verifikasi**: `cargo test --lib` 18/18 ✅ (termasuk test urutan durasi `candidate_effects_prefers_fitting_duration`), `bun run build` ✅. Uji manual GUI (klip nyata → SFX baru terunduh & terpakai) masih perlu dilakukan pengguna.

### 4.56. Peningkatan Logging: Rotasi, Panic Hook, Level Runtime

- **Konteks**: Logging file sudah ada (`tauri-plugin-log` → `logs/cliptzy.log`), tetapi level terkunci `Info` (debug terfilter), rotasi bawaan hanya ±40 KB × 1 file, dan panic tidak ter-log.
- **Solusi**:
  1. Rotasi diperbesar: `max_file_size(5_000_000)` + `RotationStrategy::KeepSome(5)`.
  2. Level runtime: static `LOG_LEVEL: AtomicU8` di `lib.rs`; builder memakai `.level(Trace)` + `.filter()` atomik agar perubahan berlaku tanpa restart. Command baru `get_log_level`/`set_log_level` di `commands/system.rs` (tersimpan di tabel `settings` key `log_level`, dibaca ulang saat startup).
  3. `install_panic_hook()`: panic ditulis via `log::error!` (`PANIC di file:line:col: payload` + backtrace) sekaligus `eprintln!` untuk terminal dev.
  4. UI: pemilih level (Error/Warning/Info/Debug/Trace) dan tombol **Buka Folder Log** di tab Settings → Database (`open_logs_folder`).
- **Verifikasi**: `cargo check` ✅, `bun run build` ✅.

### 4.57. Antrean Rendering (Render Queue) + Log Per Job

- **Problem**: Render sekuensial dari frontend, progres satu slot global tanpa job id, cancel token global yang saling menimpa, `taskkill` ffmpeg selevel OS, dan tidak ada log per job.
- **Solusi**:
  1. Skema v2: tabel `render_jobs` + `job_logs`; config baru `render_concurrency` (default 2).
  2. [`src-tauri/src/queue/mod.rs`](file:///C:/cliptzy/src-tauri/src/queue/mod.rs): `QueueManager` (semaphore + token per job). `enqueue_clip`/`enqueue_compilation` membuat baris job, menjalankan use case lama di task terpisah dengan forwarder progres dari broadcast channel; status akhir ditulis ke DB dan history per video tetap diupdate.
  3. `ProgressEvent` kini dapat di-stamp `job_id` oleh `emit_progress(handle, job_id, event)` yang sekaligus menulis progres + log ke DB (throttled). `PipelineContext.job_id` diteruskan ke fase clip, downloader, face tracker, dan burner.
  4. Cancel per job: `cancel_render_job` hanya membatalkan token job itu; jalur cancel crop membunuh hanya child FFmpeg miliknya via `try_wait` polling + `kill()` (tanpa `taskkill` global). `cancel_processing` kini membatalkan semua token antrean.
  5. Duplikat aktif `(video_id, segment_index)` ditolak saat enqueue. Perbaikan bug `mode` yang hilang di payload history.
  6. **Frontend**: tombol Mulai Rendering kini enqueue semua segmen terpilih lalu langsung membuka Library. Seksi **Antrean Render** di Library (`RenderQueue.vue` + store `queue.ts`) menampilkan progres, tombol Batal/Ulangi, dan dropdown log per job (dari `job_logs`, live-append dari event). `GlobalStatusBar` mengabaikan event ber-`job_id`.
- **Verifikasi**: `cargo test --lib` 18/18 ✅, `bun run build` ✅, `bun tauri dev` ✅ (DB terverifikasi `user_version=2`, tabel `render_jobs`/`job_logs` ada). Uji konkurensi 2 klip nyata masih perlu dilakukan pengguna di GUI.

### 4.58. Menu AI Processing Terperinci (SFX / VFX / B-Roll / FFmpeg Terpisah)

- **Problem**: Menu AI Processing hanya punya 3 opsi (Whisper AI, VFX Meme, Efek Kamera Visual) — SFX, VFX, B-roll, dan efek FFmpeg tercampur dalam satu toggle.
- **Solusi**:
  1. Config AI baru `use_sfx` dan `use_broll` (default `true`) di `config/{models,defaults}.rs` dan `stores/settings.ts`. Filter render di `clip/subtitle.rs` kini memisahkan efek audio (`use_sfx`) dari efek video (`use_add_meme`).
  2. Fase ensure SFX on-demand di arbiter kini digerbang oleh `use_sfx` (bukan `use_add_meme`).
  3. Toggle B-Roll men-gate strategi crop: mode Split B-Roll jatuh ke crop default bila `use_broll = false` (`clip/crop.rs`).
  4. **UI Inspector (Studio)**: kartu AI Processing dipecah menjadi grup berlabel — **Transkripsi** (Whisper AI), **Efek Suara (SFX)** (Efek Suara Otomatis, Unduh SFX Otomatis, Maks. Unduhan per Klip), **Efek Video (VFX)** (VFX Meme), **B-Roll** (Aset B-Roll + peringatan bila mode Split B-Roll tapi nonaktif), **Efek Kamera (FFmpeg)** (Efek Kamera Bawaan), **Analisis Emosi** (Visual, Audio Event, Voice Tone, Text Sentiment). Label Settings → AI & Automasi diselaraskan dan diberi toggle SFX/B-Roll yang sama.
- **Verifikasi**: `cargo test --lib` 18/18 ✅, `bun run build` ✅.

### 4.59. Inspektor Efek Per Job di Library

- **Problem**: Job ke-2 dari satu render tidak bersuara SFX, tetapi tidak ada cara melihat efek apa yang terjadwal per segmen (keputusan efek hanya tercatat di log global yang samar).
- **Solusi**:
  1. **Instrumentasi**: fase subtitle mencatat efek terpilih (`stage=effect`) dan yang dilewati (`stage=effect-skip`, termasuk toggle nonaktif) ke `job_logs` lewat `emit_progress` ber-`job_id`; file efek yang hilang saat burn juga tercatat dengan cara yang sama.
  2. **Command `get_job_effects`**: mengembalikan job + segmen emosi + daftar efek (SFX/VFX/builtin, termasuk kanal audio SFX via ffprobe) + diagnosis bahasa manusia, dari `render_jobs` + cache emosi SQLite.
  3. **Dialog Inspektor Efek** di Library (`RenderQueue.vue`): tombol **Efek** per baris membuka overlay berisi chips ringkasan, panel diagnosis, filter Semua/SFX/VFX/FX, mini timeline bar per emosi, tabel Waktu|Emosi|Skor|SFX|VFX|FX (dengan tombol preview SFX), dan **Salin Ringkasan**.
  4. **Perbaikan terkait**: `adelay` kini satu nilai delay (aman untuk MP3 mono); upsert katalog satu-baris (`catalog::upsert`/`set_enabled`) menggantikan load-modify-save pada jalur fetch on-demand (anti race antar-job konkuren).
- **Verifikasi**: `cargo test --lib` 18/18 ✅, `bun run build` ✅.

### 4.60. Perbaikan Hang Setelah Deteksi Wajah (Polling try_wait)

- **Problem**: Aplikasi stuck tanpa progres tepat setelah “Extracted face keyframes” + perintah crop FFmpeg ter-log. Penyebab: penggantian `select!`+`wait()` dengan polling `try_wait()` pada fase crop melewati pembacaan stderr oleh progress reader internal `FFmpegProcess::wait()`; pipe stderr FFmpeg penuh (±64 KB) lalu FFmpeg terblokir selamanya.
- **Solusi**: Kembalikan ke pola `wait()` di task terpisah (`tokio::spawn`) + `tokio::select!` biased terhadap cancel token. Saat dibatalkan: abort task dan bunuh hanya proses ffmpeg yang command line-nya memuat nama file output job ini (`kill_ffmpeg_for_output`, PowerShell Win32_Process di Windows / `pkill -f` di Unix) — tanpa `taskkill` global.
- **Catatan**: `FFmpegProcess` tidak mengekspos `id()`/PID dan `wait()` mengonsumsi `self`, sehingga pola task+scoped-kill ini adalah cara yang aman.
- **Verifikasi**: `cargo check` ✅.

### 4.61. Perbaikan Jalur Baca Cache SQLite — Text Analyzer, Snippet Arbiter, Debug ASS & MSI OSD

- **Problem**: Sejak migrasi SQLite (§4.54), `write_json_cache` hanya menulis ke `cache_entries` tanpa file fisik, tetapi empat konsumen lama masih membaca `std::fs::read_to_string(path)` / `path.exists()` pada path cache tersebut:
  1. `TextSentimentAnalyzer::analyze` ([`text.rs`](src-tauri/src/analysis/text.rs)) — selalu gagal `os error 3` untuk transkrip baru, sehingga `text: []` di semua `emotions_{idx}.json` dan skor fusion mentok di ±0,35 (tidak pernah mencapai ambang efek 0,60).
  2. `load_transcript_snippets` ([`arbiter.rs`](src-tauri/src/analysis/arbiter.rs)) — snippet transkrip selalu kosong, heuristik berbasis kata di arbiter buta.
  3. `try_generate_emotion_debug_ass` ([`ass_writer.rs`](src-tauri/src/transcription/ass_writer.rs)) — debug ASS tidak pernah ter-generate untuk job baru.
  4. `generate_msi_afterburner_osd` ([`ass_writer.rs`](src-tauri/src/transcription/ass_writer.rs)) — HUD OSD kehilangan metrik multimodal (`cache_entry = None`).
- **Solusi**: Keempatnya membaca dari SQLite terlebih dahulu via `read_json_cache` (path cache = kunci `cache_entries`), dengan fallback ke pembacaan file fisik untuk cache lama pre-SQLite. Di `text.rs` ditambah helper `load_transcript_segments` + `DbTranscriptEntry` (bentuk payload `SegmentTranscriptCacheEntry`), dan transkrip dimuat **sebelum** model ONNX agar gagal cepat. `fusion.rs` tetap menurunkan kegagalan analyzer menjadi `vec![]` (graceful degradation).
- **Catatan**: Cache emosi job lama yang sudah terlanjur tersimpan dengan `text: []` (mis. `Brtla3XZODw`) tetap dipakai ulang saat fingerprint sumber valid — perbaikan ini berlaku untuk analisis baru; hapus cache emosi (tab Database → clear cache) atau render dengan file sumber berubah untuk meregenerasi.
- **Verifikasi**: `cargo test --lib` 19/19 ✅ (test baru `test_deserialize_db_transcript_entry_shape`). Payload asli di DB terverifikasi cocok bentuknya (whisper `small`, 24 & 18 segmen transkrip).

### 4.62. Upgrade Seluruh Model ONNX (YuNet, emotion2vec+, ViT Multi-Dataset, Dasheng, Thymos)

- **Problem**: Kelima model analisis adalah pilihan lama yang terbukti tidak akurat di klip nyata (job `Brtla3XZODw`: skor fusion mentok 0,35, efek tidak pernah terjadwal). Pengguna menyetujui penggantian total tanpa benchmark manual.
- **Solusi** (per fase, commit terpisah; rencana di `ONNX_MODEL_UPGRADE_PLAN.md` — dihapus setelah selesai):
  1. **Versioning cache (P0)**: `EmotionCacheEntry.analysis_version` + `CURRENT_ANALYSIS_VERSION = 2`; `emotion.rs` hanya memakai ulang cache bila versi cocok — cache hasil model lama otomatis dianalisis ulang.
  2. **Face detector (P1)**: SeetaFace/rustface → **YuNet 2026may** (OpenCV Zoo, input dinamis, ~230 KB) via `OnnxModelManager` registry `face`; `face/detector.rs` ditulis ulang (pad32, decode `cls/obj/bbox/kps` stride 8/16/32, skor `sqrt(cls·obj)`, NMS) mengembalikan `DetectedFace` (+landmark); crate `rustface` dihapus dari `Cargo.toml`. Decode diverifikasi dengan onnxruntime Python pada foto selfie sungguhan (24 wajah, skor 0,88–0,94, landmark masuk akal).
  3. **Voice (P2)**: Wav2Vec2 SUPERB (4 kelas) → **emotion2vec+ base** (9 kelas). Backbone ONNX hanya mengeluarkan fitur per-frame → head linear diunduh sebagai sidecar registry `voice_head` (`emotion2vec_head.json`), mean-pool + matvec + softmax di Rust; mapping disgusted→Angry, fearful→Fear, surprised→Shock, other/unknown dilewati.
  4. **Visual (P3)**: ViT FER2013-only (71,55%) → **ViT multi-dataset** (`onnx-community/vit-face-emotion-recognition-ONNX`, EmoSet+FER2013+RAF-DB+RAVDESS). Urutan label berubah: 0 Anger, 1 Disgust, 2 Fear, 3 Happiness, **4 Neutral, 5 Sadness, 6 Surprise** (mean/std tetap 0,5 sesuai `preprocessor_config.json`); kalibrasi anti-false-angry dipertahankan dengan indeks neutral baru.
  5. **Audio (P4)**: AST + mel-spectrogram manual → **Dasheng-base AudioSet** (49,7 mAP). Checkpoint Zenodo (`dasheng_audioset_mAP497.pt`) dirakit dengan head resmi (LayerNorm→Linear 527→sigmoid) lalu diexport ke ONNX (PyTorch CPU + `onnxscript`; verifikasi numerik vs PyTorch maks ~4e-5; bobot external-data digabung jadi satu file 344.588.321 byte, sha256 `bcac2913…e6ab317`) dan di-host sebagai aset GitHub Release tag **`models-v1`** (`releases/download/models-v1/dasheng_audioset.onnx` — tag tidak memicu `release.yml` yang berpola `v*`). `audio.rs` kini memotong waveform 16 kHz per 1 detik (kode FFT/filterbank-mel manual dihapus; `rustfft` tetap dipakai `audio_fingerprint.rs`).
  6. **Text (P5)**: MiniLM tanaos (~180 MB) → **Thymos-26M int8** (~29 MB, 22 bahasa). Output multi-label 28 GoEmotions → grouping Ekman dengan threshold terkalibrasi per label dari `labels.json` upstream (disimpan sebagai konstanta); konteks chunking 96 token.
- **Catatan**: ID registry stabil (`visual/voice/audio/text/face` + sidecar `voice_head`/`text_tokenizer`) sehingga UI Models dinamis tidak berubah; file model lama di disk pengguna menjadi yatim. Semua URL model baru terverifikasi HTTP 200. Smoke GUI pertama (unduh model baru ±800 MB total lalu render) menjadi verifikasi lanjutan pengguna — jalur unduh memakai mekanisme `ensure_model_downloaded` yang sudah ada.
- **Verifikasi**: `cargo test --lib` 23/23 ✅, `cargo check` ✅ (frontend tidak berubah, tidak ada nama model lama yang tersisa di `src/`).

### 4.63. Invalidasi Cache Saat Ganti Model Whisper & Rotasi Pemakaian SFX/VFX

- **Problem 1**: Ganti model Whisper dari `small` ke `large-v3-turbo` berjalan normal dan transcript baru tersimpan, tetapi output klip tetap memakai subtitle/emosi lama. Akar: `subtitles_{idx}.ass`, `debug_boxes`, dan `debug_osd` tidak menyertakan model dalam nama file (cache file lama langsung dipakai di [`prepare_subtitles`](src-tauri/src/orchestrator/clip/subtitle.rs)), serta `emotions_{idx}.json` hanya divalidasi dari fingerprint + `analysis_version` ([`emotion.rs`](src-tauri/src/orchestrator/clip/emotion.rs)) — ganti model tidak membatalkannya.
- **Solusi 1**: Nama file ASS/OSD menyertakan token model Whisper; `EmotionCacheEntry` ditambah field `whisper_model` (`#[serde(default)]`, kompatibel cache lama) dan cache hanya dipakai bila modelnya sama dengan konfigurasi aktif; helper `prune_other_transcripts` ([`job_cache.rs`](src-tauri/src/orchestrator/job_cache.rs)) menghapus transcript model lain untuk segmen yang sama setelah transkripsi model aktif sukses. Tombol purge manual di Database tetap tersedia sebagai fallback.
- **Problem 2**: SFX selalu berputar pada aset yang sama — `ensure_sfx_for_buckets` hanya fetch bila `find_matching` kosong, dan `candidate_effects` mengurutkan deterministik oleh durasi sehingga kandidat teratas selalu sama untuk emosi/jendela yang mirip.
- **Solusi 2**: Skema v3 menambah tabel `asset_usage(asset_id, job_id, used_at)` (PK ganda, idempoten per job) + modul [`assets/usage.rs`](src-tauri/src/assets/usage.rs). `VideoEffect` mendapat `use_count`/`last_used_at` (diisi `catalog::load`/`find_matching` dengan statistik yang diambil **sebelum** `db::with` agar tidak nested-lock). `candidate_effects` mengutamakan durasi, lalu **use_count terkecil & last_used_at terlama** (rotasi). Fetch on-demand kini memicu saat tidak ada kandidat dengan `use_count <= 1`, bukan hanya saat katalog kosong; fallback tetap memakai kandidat terlama bila unduhan gagal. Pemakaian dicatat di `subtitle_phase` hanya untuk efek yang lolos filter toggle, keyed by `job_id`.
- **Catatan**: Statistik `use_count` dihitung dari jumlah job berbeda, sehingga render ulang job yang sama tidak menambah hitungan. Rotasi berlaku untuk SFX maupun VFX karena keduanya memakai `candidate_effects`.
- **Verifikasi**: `cargo test --lib` 24/24 ✅ (test baru `candidate_effects_rotates_least_used_first`), migrasi v3 terverifikasi membuat tabel `asset_usage`, `cargo check` ✅.

### 4.64. Penghapusan Supabase & Akses Langsung ke Dashboard

- **Konteks**: Pengguna tidak menginginkan akun/backup/sinkronisasi online. Rencana lengkap di `REMOVE_SUPABASE_PLAN.md` (dihapus setelah selesai). Profile system lokal sengaja ditunda ke fase terpisah.
- **Backend (commit terpisah)**: menghapus `supabase.rs`, folder `auth/` (OAuth listener port 54321), `commands/auth.rs`, `commands/sync.rs`, 10 command di `invoke_handler`, state `SupabaseClient`, `pub mod auth/supabase`, dan variant `CliptzyError::Supabase`. Dependency `dotenvy`/`sha2`/`url` dibuang (`base64`, `opener`, `rand` tetap dipakai modul lain); `build.rs` disederhanakan (tidak lagi menyuntik `SUPABASE_*` dari `.env`). Dua langkah decode `secrets.DOTENV` di `.github/workflows/release.yml` dihapus — signing key updater tidak berubah.
- **Frontend (commit terpisah)**: menghapus `LoginView.vue`, `BlankLayout.vue`, `stores/auth.ts`; router tanpa `/login`, tanpa `beforeEach`, tanpa `meta.requiresAuth`; `App.vue` langsung me-render `AppShell`; StatusBar kehilangan indikator akun; `ProfileSection.vue` kehilangan kartu Profil Sistem & Sinkronisasi Cloud (Backup/Restore/Logout) — kartu **Akun Sosial** (YouTube/TikTok/Instagram) tetap dipertahankan karena itu konfigurasi lokal.
- **Catatan**: File `cred/supabase_session.json` lama menjadi yatim dan tidak dibaca lagi (sengaja tidak dihapus otomatis; `cookies.txt` tetap aman). Tidak ada perubahan skema SQLite, tidak ada data lokal yang hilang. Scope OAuth `youtube.upload` ikut hilang — auto-upload belum diimplementasikan, dan kelak token akan disimpan lokal per profil. StatusBar kini menyisakan ruang kosong yang cocok untuk indikator profil.
- **Verifikasi**: `cargo check` ✅, `cargo test --lib` 24/24 ✅, `bun run build` ✅, grep `supabase|login_with_google|sync_config|requiresAuth|useAuthStore|BlankLayout` di `src/` dan `src-tauri/src/` = 0 hasil (kecuali helper internal `download_file_streaming`).

### 4.65. Penataan Ulang Settings — Kontrol Efektif di Tempat yang Tepat

- **Problem**: Settings mencampur urusan tidak sejenis dan banyak kontrol dead. Di AI & Automasi, grup "Fitur AI Analitik" berisi toggle efek render (VFX/kamera/SFX/B-Roll) dan pengaturan akuisisi unduhan SFX (`auto_fetch_sfx`, `max_auto_sfx_per_clip` — konsumennya `analysis/arbiter.rs`), padahal tempatnya di halaman Assets. Audit menemukan belasan field dead (0 pembaca backend): `use_highlight`, `use_generate_intro`, tab Auto Upload utuh (`uploaders/` masih stub kosong), `output_dir` yang diabaikan karena backend hardcode `app_data_dir()/output`, `min_score`/`max_clips`/`upload_interval`/`ui_locked`/`merge_clips`/`top_height`/`bottom_height`/`video_frame`/`tts_*`/`default_hashtags`/`compilation.use_tts`. Kartu Penyimpanan nyasar di Profil (tab Engine & Storage tidak berisi storage), Level Log nyasar di Database. Prekursornya: konkurensi ganda `max_workers` (dead) vs `render_concurrency` (startup-only) — disatukan di Engine dengan gate live-resize di `queue/mod.rs`.
- **Solusi**:
  1. **SFX**: master `use_sfx` + `auto_fetch_sfx` + `max_auto_sfx_per_clip` pindah ke Assets → SFX (`SfxPanel.vue`, gating meniru Inspector).
  2. **VFX/B-Roll**: `use_add_meme` → header `VfxPanel.vue` (di samping toggle builtin yang sudah ada), `use_broll` → `BrollPanel.vue`.
  3. **AISection**: grup analitik kini hanya 4 toggle emosi (visual/voice/audio/text); Test Agent di-collapse (default tertutup).
  4. **Dead dihapus total** (UI + field Rust/TS): daftar di atas + `Youtube/TikTok/InstagramConfig`, tab Auto Upload + `UploadSection.vue`, tombol TikTok "Hubungkan", TTS di Media/Compilation/Inspector. JSON lama di DB aman berkat `#[serde(default)]`.
  5. **Penyimpanan + Level Log** pindah ke EngineSection (tab Engine & Storage sesuai judul; Level Log jadi kartu Diagnostik & Log).
  6. **`output_dir` di-wire**: helper `paths::output_dir()` dipakai `orchestrator/clip/mod.rs` dan `commands/system.rs`; default diganti `clips` → `output` agar perilaku existing tidak berubah.
  7. **SubtitleSection**: model Whisper tidak lagi tergate `burn_subtitle` (tetap dipakai transkripsi/analisis teks); hanya style controls yang tergate.
- **Verifikasi**: `cargo check` ✅, `bun run build` ✅, grep field terhapus di `src/` + `src-tauri/src/` = 0 hasil fungsional. `cargo test --lib` masih terhalang mismatch CRT linker (`esaxx-rs` MT vs `whisper-rs-sys` MD) yang sudah ada sebelum perubahan ini.
