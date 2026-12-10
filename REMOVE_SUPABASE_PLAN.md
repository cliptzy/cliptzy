# Rencana Penghapusan Supabase & Akses Langsung ke Dashboard

> **Status**: Menunggu persetujuan pengguna (2026-12-10). Dibuat lebih dulu sebagai dokumen
> rencana, mengikuti pola plan sebelumnya. **Profile system bukan bagian dari rencana ini** —
> akan dirancang dan dikerjakan terpisah setelah penghapusan Supabase selesai.
> Setelah selesai, dokumen ini dihapus dan hasilnya diringkas di `AGENTS.md`.

---

## 1. Tujuan & Ruang Lingkup

**Tujuan:**
- Menghapus **seluruh** fungsi Supabase dari aplikasi: autentikasi Google, backup/restore konfigurasi cloud, cloud storage, dan env var terkait.
- Aplikasi **langsung membuka Dashboard** saat diluncurkan — tanpa halaman login, tanpa guard auth, tanpa indikator "Offline/Connected".
- Semua data tetap tersimpan **lokal** di SQLite (`cliptzy.sqlite3`) dan file media di disk — tidak ada perubahan skema DB, tidak ada data yang dihapus.

**Non-goal (sengaja tidak dikerjakan sekarang):**
- Sistem profile ala Chrome (profile manager, direktori per profile, switch profile) — rencana terpisah.
- Auto-upload YouTube (modul `uploaders/` masih kosong). Scope OAuth `youtube.upload` ikut hilang bersama login; bila someday auto-upload dibangun, token akan disimpan lokal per profil, bukan via Supabase.

**Prinsip:** hapus kode, jangan sekadar menyembunyikan UI. Tidak ada command mati yang masih terdaftar, tidak ada dependency yang tidak terpakai.

---

## 2. Inventaris Jejak Supabase (hasil audit)

### Backend Rust
| Lokasi | Isi | Aksi |
|---|---|---|
| `src-tauri/src/supabase.rs` | Seluruh `SupabaseClient` (OAuth PKCE, session JSON, sync config, upload/download storage) | Hapus file |
| `src-tauri/src/auth/{mod.rs,oauth_server.rs}` | TCP listener port 54321 + builder URL OAuth Google | Hapus folder `auth/` |
| `src-tauri/src/commands/auth.rs` | `login_with_google`, `logout`, `get_user_id`, `get_user_info`, `is_supabase_available` | Hapus file |
| `src-tauri/src/commands/sync.rs` | `sync_config_up`, `sync_config_down`, `upload_file`, `download_file` | Hapus file |
| `src-tauri/src/lib.rs` | `pub mod auth; pub mod supabase;`, `.manage(Arc::new(SupabaseClient::new()…))`, dan 10 command di `invoke_handler` | Hapus entri |
| `src-tauri/src/error.rs` | variant `CliptzyError::Supabase(String)` | Hapus variant (pastikan tak ada pemakai lain) |
| `src-tauri/Cargo.toml` | `dotenvy`, `sha2`, `url` — **hanya** dipakai Supabase/OAuth | Hapus. **Tetap pertahankan** `base64` (commands/assets.rs, config.rs), `opener` (commands/system.rs), `rand` (pemilihan efek) |
| `.env` / `DOTENV` CI | Kini tidak ada yang membaca env; release workflow masih punya langkah decode `secrets.DOTENV` | Hapus 2 langkah decode `.env` di `.github/workflows/release.yml` (job Windows & macOS). Secret `TAURI_SIGNING_PRIVATE_KEY` tidak berubah |
| `AppData/cred/supabase_session.json` | Sesi lama | Tidak dihapus otomatis (file yatim, tidak dibaca lagi); bisa dihapus manual |

### Frontend Vue
| Lokasi | Isi | Aksi |
|---|---|---|
| `src/views/LoginView.vue` | Halaman login + tombol offline | Hapus file |
| `src/stores/auth.ts` | Pinia auth store (`invoke login/logout/get_user_info`) | Hapus file |
| `src/router/index.ts` | Route `/login`, `beforeEach` guard, `meta.requiresAuth` di semua halaman | Hapus route & guard; hapus semua `meta` (semua halaman bebas) |
| `src/App.vue` | `computed layout` memilih `BlankLayout` bila `route.name === 'login'` | Selalu pakai `AppShell`; hapus import `BlankLayout` & `useRoute` bila tak dipakai |
| `src/components/StatusBar.vue` | Indikator hijau/merah "Logged in as …" / "Offline" | Hapus blok auth status (sisakan processing status & metrics) |
| `src/components/settings/ProfileSection.vue` | Kartu "Profil Sistem" (avatar/email/Logout), kartu "Sinkronisasi Cloud" (Backup/Restore), `handleLogout`, `backupConfig`, `restoreConfig`, `router.push("/login")` | Hapus kartu & handler terkait. **Pertahankan** kartu "Akun Sosial" (YouTube/TikTok/Instagram) — itu konfigurasi lokal, bukan Supabase. Bersihkan import `IconCloud`, `IconUploadCloud`, `IconDownloadCloud`, `useAuthStore`, `router` bila tak dipakai |
| `src/layouts/BlankLayout.vue` | Hanya dipakai LoginView | Hapus file |

### Dokumentasi
- `AGENTS.md` §4.27/§4.28 adalah **catatan sejarah** — tidak dihapus. Tambah §4.64 berisi penghapusan ini.

---

## 3. Fase Implementasi

### P0 — Backend: matikan & hapus Supabase
1. Hapus `pub mod auth;`, `pub mod supabase;` dari [`lib.rs`](src-tauri/src/lib.rs); hapus `.manage(Arc::new(SupabaseClient::new()...))`.
2. Hapus dari `invoke_handler`: `commands::auth::*`, `commands::sync::*` (10 command). Tidak ada pengganti command — frontend tidak lagi memanggilnya.
3. Hapus file/folder: `supabase.rs`, `auth/`, `commands/auth.rs`, `commands/sync.rs`.
4. Hapus variant `Supabase` di `error.rs`; jalankan grep untuk memastikan tidak ada referensi tersisa (`CliptzyError::Supabase` hanya dipakai di file yang dihapus).
5. Bersihkan `Cargo.toml`: `dotenvy`, `sha2`, `url`. Jalankan `cargo check` untuk membuktikan tidak ada pemakai lain.
6. `.github/workflows/release.yml`: hapus langkah `echo ${{ secrets.DOTENV }} | base64 --decode > .env` pada kedua job build.
7. Commit terpisah: `chore(backend): remove Supabase client, auth/sync commands and env deps`.

### P1 — Frontend: login screen hilang, langsung Dashboard
1. Hapus `LoginView.vue`, `BlankLayout.vue`, `stores/auth.ts`.
2. `router/index.ts`: hapus import & route `/login`; hapus `beforeEach` guard; hapus `meta: { requiresAuth: true }` dari 6 route. Router tetap `createWebHistory` seperti sekarang.
3. `App.vue`: hapus `useRoute`, computed `layout`, dan `<component :is="layout">` → langsung `<AppShell />`; hapus import `BlankLayout`.
4. `StatusBar.vue`: hapus blok indikator auth + `useAuthStore`.
5. `ProfileSection.vue`: hapus dua kartu & tiga handler di atas; rapikan import. Pastikan tombol "Akun Sosial" dan cookie YouTube tetap berfungsi.
6. `main.ts`: cek tidak ada inisialisasi auth store / `checkAuthStatus()` yang tersisa.
7. Commit terpisah: `feat(ui): open Dashboard directly, remove login/auth UI`.

### P2 — Verifikasi & dokumentasi
1. `cargo check`, `cargo test --lib` (target tetap 24/24), `bun run build`.
2. `bun tauri dev`: splash → **Dashboard langsung**, tidak ada redirect/login; konsol log tidak ada warning "Supabase tidak tersedia"; Settings → Profile tidak ada tombol Backup/Restore/Logout; StatusBar tidak ada status akun.
3. Uji regresi ringan: ubah satu pengaturan → tersimpan (`save_config_file` → SQLite); jalankan purge di Database; render satu segmen pendek → tetap jalan.
4. Grep final: `supabase|login_with_google|sync_config|requiresAuth|useAuthStore` di `src/` dan `src-tauri/src/` harus **nol hasil** (kecuali catatan sejarah di `AGENTS.md`).
5. Tulis `AGENTS.md` §4.64; hapus `REMOVE_SUPABASE_PLAN.md`; commit `docs: remove Supabase, log §4.64`.

---

## 4. Risiko & Mitigasi

| Risiko | Mitigasi |
|---|---|
| Ada command auth yang dipanggil komponen tak terduga | Grep seluruh `invoke(` sebelum hapus (sudah diaudit: hanya `auth.ts` + `ProfileSection.vue`) |
| Dependency `base64`/`opener`/`rand` ikut terhapus | Audit pemakai lain sudah dilakukan; hanya hapus `dotenvy`, `sha2`, `url` |
| Session file lama `supabase_session.json` bikin bingung pengguna | Dokumentasikan sebagai file yatim; tidak dihapus otomatis agar tidak merusak data lain di folder `cred/` (cookies.txt tetap dipakai) |
| Release CI gagal karena `.env` tidak lagi dibuat | Langkah decode `.env` dihapus bersamaan; pastikan tidak ada langkah lain yang meng-referensi file itu |
| Router `beforeEach` dihapus tapi ada navigasi ke `/login` dari komponen lain | Grep final di P2; `router.push("/login")` hanya ada di `handleLogout` yang ikut dihapus |

---

## 5. Dampak ke Rencana Profile (nanti)

Penghapusan ini **mempersiapkan** profile system tanpa mengerinnya:
- Tidak ada lagi konsep "akun" yang bertabrakan dengan "profile lokal".
- Semua state sudah lokal di SQLite → tinggal soal memisahkan file DB per profile.
- `StatusBar` sudah kosong di bagian kiri → tempat yang baik untuk indikator nama profile nanti.
- Halaman Settings kehilangan dua kartu → slot kosong untuk kartu "Profile" nanti.

---

## 6. Estimasi

P0 ≈ 30 menit · P1 ≈ 45 menit · P2 ≈ 30 menit. Total 3 commit. Tidak ada perubahan skema DB, tidak ada migrasi data.
