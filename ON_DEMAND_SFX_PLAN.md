# Rencana: SFX On-Demand dari MyInstants Saat Clipping

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Skenario: segmen kaget 2 detik, tetapi SFX lokal yang cocok hanya yang berdurasi 10 detik.
> Sistem harus men-fetch SFX baru yang durasinya pas, lalu memakainya.

---

## 1. Kenapa sekarang lebih mudah

Fondasi yang dibutuhkan sudah ada sejak migrasi SQLite:

| Fondasi | Lokasi | Kegunaan untuk on-demand |
|---|---|---|
| `catalog::find_matching(kind, emotion, max_duration)` | `assets/catalog.rs` | Query SFX aktif ≤ durasi segmen |
| Tabel `download_queue` | `db/migrations.sql` | Catat & dedup unduhan otomatis |
| Scraper MyInstants + cache | `assets/myinstants.rs` | Cari kandidat tanpa API key |
| `probe_duration()` | `processing/effects.rs` | Ukur durasi MP3 nyata via ffprobe |
| `download_sfx()` batch | `assets/myinstants.rs` | Unduh streaming `.part → rename` |

Yang belum ada: pemicu saat clipping, filter durasi di pemilihan efek, dan reload katalog pasca-download.

---

## 2. Titik integrasi (alur clipping saat ini)

```
clip/emotion.rs ──> fusion.analyze_fusion()
                      └─> arbiter.arbitrate(&self, buckets, config, progress)
                            ├─ call_ai_arbiter()      (prompt dari all_effects())
                            └─ heuristics_arbitrate() (candidate_effects())
                         hasil ──> EmotionCacheEntry (emotions_{idx})
clip/subtitle.rs ──> EffectsManager::new() (fallback) ──> burn_video_effects()
```

Masalah: `EffectsManager` dimuat sekali di konstruktor arbiter, dan
`candidate_effects()` hanya memfilter emosi — belum durasi.

---

## 3. Desain

### 3.1 Fase baru: `ensure_sfx_for_buckets()` di `arbiter.rs`
Setelah `build_buckets()` dan sebelum arbitrase AI/heuristik:

1. Kumpulkan kebutuhan unik: untuk setiap bucket non-neutral dengan skor ≥ 0.60,
   ambil `(emotion, window = bucket.end_time - bucket.start_time)`.
2. Untuk tiap kebutuhan, query
   `find_matching(Sfx, emotion, window)`:
   - **Ada** yang cocok → tidak ada unduhan.
   - **Tidak ada** → masuk daftar fetch (dedupe per emosi+durasi).
3. Jika daftar fetch tidak kosong **dan** `auto_fetch_sfx` aktif:
   - Keyword generik dari emosi (bukan nama meme): shock→`shock`,
     fear→`scream`, happy→`laugh`, sad→`sad`, confused→`huh`,
     angry→`angry`.
   - `myinstants::search(query, 1)` — memakai cache 30 menit yang sudah ada.
   - Ambil maks. 3 kandidat pertama; unduh via `download_sfx`
     (konkurensi 3, `.part` → rename, event progress).
   - Setelah unduh, `probe_duration()` baca durasi nyata; simpan ke katalog.
   - Catat tiap unduhan ke `download_queue` (dedupe by id MyInstants).
4. **Reload katalog**: `self.effects_mgr = EffectsManager::new()`
   agar SFX baru langsung bisa dipilih AI maupun heuristik.
5. Seluruh fase dibatasi **timeout total 15 detik** — gagal network tidak
   boleh menggagalkan render; cukup lanjut dengan katalog lokal.

### 3.2 Pemilihan sadar-durasi
`candidate_effects()` diperluas dengan parameter `max_duration`:
- filter: emosi cocok **dan** `duration ≤ max_duration` (toleransi +0,25 dtk).
- urutkan: durasi terbesar yang masih ≤ jendela (paling pas), bukan urutan katalog.
- fallback: jika tidak ada yang ≤ jendela, pakai yang terpendek dan
  durasi terjadwalnya dipotong ke panjang segmen (lihat 3.3).

`find_matching()` di SQLite dipakai untuk langkah 3.1; `candidate_effects`
tetap bekerja pada daftar in-memory untuk AI/heuristik.

### 3.3 Pemotongan aman di render
Untuk SFX yang tetap lebih panjang dari segmen, audio dipotong di ujung segmen:
`apply_sfx_audio()` ditambah `atrim=end=<segmen>` sebelum `adelay`.
Dengan begitu tidak ada bunyi bocor ke segmen berikutnya.

### 3.4 Config baru (`AIConfig`)
| Field | Tipe | Default | Arti |
|---|---|---|---|
| `auto_fetch_sfx` | bool | `true` | Izinkan fetch SFX on-demand |
| `max_auto_sfx_per_clip` | u32 | `3` | Batas unduhan baru per klip (0 = nonaktif) |

Ditambah ke `config/models.rs`, `config/defaults.rs`, `src/stores/settings.ts`,
dan toggle di `AISection.vue` (di samping `use_add_meme` / `use_builtin_fx`).

### 3.5 Kebijakan enable
SFX hasil unduh manual tetap **default nonaktif** (keputusan sebelumnya).
SFX hasil fetch on-demand langsung **aktif** untuk klip ini dan seterusnya —
agar bisa dipilih arbiter — tetapi tetap muncul di tab SFX dengan `source` yang jelas
dan bisa dimatikan kapan saja.

---

## 4. Daftar perubahan file

### Backend
1. `config/models.rs` + `config/defaults.rs` — field `auto_fetch_sfx`, `max_auto_sfx_per_clip`.
2. `analysis/arbiter.rs`:
   - `arbitrate(&mut self, ...)` (butuh reload katalog).
   - `ensure_sfx_for_buckets()` async (timeout 15 dtk, dedupe, catat queue).
   - `candidate_effects()` + parameter `max_duration`, urutkan terpas; test diperbarui.
3. `analysis/fusion.rs` — `let mut arbiter` (perubahan satu kata).
4. `assets/myinstants.rs` — helper `fetch_sfx_for_emotion(emotion, max_duration)`:
   search → filter kandidat → unduh ≤3 → probe → simpan katalog + queue.
5. `assets/catalog.rs` — `find_matching` dipakai fase ensure; tidak perlu diubah strukturnya.
6. `processing/burner/vfx.rs` — `apply_sfx_audio()` tambah `atrim`.
7. `processing/burner/mod.rs` — teruskan panjang segmen ke `apply_sfx_audio`.
8. `assets/models.rs` — (opsional) enum status queue bila ditampilkan di UI.

### Frontend
9. `stores/settings.ts` — field config baru.
10. `components/settings/AISection.vue` — toggle "Unduh SFX Otomatis" + input batas per klip.
11. (Opsional) `components/assets/SfxPanel.vue` — badge `source` membedakan SFX hasil on-demand.

### Dokumentasi
12. `AGENTS.md` work log §4.55, `README.md` bagian aset.

---

## 5. Tahapan

| # | Tugas | Kriteria |
|---|---|---|
| T1 | Config `auto_fetch_sfx` + `max_auto_sfx_per_clip` (backend + frontend) | `cargo check`, `bun run build` |
| T2 | `fetch_sfx_for_emotion` + pencatatan `download_queue` | Unit test filter durasi (fixture) |
| T3 | `ensure_sfx_for_buckets` + reload katalog + timeout | `cargo test --lib` hijau |
| T4 | `candidate_effects` sadar-durasi + `atrim` di render | Test kandidat berdurasi; render 1 klip |
| T5 | Uji manual GUI | Momen 2 dtk tanpa SFX cocok → terunduh otomatis → terpakai |

---

## 6. Risiko & mitigasi

| Risiko | Mitigasi |
|---|---|
| Render lama karena fetch network | Timeout total 15 dtk; cache pencarian 30 menit; batas per klip |
| Unduhan berulang | Dedupe by id MyInstants + `download_queue`; skip yang sudah ada di katalog |
| Durasi estimasi salah | Selalu `ffprobe` setelah unduh; hanya yang ≤ jendela yang disimpan sebagai kandidat |
| Offline / MyInstants down | Fallback senyap ke katalog lokal & builtin; render tidak gagal |
| SFX baru tidak relevan | Keyword generik per emosi; user tetap bisa menonaktifkan per aset |
| Biaya probe ffprobe | Hanya untuk kandidat yang diunduh (≤3 per klip) |

---

## 7. Status saat ini
- ✅ Fondasi SQLite siap (`find_matching`, `download_queue`, cache, scraper).
- ✅ **Implementasi selesai** (T1–T4). Config, fetch on-demand + queue, ensure+reload di arbiter, pemilihan sadar-durasi, dan atrim render.
- ✅ `cargo test --lib` 18/18, `bun run build` sukses. ⚠️ Uji manual GUI (T5) masih perlu dilakukan pengguna pada klip nyata. Detail di `AGENTS.md` §4.55.
