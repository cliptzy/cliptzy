# Tauri + Vue + TypeScript

This template should help get you started developing with Vue 3 and TypeScript in Vite. The template uses Vue 3 `<script setup>` SFCs, check out the [script setup docs](https://v3.vuejs.org/api/sfc-script-setup.html#sfc-script-setup) to learn more.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Vue - Official](https://marketplace.visualstudio.com/items?itemName=Vue.volar) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

## Update aplikasi

Cliptzy memakai TauriUpdater. Pengecekan berjalan otomatis saat aplikasi dibuka
(delay 1,5 detik) dan bisa dipicu manual lewat **Settings → Update Aplikasi → Cek Update**.
Pembaruan tidak memerlukan login dan tetap bisa dicek dalam mode offline.

Manifest rilis: `https://github.com/cliptzy/cliptzy/releases/latest/download/latest.json`.
Platform yang didukung updater: Windows x64 (NSIS) dan macOS arm64/Apple Silicon (app/dmg).

## Rilis baru

1. Pastikan GitHub Secrets berikut tersedia di repo `cliptzy/cliptzy`:
   - `TAURI_SIGNING_PRIVATE_KEY` — isi dari `~/.tauri/cliptzy.key` (jangan pernah di-commit).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — opsional; kosongkan jika key tanpa password.
   - `DOTENV` — konfigurasi lingkungan yang sudah dipakai workflow lama.
2. Bump versi di **empat** file: `package.json`, `src-tauri/tauri.conf.json`,
   `src-tauri/Cargo.toml`, dan entri paket `cliptzy` di `src-tauri/Cargo.lock`.
3. Commit, lalu buat tag dan push:
   ```bash
   git tag -a vX.Y.Z -m "Cliptzy vX.Y.Z"
   git push origin vX.Y.Z
   ```
4. Workflow `.github/workflows/release.yml` akan: memvalidasi pasangan kunci,
   membangun Windows + macOS, lalu menghasilkan dan meng-upload `latest.json`.
5. Verifikasi aset di halaman release: `*.nsis.zip` + `.sig`,
   `*.app.tar.gz` + `.sig`, dan `latest.json` dengan entri
   `windows-x86_64` serta `darwin-aarch64`.

Detail teknis ada di `AGENTS.md` §4.50.

## Manajemen aset

Halaman **Assets** (di sidebar) mengelola tiga jenis aset: SFX, VFX, dan B-Roll.
Tab B-Roll tidak lagi ada di Settings.

- **SFX**: cari suara dari MyInstants, pilih beberapa hasil, lalu unduh sekaligus.
  Saat clipping, sistem juga bisa mengunduh SFX baru secara otomatis bila tidak ada
  SFX lokal dengan emosi & durasi yang cocok (Settings → AI & Automasi → Unduh SFX Otomatis).
  Pencarian memakai scraper native ke situs MyInstants (tanpa API pihak ketiga),
  dengan fallback ke `myinstants.thakur.dev` hanya jika scraper gagal.
  Hasil pencarian di-cache 30 menit agar tidak membanjiri situs.
  Tag emosi ditebak dari kata kunci dan bisa diubah. SFX baru **default nonaktif**;
  aktifkan toggle agar ikut dipilih AI saat render.
- **VFX**: cari klip reaksi dari sumber komunitas tanpa API key, unduh beberapa sekaligus, lalu edit warna key/emosi/deskripsi per aset. Juga bisa import file sendiri. 10 filter kamera bawaan FFmpeg tetap tersedia terpisah.
- **B-Roll**: import/hapus video untuk mode Split B-roll.

Semua komunikasi dengan backend lewat Tauri `invoke` (`src/composables/useAssets.ts`).
Suara berasal dari MyInstants.com — kredit untuk MyInstants dan proyek API terkait.

## Database

Konfigurasi, katalog aset, cache, dan riwayat job tersimpan terpusat di SQLite
(`cliptzy.sqlite3` di folder data aplikasi) — file media (MP3/MP4) tetap di disk,
database hanya menyimpan path & metadata. Perubahan hanya lewat aplikasi;
tidak perlu (dan tidak lagi didukung) mengedit JSON secara manual.

Di Settings → **Database** tersedia export/import, vacuum, dan pembersihan cache.

## Antrean render

Tombol **Mulai Rendering** di Studio memasukkan semua segmen terpilih ke antrean
lalu langsung membuka Library. Hingga 2 klip bisa dirender bersamaan
(Settings → AI & Automasi → Konkurensi Rendering). Di halaman Library, seksi
**Antrean Render** menampilkan progres tiap job; buka dropdown-nya untuk melihat
log yang terisolasi per job.
Saat pertama kali berjalan, `config.json` lama dimigrasi otomatis dan disimpan
sebagai `config.json.bak`.
