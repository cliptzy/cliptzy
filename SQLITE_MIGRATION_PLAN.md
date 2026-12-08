# Rencana: Sentralisasi State ke SQLite

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Keputusan pengguna: file media **tetap di disk** (DB menyimpan path), `config.json` **ikut pindah ke DB**, dan migrasi dilakukan **sekaligus** (settings + aset + cache + job history + queue).

---

## 1. Analisis kondisi saat ini

State Cliptzy tersebar di beberapa mekanisme:

| Jenis | Lokasi | Pemanggil utama |
|---|---|---|
| Config | `config.json` | `config::models::AppConfig::load()`, hampir semua command |
| Katalog SFX/VFX | `assets/sfx.json`, `assets/video_effects.json` | `assets/catalog.rs`, `assets/manager.rs` |
| Cache pencarian | `cache/myinstants/*.json`, `cache/vfx/*.json` | `assets/myinstants.rs`, `assets/vfx_source.rs` |
| Cache pipeline | `jobs/<id>/cache/emotions_*.json`, `transcript_*.json`, `fingerprint.bin` | `orchestrator/job_cache.rs`, `clip/*`, `compilation/*` |
| Job history | `tauri-plugin-store` (JSON) | `commands/video.rs::upsert_job_history` |
| Cache restreamer | `cache/restreamers/<id>/` | `orchestrator/restreamer_cache.rs` |
| Antrean unduh | belum ada | akan dipakai fitur SFX on-demand |

Masalahnya: format/manajemen berbeda-beda, tidak ada transaksi, sulit query (mis. "SFX dengan emosi shock dan durasi ≤2 detik"), dan file bisa diedit di luar aplikasi.

---

## 2. Keputusan desain

- **SQLite sebagai source of truth** untuk metadata, config, cache, job history, dan queue.
- **File media (MP3/MP4/WAV) tetap di disk**; DB menyimpan `file_path` + metadata. Alasan: FFmpeg butuh path nyata, DB tetap ringan, backup cepat.
- Semua perubahan hanya lewat **Tauri command aplikasi**. Tidak ada lagi edit JSON eksternal.
- Tetap sediakan **Export/Import/Vacuum/Viewer** di dalam aplikasi agar data tidak "terkunci" dan tetap bisa ditroubleshoot.

---

## 3. Dependency

- `rusqlite = { version = "0.43", features = ["bundled"] }` — tidak butuh SQLite sistem.
- `tokio-rusqlite = "0.10"` **atau** `std::thread::spawn_blocking` + `Arc<Mutex<Connection>>` untuk akses async tanpa mem-blok runtime.
- Opsional: `rusqlite_migration = "2.9"` untuk migrasi skema ter-versi (alternatif: `PRAGMA user_version` + SQL inline).

> Aturan penting: **`MutexGuard` tidak boleh dipegang lintas `.await`**. Semua query async dijalankan via `spawn_blocking`; yang sinkron memakai mirror memory (lihat §5).

---

## 4. Skema (SQLite)

```sql
-- Disetel saat startup
PRAGMA journal_mode = WAL;
PRAGMA busy_timeout = 5000;
PRAGMA foreign_keys = ON;
PRAGMA synchronous = NORMAL;

CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE assets (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,              -- sfx | vfx | broll
  name TEXT NOT NULL,
  file_path TEXT NOT NULL,
  key_color TEXT NOT NULL DEFAULT '0x00FF00',
  description TEXT NOT NULL DEFAULT '',
  tags_json TEXT NOT NULL DEFAULT '[]',
  source TEXT NOT NULL,            -- manual | myinstants | reaction-meme-server
  duration_sec REAL,
  size_bytes INTEGER,
  enabled INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX idx_assets_kind ON assets(kind);
CREATE INDEX idx_assets_duration ON assets(kind, duration_sec);

CREATE TABLE asset_emotions (
  asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
  emotion TEXT NOT NULL,
  PRIMARY KEY (asset_id, emotion)
);
CREATE INDEX idx_asset_emotions ON asset_emotions(emotion);

CREATE TABLE jobs (
  id TEXT PRIMARY KEY,
  video_id TEXT NOT NULL,
  mode TEXT NOT NULL,
  status TEXT NOT NULL,
  payload_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX idx_jobs_updated ON jobs(updated_at DESC);

CREATE TABLE cache_entries (
  cache_key TEXT PRIMARY KEY,
  kind TEXT NOT NULL,              -- emotion | transcript | myinstants_search | vfx_search | restreamer | fingerprint
  payload_json TEXT,
  payload_blob BLOB,
  fingerprint TEXT,
  created_at INTEGER NOT NULL,
  expires_at INTEGER
);
CREATE INDEX idx_cache_kind ON cache_entries(kind);

CREATE TABLE download_queue (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,              -- sfx | vfx
  source TEXT NOT NULL,
  query TEXT NOT NULL,
  status TEXT NOT NULL,            -- queued | downloading | done | failed
  progress REAL NOT NULL DEFAULT 0,
  payload_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX idx_queue_status ON download_queue(status);
```

`PRAGMA user_version` dipakai sebagai versi skema; migrasi dijalankan sekali saat startup.

---

## 5. Arsitektur akses

```
AppState
 ├── db: DbHandle { path, connection: Arc<Mutex<Connection>> }
 ├── config_cache: Arc<RwLock<AppConfig>>     (mirror memory)
 └── (catalog di-query dari DB via helper, atau mirror opsional)
```

- `AppConfig::load()` tetap **sinkron** untuk kompatibilitas ratusan call site, tapi membaca dari `config_cache` (memory), bukan file.
- `AppConfig::save()` menulis DB (transaction) lalu memperbarui mirror.
- Command async yang butuh query langsung memakai `db_query(...).await` → `spawn_blocking`.
- Helper lama `read_json_cache<T>(path)` / `write_json_cache<T>(path, value)` **dipertahankan signature-nya**, tapi internally menerjemahkan path → `cache_key` dan query `cache_entries`. Ini mengurangi churn di `clip/*` dan `compilation/*`.

---

## 6. Pemetaan migrasi (sekaligus)

| Data lama | Tujuan |
|---|---|
| `config.json` | `settings(key='app_config', value_json=...)`; backup `config.json.bak` |
| `assets/sfx.json` | `assets` + `asset_emotions` (kind=`sfx`) |
| `assets/video_effects.json` | `assets` + `asset_emotions` (kind=`vfx`) |
| `cache/myinstants/*.json` | `cache_entries(kind='myinstants_search')` |
| `cache/vfx/*.json` | `cache_entries(kind='vfx_search')` |
| `jobs/*/cache/emotions_*.json` | `cache_entries(kind='emotion', fingerprint=...)` |
| `jobs/*/cache/transcript_*.json` | `cache_entries(kind='transcript', fingerprint=...)` |
| `cache/restreamers/*/fingerprint.bin` | `cache_entries.payload_blob` (kind=`fingerprint`) |
| Job history dari `tauri-plugin-store` | `jobs` |
| (baru) | `download_queue` untuk SFX on-demand |

Migrasi dijalankan saat first launch versi baru: baca semua sumber lama yang ada, tulis dalam **satu transaction**, lalu tandai `user_version`. File lama tidak dihapus otomatis — direncanakan sebagai `.bak`.

---

## 7. Daftar perubahan kode

### Backend
1. `Cargo.toml`: tambah `rusqlite`, `tokio-rusqlite` (atau helper `spawn_blocking`), opsional `rusqlite_migration`.
2. **`src-tauri/src/db/mod.rs` (baru)**: `DbHandle`, `init()`, `migrate()`, `query/scalar/execute` helpers, `spawn_blocking` wrapper.
3. **`src-tauri/src/db/migrations.sql` (baru)**: DDL §4.
4. `config/models.rs`: `AppConfig::load/save` dari/ke DB + mirror memory; hapus baca/tulis `config.json` sebagai source of truth.
5. `assets/catalog.rs`, `assets/manager.rs`: CRUD ke tabel `assets`/`asset_emotions` (query `emotion + duration` untuk on-demand SFX).
6. `orchestrator/job_cache.rs`: `read_json_cache`/`write_json_cache` → `cache_entries`; `fingerprint` tetap dipakai sebagai `cache_key`.
7. `assets/myinstants.rs`, `assets/vfx_source.rs`: cache pencarian ke `cache_entries`.
8. `commands/video.rs`: `upsert_job_history` → tabel `jobs`; event `job-history-updated` tetap.
9. `lib.rs`: `.manage(db_handle)`, inisialisasi DB di `setup()` sebelum modul lain dipakai, command admin DB.
10. **`commands/database.rs` (baru)**: `export_database`, `import_database`, `vacuum_database`, `list_tables`, `clear_cache(kind)`, `get_setting`, `set_setting`.
11. `.gitignore`: `*.sqlite3`, `*.sqlite3-wal`, `*.sqlite3-shm`, `*.bak`.

### Frontend
12. Tab baru **Data** di `SettingsView.vue` (atau halaman `/settings` → section): tombol Export DB, Import DB, Vacuum, Clear Cache, viewer tabel read-only, dan info ukuran DB.
13. `src/composables/useDatabase.ts` untuk command di atas.
14. Tidak ada perubahan UI untuk Settings biasa (tetap pakai `settingsStore`).

### Dokumentasi
15. `AGENTS.md` work log §4.54, `README.md` bagian Database & Backup.

---

## 8. Tahapan implementasi

| # | Tugas | Kriteria |
|---|---|---|
| T1 | Dependency + modul `db/` + migrasi + WAL | `cargo check`; file `cliptzy.sqlite3` dibuat saat startup |
| T2 | Migrasi `config.json` → `settings` + mirror memory | App membuka dengan config lama tetap terbaca; `.bak` dibuat |
| T3 | Migrasi katalog SFX/VFX → `assets` + `asset_emotions` | UI Assets tetap berfungsi; query emosi/durasi jalan |
| T4 | Migrasi semua cache & job history | `read_json_cache` lama tidak lagi dipakai; pipeline render tetap lolos |
| T5 | `download_queue` + command admin DB | UI Data bisa export/import/vacuum/clear |
| T6 | Uji regresi penuh | `cargo test`, `bun run build`, `bun tauri dev`, render 1 klip |
| T7 | Dokumentasi | AGENTS/README diperbarui |

---

## 9. Risiko & mitigasi

| Risiko | Mitigasi |
|---|---|
| Deadlock `MutexGuard` lintas `.await` | Semua query async via `spawn_blocking`; guard dilepas sebelum await |
| Call site sync diblok DB | Mirror memory untuk config & katalog; query DB hanya saat startup/tulis |
| `SQLITE_BUSY` dua instance | WAL + `busy_timeout=5000` + retry terbatas |
| Migrasi gagal di tengah | Satu transaction + `.bak` + `user_version`; rollback otomatis |
| DB tidak human-readable | Viewer & Export/Import bawaan aplikasi |
| Cache lama tidak terhapus | `clear_cache` + opsi hapus `.bak` setelah verifikasi user |
| Ukuran DB membengkak | Media tetap di disk; `VACUUM` + TTL cache |

---

## 10. Verifikasi akhir
- `cargo test --lib` hijau (termasuk test helper cache DB).
- `bun run build` hijau.
- `bun tauri dev`: config terbaca, halaman Assets menampilkan SFX/VFX dari DB, job history muncul di Dashboard.
- Export → Import DB di aplikasi berhasil; render klip memakai SFX dari DB.
- Tidak ada file state baru selain `cliptzy.sqlite3` (dan file media di `assets/`).

---

## 11. Status saat ini
- ✅ Keputusan scope dikonfirmasi (media di disk, config ikut, semua sekaligus).
- ✅ Versi dependency dicek (`rusqlite 0.43`, `tokio-rusqlite 0.10`, `rusqlite_migration 2.9`).
- ✅ **Implementasi selesai** (T1–T7). Modul `db/`, migrasi config/katalog/cache/job history, command admin DB + tab Database di UI.
- ✅ `cargo check`, `cargo test --lib` 17/17, `bun run build` sukses; `bun tauri dev` membuktikan `cliptzy.sqlite3` dibuat dan `config.json.bak` terbuat. Detail di `AGENTS.md` §4.54.
