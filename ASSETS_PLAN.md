# Rencana: Halaman Manajemen Aset & Integrasi MyInstants SFX

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Dokumen ini hanya analisis + rencana. Tidak ada kode, konfigurasi, atau UI yang diubah.

---

## 1. Analisis kondisi saat ini

### 1.1 Katalog VFX/SFX (file-based)
- `src-tauri/assets/video_effects.json` — 38 entri, **semua** `type: "greenscreen"`, file `.mp4`.
  Beberapa entri berprefix `sfx_` (mis. `sfx_vineboom`, `sfx_huh`, `sfx_cashregister`) tetapi tetap video `.mp4` yang dibakar efeknya.
- `src-tauri/src/processing/effects.rs`:
  - `VideoEffect { name, file, type, key_color, audio_filter, emotions }`.
  - `resolve_path()` → `AppData/assets/video_effects/<file>` lalu fallback `AppData/assets/<file>`.
  - `get_duration()` → `ffprobe` (fallback 2,5 dtk).
  - `EFFECTS_CATALOG_JSON = include_str!("../../../assets/video_effects.json")` — **compile-time**, tidak bisa diubah user.
  - `EffectsManager::get_effect()` hanya memilih entri yang `resolve_path().exists()` dan cocok emosi.
- `src-tauri/src/analysis/arbiter.rs`:
  - `all_effects()` dipakai untuk daftar katalog dalam prompt AI.
  - `get_effect_semantic_description()` adalah **peta statis** untuk nama-nama bawaan; nama baru belum punya deskripsi.
  - Heuristik offline menyebut nama efek secara hardcoded (`"sfx_vineboom"`, `"the rock_sus"`, …).
- `src-tauri/src/ai/metadata.rs`: prompt metadata masih menghardcode `"none, random, vineboom, tyler1_scream, bruh"`.

### 1.2 Builtin VFX (tanpa file)
- `src-tauri/src/processing/burner/builtin.rs` — 10 efek filter FFmpeg murni (ScreenShake, WhiteFlash, DramaticBW, DeepFried, PunchZoom, RedTint, Negate, FocusBlur, Sepia, RainbowHue).
- Dikontrol toggle `use_builtin_fx` di config; tidak ada file aset, jadi tidak bisa "diimport/dihapus".

### 1.3 B-roll
- `AppConfig.broll_dir` (default `assets/broll`) di `config/models.rs`, `config/defaults.rs`, `src/stores/settings.ts`.
- Command: `list_broll_assets`, `import_broll_file`, `delete_broll_file` di `commands/video.rs`.
- `BrollManager` memfilter ekstensi `mp4|mov|avi|mkv|webm`.
- UI saat ini: tab **"Aset B-Roll"** di `src/views/SettingsView.vue` → `src/components/settings/BrollAssetsSection.vue`.

### 1.4 Routing & UI
- `src/router/index.ts`: `/`, `/studio/:mode`, `/library`, `/settings`, `/about` — semuanya `meta.requiresAuth: true`.
- `src/components/IconRail.vue`: nav Dashboard, Studio, Library, Settings, About.
- `UI_DESIGN.md`: wajib `rounded-none`, token daisyUI (`base-100/200/300`, `primary`, `accent`, `error`, `success`), tanpa warna vivid/animasi scale berlebihan.

### 1.5 MyInstants
Tidak ada referensi "myinstant" di seluruh `../` workspace (diverifikasi). API yang dipilih:
`https://myinstants-api.page.gd` (unofficial REST, abdipr):
- `GET /search?q=<keyword>&page=<n>&min_duration=<s>&max_duration=<s>`
- `GET /trending?q=<region>&page=<n>`
- `GET /detail?id=<id>`
- Respons list: `{ status, page, count, total_pages, has_next, data: [{ id, title, url, mp3, duration? }] }`

`mp3` adalah URL langsung ke `https://www.myinstants.com/media/sounds/...mp3`.
⚠️ Disclaimer API: hasil di-scrape dari MyInstants; wajib kredit/atribusi dan tidak boleh menyalahgunakan (rate limit).

---

## 2. Keputusan desain (terkonfirmasi)

| Keputusan | Pilihan |
|---|---|
| API SFX | `myinstants-api.page.gd` (`/search`, `/trending`, `/detail`, field `mp3`) |
| SFX dalam render | **Ikut auto-selection** arbiter, bukan sekadar pustaka manual |
| B-roll di Settings | **Dihapus**, dipindah ke halaman aset baru |
| Tag emosi SFX | **Auto dari keyword + bisa diedit manual** di UI sebelum/after download |
| Halaman baru | Route `/assets` di IconRail, terpisah dari `/settings` |

---

## 3. Arsitektur target

### 3.1 Layout penyimpanan (AppData)
```
AppData/
├── assets/
│   ├── video_effects/        # VFX file-based (.mp4): katalog bawaan + user
│   │   └── <name>.mp4
│   ├── video_effects.json    # katalog efektif (override bundled), user-editable
│   ├── sfx/                  # SFX hasil MyInstants / import manual (.mp3/.wav)
│   │   └── <myinstants-id>__<slug>.mp3
│   ├── sfx.json              # katalog SFX: id, name, file, emotions, enabled, source
│   └── broll/                # sesuai config.broll_dir (bisa dipindah)
├── config.json
└── ...
```

Prinsip:
- Katalog bawaan (`src-tauri/assets/video_effects.json`) tetap jadi **fallback** saat `AppData/assets/video_effects.json` belum ada.
- File katalog AppData ditulis otomatis oleh command (bukan diedit bebas di editor teks oleh user, kecuali opsi "Open folder").
- `sfx.json` adalah **SSOT baru** untuk metadata SFX (id MyInstants, judul, file, emosi, `enabled`, `source: "myinstants" | "manual"`).

### 3.2 Model data baru
```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct AssetItem {
    pub id: String,             // slug/unik; untuk SFX = myinstants id
    pub name: String,
    pub kind: AssetKind,        // sfx | vfx | broll
    pub file: String,           // nama file di direktori
    pub exists: bool,           // file benar-benar ada di disk
    pub enabled: bool,          // ikut auto-selection atau tidak
    pub emotions: Vec<String>,
    pub duration_sec: Option<f64>,
    pub size_bytes: Option<u64>,
    pub source: String,         // bundled | myinstants | manual
    pub builtin: bool,          // true hanya untuk VFX filter bawaan
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind { Sfx, Vfx, Broll }
```

### 3.3 Backend (modul baru `src-tauri/src/assets/`)
```
src-tauri/src/assets/
├── mod.rs              # re-export
├── models.rs           # AssetItem, AssetKind, MyInstantsResult
├── catalog.rs          # load/save katalog, merge bundled + user, CRUD entri
├── manager.rs          # list/import/delete/toggle/set_emotions, resolve_path
└── myinstants.rs       # HTTP search/detail + batch download streaming
```

Command baru di `src-tauri/src/commands/assets.rs` (didaftrkan di `lib.rs::invoke_handler`):
| Command | Fungsi |
|---|---|
| `list_assets(kind)` | `Vec<AssetItem>` lengkap dengan status file |
| `import_asset(kind, source_path, emotions)` | salin file + tambah entri katalog |
| `delete_asset(kind, id)` | hapus file + entri katalog |
| `set_asset_emotions(kind, id, emotions)` | update tag |
| `toggle_asset(kind, id, enabled)` | aktif/nonaktif auto-selection |
| `search_myinstants(query, page)` | `Vec<MyInstantsResult>` (id, title, mp3, duration) |
| `download_myinstants_sfx(items, emotions)` | unduh banyak SFX, emit progress, skip duplikat |
| `open_assets_folder(kind)` | buka folder via `opener` (diagnostic) |

**MyInstants batch download:**
- `reqwest::Client` (sudah ada), `bytes_stream()` + `futures_util::StreamExt` (sudah ada).
- Concurrency dibatasi (mis. `futures_util::stream::iter(...).buffer_unordered(3)`) agar tidak membanjiri MyInstants.
- Nama file: `<id>__<slug title>.mp3`, sanitized (tanpa `\/:*?"<>|`), unik; skip jika sudah ada.
- Validasi konten: status 2xx, `content-type` audio, ukuran wajar (mis. < 15 MB).
- Event `assets-download-progress` memakai bentuk `ProgressEvent` yang sudah dipakai `onnx-download-progress` / `deps-progress`.
- Return ringkasan `{ downloaded, skipped, failed: [{title, reason}] }`.

**Integrasi AI:**
- `EffectsManager::new()` dimodifikasi: baca `AppData/assets/video_effects.json` (jika ada) + `AppData/assets/sfx.json`, gabungkan dengan `EFFECTS_CATALOG_JSON` bawaan, filter `enabled`.
- `VideoEffect::resolve_path()` diperluas: untuk SFX cek `AppData/assets/sfx/<file>`.
- `get_effect_semantic_description(name)` di `arbiter.rs`: fallback ke deskripsi generik dari `emotions` + `name` untuk entri user (mis. "SFX 'Vine Boom' — emosi: shock"). Heuristik offline tetap memprioritaskan nama bawaan.
- `ai/metadata.rs`: ganti string hardcoded dengan nama-nama aktif dari `EffectsManager::all_effects()` (maks ~40 nama agar prompt tidak membengkak).

### 3.4 Frontend
```
src/views/AssetsView.vue                # halaman baru /assets
src/components/assets/AssetsTabs.vue    (opsional, atau tabs inline)
src/components/assets/SfxPanel.vue      # library + pencarian/download MyInstants
src/components/assets/VfxPanel.vue      # katalog VFX file + builtin (read-only toggle)
src/components/assets/BrollPanel.vue    # dipindah dari settings/BrollAssetsSection.vue
src/composables/useAssets.ts            # invoke wrappers + listen progress
```

**SfxPanel:**
- Dua area: (1) *Library* — grid/list SFX tersimpan, checkbox enable, chip emosi editable, tombol preview (`<audio>`), hapus; (2) *MyInstants Browser* — input query, tombol Search, daftar hasil (judul, durasi, checkbox multi-select), tombol "Unduh Terpilih", progress bar, ringkasan hasil.
- Auto-tag emosi: heuristik keyword dari judul/query (vine boom→shock, laugh/haha→happy, scream→shock/fear, cry→sad, "huh/confused"→confused, dll), ditampilkan sebagai chip yang bisa dihapus/ditambah sebelum download.
- Atribusi: footer kecil "Sounds from MyInstants.com via myinstants-api.page.gd".

**VfxPanel:**
- Tabel katalog VFX file-based: nama, tipe, status **Terpasang / Belum diunduh**, durasi, emosi, tombol import/hapus.
- Kartu terpisah untuk **10 builtin VFX** (filter FFmpeg): nama + deskripsi + toggle global `use_builtin_fx` (read-only, bukan file).
- Belum ada mekanisme auto-download VFX file (karena sumber resminya bukan API) — hanya import manual.

**BrollPanel:**
- Fungsionalitas sama seperti `BrollAssetsSection.vue` (path `broll_dir`, import, list, delete), tapi di halaman baru.
- `BrollAssetsSection.vue` dihapus dari `SettingsView.vue` tabs.

**Routing/nav:**
- `src/router/index.ts`: tambah `{ path: "/assets", name: "assets", component: () => import("../views/AssetsView.vue"), meta: { requiresAuth: true } }`.
- `src/components/IconRail.vue`: tambah item `{ name: "Assets", path: "/assets", icon: IconBoxes }` (atau `IconFolderCog`).
- `src/components/StatusBar.vue`: `routeShortcuts` bisa ditambah shortcut untuk halaman baru (opsional).

### 3.5 Config
- Tambah `sfx_dir: "assets/sfx"` dan `vfx_dir: "assets/video_effects"` ke `AppConfig` (`config/models.rs`, `config/defaults.rs`, `src/stores/settings.ts`), termasuk default & sinkronisasi backend↔frontend.
- `broll_dir` tetap (kompatibel dengan konfigurasi lama).

---

## 4. Daftar perubahan file (rencana)

### Backend
1. **`src-tauri/src/assets/` (4 file baru)** — models, catalog, manager, myinstants.
2. **`src-tauri/src/commands/assets.rs` (baru)** + ekspor di `commands/mod.rs`.
3. `src-tauri/src/lib.rs` — `pub mod assets;` + 8 command baru di `generate_handler!`.
4. `src-tauri/src/processing/effects.rs` — katalog dinamis (AppData overlay + SFX), `resolve_path()` SFX, `get_duration()` tetap ffprobe.
5. `src-tauri/src/analysis/arbiter.rs` — fallback deskripsi untuk SFX user; prompt menyertakan SFX aktif.
6. `src-tauri/src/ai/metadata.rs` — daftar efek dinamis menggantikan hardcoded.
7. `src-tauri/Cargo.toml` — **tidak perlu dependency baru** (`reqwest`, `futures-util`, `serde`, `zip`, `opener` sudah ada).

### Frontend
8. `src/views/AssetsView.vue`, `src/components/assets/SfxPanel.vue`, `VfxPanel.vue`, `BrollPanel.vue`, `src/composables/useAssets.ts` (baru).
9. `src/router/index.ts` — route `/assets`.
10. `src/components/IconRail.vue` — nav item.
11. `src/views/SettingsView.vue` — hapus tab & import `BrollAssetsSection`; hapus file komponen lama.
12. `src/stores/settings.ts` + `src-tauri/src/config/{models,defaults}.rs` — `sfx_dir`, `vfx_dir`.

### Dokumentasi
13. `AGENTS.md` work log §4.51, `README.md` singkat tentang halaman aset & atribusi MyInstants.

---

## 5. Tahapan implementasi

| # | Tugas | Kriteria selesai |
|---|---|---|
| T1 | Model & katalog: `AssetItem`, `AssetKind`, load/save katalog AppData + merge bundled | `cargo check` bersih; katalog lama tetap terbaca |
| T2 | Manager: list/import/delete/toggle/set_emotions + `resolve_path` SFX | `cargo check`; command bisa dipanggil via `invoke` |
| T3 | `myinstants.rs`: search/trending/detail + batch download streaming + progress event | `cargo check`; uji manual search mengembalikan JSON |
| T4 | Daftarkan command di `lib.rs` + permission (jika perlu) | Semua command terdaftar |
| T5 | Integrasi `EffectsManager` & arbiter & metadata prompt | SFX aktif ikut auto-selection; fallback deskripsi bekerja |
| T6 | `useAssets.ts` + `AssetsView.vue` + 3 panel + route/nav | `bun run build` sukses; halaman `/assets` terbuka |
| T7 | Pindahkan B-roll: hapus tab Settings, pastikan `BrollPanel` setara fiturnya | Tidak ada duplikasi UI B-roll |
| T8 | Config `sfx_dir`/`vfx_dir` sinkron backend–frontend | Config lama tetap kompatibel |
| T9 | Uji manual: search → pilih 3 SFX → unduh → tag → toggle → render klip | SFX terpakai saat render, progress tampil, duplikat ter-skip |
| T10 | Dokumentasi & work log | `AGENTS.md`/`README.md` diperbarui |

---

## 6. Kontrak API (contoh)

**Request frontend**
```ts
invoke<MyInstantsResult[]>('search_myinstants', { query: 'vine boom', page: 1 })
invoke<DownloadSummary>('download_myinstants_sfx', {
  items: [{ id: 'vine-boom-sound-70972', title: 'VINE BOOM SOUND', mp3: 'https://.../vine-boom.mp3' }],
  emotions: ['shock']
})
```

**Respons backend**
```json
{
  "downloaded": 2,
  "skipped": 1,
  "failed": [{ "title": "Sound X", "reason": "HTTP 403" }]
}
```

**Event progres**
```
assets-download-progress: { step: "Unduh 2/3 — VINE BOOM SOUND", progress: 66.0 }
```

---

## 7. Risiko & mitigasi

| Risiko | Mitigasi |
|---|---|
| API MyInstants berubah / down | Endpoint di satu konstanta; fallback respons error jelas; tidak mengganggu aset tersimpan |
| Pelanggaran ToS / rate limit | Concurrency ≤3, skip duplikat, cache katalog, atribusi di UI, tanpa scraping langsung HTML |
| File MP3 korut saat download | Tulis ke `.part` lalu rename atomik; validasi content-type & ukuran |
| Nama file bentrok / karakter ilegal | Sanitasi + prefix id MyInstants; skip jika sudah ada |
| Prompt AI membengkak karena banyak SFX | Batasi daftar nama aktif (mis. maks 40) dan prioritaskan `enabled` |
| Regresi render karena SFX ikut dipilih | Toggle `enabled` per aset; default **false** untuk SFX baru sampai user aktifkan (aman) |
| Katalog lama hilang | Fallback selalu ke `EFFECTS_CATALOG_JSON` bawaan |
| B-roll user lama tidak terbaca | `broll_dir` tetap dari config lama, tidak diubah |

> Catatan: opsi "default false" untuk SFX baru perlu diputuskan saat implementasi; rencana di atas menyarankannya agar render tidak berubah sampai user mengaktifkan SFX.

---

## 8. Kriteria selesai
- Halaman `/assets` berisi 3 tab (SFX, VFX, B-roll) dan muncul di IconRail.
- Tab B-roll di Settings sudah hilang; tidak ada duplikasi command/UI.
- Bisa mencari MyInstants, memilih banyak SFX, mengunduhnya dengan progres, dan mengskip duplikat.
- SFX yang `enabled` muncul di katalog arbiter dan bisa dipilih saat render.
- `cargo check` + `bun run build` sukses.
- Tidak ada fetch langsung dari frontend ke MyInstants (semua lewat `invoke`, sesuai `AGENTS.md`).

---

## 9. Status saat ini
- ✅ Analisis kode & API selesai.
- ✅ Keputusan desain dikonfirmasi pengguna.
- ✅ **Implementasi selesai** (T1–T8). Modul `assets/`, 9 command, halaman `/assets`, 3 panel, integrasi render & AI.
- ✅ `cargo check` & `bun run build` sukses. Endpoint fallback `myinstants.thakur.dev` teruji; endpoint utama `page.gd` membalas anti-bot HTML sehingga fallback dipakai otomatis.
- ⚠️ Belum diuji: alur unduh-many → aktifkan → render klip (butuh sesi GUI). Detail di `AGENTS.md` §4.51.
