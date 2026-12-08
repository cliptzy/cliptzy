# Rencana: Antrean Rendering (Queue) + Halaman Library sebagai Download Manager

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Keinginan pengguna:
> 1. Tombol **Mulai Rendering** tidak memunculkan dialog/progress; langsung pindah ke halaman Library.
> 2. Library menampilkan **antrian + item yang berjalan**, progres %, dan log yang hanya muncul saat dropdown dibuka.
> 3. Log **terisolasi antar job**, tidak bercampur.
> 4. Semakin mirip download manager; mendukung **2 konkurensi** (dan seterusnya).

---

## 1. Analisis kondisi saat ini

### Frontend
- `TimelinePanel.vue`: tombol render meng-`await` tiap segmen satu per satu (`clip_video` dalam loop `for…of`), tombol nonaktif selama proses (`isRendering` lokal). Sekali segmen gagal, segmen sisanya batal semua.
- Tidak ada dialog modal — progres tampil sebagai kartu melayang tunggal `GlobalStatusBar.vue` dari event `clip-progress` (payload `{stage,label,current,total,detail}`, **tanpa job id**). Store `app.ts` hanya satu slot: event job lain menimpa, dan job yang selesai 100% menyembunyikan bar meski job lain masih jalan.
- `LibraryView.vue` saat ini hanya grid riwayat (`jobs` per `video_id` dari SQLite via `list_job_history`), klik → resume ke Studio.

### Backend
- `clip_video` / `execute_compilation`: **tidak ada antrean/semaphore** — command async Tauri memang bisa paralel, tapi tidak ada pengatur.
- **Satu slot cancel token global** di `AppState` — job kedua menimpa token job pertama; tombol BATAL memanggil `cancel_processing` yang juga menjalankan `taskkill ffmpeg.exe/yt-dlp.exe` **selevel OS** (membunuh semua proses ffmpeg/yt-dlp, termasuk milik job lain).
- Broadcast `progress_tx` untuk pipeline **dibuang receiver-nya** — progres modul analisis hilang; yang sampai ke UI hanya `emit_progress()` langsung dari fase clip.
- `jobs/{video_id}/` berisi file per `segment_index` (`source_{idx}.mp4`, `subbed_{idx}.mp4`, dst). Dua render **video sama + segmen sama** bersamaan = tabrakan total. Output akhir `output/{judul}_{idx}.mp4` tanpa video_id/run id.
- Log: satu file global `logs/cliptzy.log`; **tidak ada log per job.**
- Bug terkait: `mode` tidak disimpan di `payload_json` sehingga resume di Library saat ini no-op, dan upsert status me-reset `mode` kompilasi menjadi `clipper`.

---

## 2. Keputusan desain

| Aspek | Keputusan |
|---|---|
| Model | **Render queue di backend** (bukan frontend): enqueue → worker dengan semaphore |
| Konkurensi | Config `render_concurrency`, default **2** |
| Progress | Event `clip-progress` diberi **`job_id`**; Library mengonsumsi per job, GlobalStatusBar mengabaikan event ber-job_id |
| Log per job | Stream event progres per job disimpan ke tabel `job_logs` (SQLite) + filter prefix `job_id` di log global |
| Job history lama | Tetap untuk grid Library (per video); antrean adalah tabel baru `render_jobs` per run/segmen |
| Cancel | Per job (token sendiri); **hapus `taskkill` global** dari jalur cancel job — bunuh hanya child PID milik job |
| Duplikasi aktif | `(video_id, segment_index)` yang masih queued/running ditolak enqueue |

---

## 3. Skema database baru (migrasi v2)

```sql
CREATE TABLE IF NOT EXISTS render_jobs (
  id TEXT PRIMARY KEY,                    -- uuid per segmen/run
  kind TEXT NOT NULL,                     -- clip | compilation
  video_id TEXT NOT NULL,
  segment_index INTEGER,
  title TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL,                   -- queued | running | done | failed | cancelled
  progress REAL NOT NULL DEFAULT 0,       -- 0..100
  stage TEXT NOT NULL DEFAULT '',
  label TEXT NOT NULL DEFAULT '',
  payload_json TEXT NOT NULL DEFAULT '{}',
  output_path TEXT,
  error TEXT,
  created_at INTEGER NOT NULL,
  started_at INTEGER,
  finished_at INTEGER,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_render_jobs_status ON render_jobs(status, created_at);

CREATE TABLE IF NOT EXISTS job_logs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id TEXT NOT NULL REFERENCES render_jobs(id) ON DELETE CASCADE,
  ts INTEGER NOT NULL,
  stage TEXT NOT NULL DEFAULT '',
  level TEXT NOT NULL DEFAULT 'info',
  message TEXT NOT NULL,
  detail TEXT
);
CREATE INDEX IF NOT EXISTS idx_job_logs ON job_logs(job_id, id);
```

`migrations.sql` bersifat idempotent (`IF NOT EXISTS`); naikkan `PRAGMA user_version` ke 2 dengan menjalankan batch yang sama.

---

## 4. Backend

### 4.1 Queue manager (`src-tauri/src/queue/mod.rs` baru)
- `QueueManager` di `AppState`: `Semaphore` (dari config `render_concurrency`), `Mutex<HashMap<String, CancellationToken>>` per job.
- `enqueue(payloads)`: validasi duplikat aktif `(video_id, segment_index)` → buat baris `render_jobs` `queued` → spawn task per job:
  1. acquire semaphore,
  2. set `running`, buat `PipelineContext` dengan `job_id` + token sendiri,
  3. subscribe `progress_rx` dan **forward**: update DB `progress/stage/label`, tulis baris `job_logs`, emit `clip-progress` bertag `job_id`,
  4. jalankan use case lama (`ClipVideoUseCase` / kompilasi),
  5. update status akhir (`done` + `output_path` | `failed` + `error` | `cancelled`), lepas semaphore, hapus token.
- `cancel_job(id)`: cancel token job itu saja. Audit jalur cancel di `crop.rs`/downloader: ganti `taskkill` global dengan membunuh **PID child** yang di-spawn job tersebut (simpan `Child` handle/PID di context saat spawn ffmpeg/yt-dlp).

### 4.2 Progress bertag job
- `ProgressEvent` + field `job_id: Option<String>` (serde default — kompatibel event lama).
- `PipelineContext.job_id: Option<String>`; helper `ctx.emit_progress(&event)` yang men-stamp `job_id`.
- Fase clip/kompilasi memakai helper tersebut; downloader & face tracker menerima `job_id` sebagai parameter tambahan (mereka sudah menerima handle/token).
- Forwarder per job (4.1) juga menerima event analisis yang sebelumnya terbuang dari broadcast channel.

### 4.3 Command baru (`src-tauri/src/commands/queue.rs`)
| Command | Fungsi |
|---|---|
| `enqueue_clips(payloads: Vec<ClipPayload>) -> Vec<String>` | Buat job queued, return job ids |
| `enqueue_compilation(payload) -> String` | Satu job kompilasi |
| `list_render_jobs(status?) -> Vec<RenderJob>` | Untuk Library (queued+running dulu) |
| `get_job_log(job_id, from_seq?) -> Vec<JobLog>` | Isi dropdown log |
| `cancel_render_job(job_id)` | Cancel per job |
| `retry_render_job(job_id)` | Enqueue ulang dari payload tersimpan |
| `clear_finished_jobs()` | Bersihkan done/failed/cancelled |

`clip_video`/`execute_compilation` lama dipertahankan sebagai wrapper tipis (enqueue + tunggu selesai) agar pemanggil lain tidak rusak.

### 4.4 Perbaikan terkait
- `upsert_job_history`: simpan `mode` juga ke `payload_json`.
- Output akhir: bila tabrakan nama terdeteksi saat enqueue, tambahkan suffix job pendek.
- Log global: prefix `[job:<shortid>]` pada log tahap clip/kompilasi (lewat helper emit/log di context).

### 4.5 Config
- `AppConfig.render_concurrency: u32` (default 2) — `models.rs`, `defaults.rs`, `settings.ts`, input angka di EngineSection/Database.

---

## 5. Frontend

### 5.1 Alur baru tombol render
`TimelinePanel.handleRender`:
- Clipper: susun `payloads[]` dari segmen terpilih → `invoke('enqueue_clips')` → langsung `router.push('/library')`. Tidak ada lagi loop `await` per segmen dan tombol selesai langsung bisa dipakai lagi.
- Kompilasi: `invoke('enqueue_compilation')` → redirect Library.
- Toast: “N segmen masuk antrean”.

### 5.2 Store antrean (`src/stores/queue.ts` baru)
- State: `jobs: RenderJob[]` (dari `list_render_jobs`), `logs: Record<jobId, JobLog[]>`.
- Listen `clip-progress`: abaikan event tanpa `job_id` (milik GlobalStatusBar lama); untuk event ber-`job_id`, update job terkait secara in-place (progress/stage/label/status dari payload).
- Actions: `loadJobs()`, `toggleLog(jobId)` (fetch `get_job_log` saat pertama dibuka, lalu append dari event), `cancelJob`, `retryJob`, `clearFinished`.

### 5.3 Library sebagai download manager
`LibraryView.vue` ditambah seksi **Antrean Render** di atas grid riwayat:
- Baris per job: thumbnail/judul + segmen, badge status, `CProgress` %, label tahap, tombol Batal (running) / Ulangi (failed), chevron dropdown.
- Dropdown membuka panel log monospace (scroll otomatis ke bawah, auto-append saat terbuka, tombol Salin).
- Grup urutan: Berjalan → Antrean → Selesai/Gagal terbaru.
- Grid riwayat lama tetap di bawah (klik → resume Studio, seperti sekarang).

### 5.4 GlobalStatusBar
- Abaikan event `clip-progress` yang memiliki `job_id` (sudah ditangani Library).
- Selama transisi, event analisis non-job tetap tampil seperti sekarang.

### 5.5 Patuh UI_DESIGN
- `rounded-none`, token daisyUI semantik, primitif global (`CButton`, `CProgress`, `CToggle`), tanpa animasi scale.

---

## 6. Tahapan

| # | Tugas | Kriteria |
|---|---|---|
| T1 | Skema v2 (`render_jobs`, `job_logs`) + config `render_concurrency` | `cargo check`; tabel terbuat |
| T2 | `ProgressEvent.job_id` + `PipelineContext.job_id` + plumbing emit (clip, downloader, tracker) | Event berisi job id |
| T3 | `QueueManager` + command enqueue/cancel/retry/list/log + forwarder progres→DB | 2 job jalan paralel, cancel per job tidak membunuh yang lain |
| T4 | Frontend: enqueue dari TimelinePanel + redirect, store queue, UI antrean + log dropdown di Library | `bun run build`; alur klik → Library |
| T5 | Validasi duplikat aktif, perbaikan `mode` di payload history, suffix anti-tabrakan output | Test + cek manual |
| T6 | Verifikasi | `cargo test --lib`, `bun run build`, `bun tauri dev`: enqueue 3 segmen → 2 jalan, 1 antre; log terisolasi per job |

---

## 7. Risiko & mitigasi

| Risiko | Mitigasi |
|---|---|
| Tabrakan file segmen yang sama | Tolak enqueue duplikat aktif `(video_id, segment_index)` |
| Dua video judul sama tabrakan output | Suffix job pendek saat terdeteksi tabrakan |
| CPU/RAM jebol di konkurensi tinggi | Semaphore dari config (default 2); decrement saat done/failed/cancel |
| Cancel menyisakan ffmpeg yatim | Bunuh PID child per job; audit semua spawn di jalur clip |
| Event progres lama tanpa job_id | Field opsional + serde default; GlobalStatusBar tetap jalan |
| Log DB membengkak | `job_logs` per job kecil (baris event); bersihkan bersama `clear_finished_jobs` |
| `cancel_processing` lama | Dipertahankan sebagai “batalkan semua” untuk kompatibilitas, tanpa taskkill global |

---

## 8. Kriteria selesai
- Klik Mulai Rendering → langsung di Library, tanpa dialog.
- Bisa menjalankan ≥2 clipping bersamaan; yang ketiga menunggu selesai satu.
- Tiap baris antrean menampilkan % + tahap; log hanya muncul saat dropdown dibuka dan isinya murni milik job tersebut.
- Batal per job tidak mengganggu job lain; retry bekerja.
- `cargo test --lib` + `bun run build` hijau.

---

## 9. Status saat ini
- ✅ Analisis alur render, progress, cancel, dan Library selesai.
- ✅ **Implementasi selesai** (T1–T5). Queue backend + progres ber-tag job + log per job + UI antrean di Library.
- ✅ `cargo test --lib` 18/18, `bun run build` sukses, `bun tauri dev` membuktikan skema DB v2. ⚠️ Uji konkurensi 2 klip nyata di GUI masih perlu dilakukan pengguna. Detail di `AGENTS.md` §4.57.
