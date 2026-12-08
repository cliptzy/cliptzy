# Rencana: Katalog VFX Tanpa Hardcoded + Sumber Unduhan Tanpa API Key

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Keputusan pengguna: hapus **semua nama efek hardcoded**; builtin FFmpeg tetap di kode; sumber unduhan **tanpa API key** seperti MyInstants.

---

## 1. Analisis nilai hardcoded yang ada

| Lokasi | Isi hardcoded | Perlakuan |
|---|---|---|
| `src-tauri/assets/video_effects.json` | 38 entri nama + nama file `.mp4` + emosi | **Dihapus** dari source |
| `src-tauri/src/processing/effects.rs` | `EFFECTS_CATALOG_JSON = include_str!(...)` | **Dihapus** |
| `src-tauri/src/constants/mod.rs` | `EFFECTS_CATALOG = include_str!(...)` | **Dihapus** |
| `src-tauri/src/assets/catalog.rs` | Fallback ke katalog bawaan saat AppData kosong | Diubah: katalog kosong = tidak ada VFX |
| `src-tauri/src/analysis/arbiter.rs` | `get_effect_semantic_description()` ~39 pasangan nama→deskripsi | **Dihapus**, ganti metadata katalog |
| `src-tauri/src/analysis/arbiter.rs` | Array heuristik `&["the rock_sus", "sfx_vineboom", ...]` | **Dihapus**, ganti filter katalog by emosi/tag |
| `src-tauri/src/analysis/arbiter.rs` | Contoh prompt menyebut nama meme tertentu | Digeneric |
| `src-tauri/src/ai/prompts.rs` | Contoh JSON `"video_effect_override": "vineboom"/"tyler1_scream"` | Digeneric |
| `src-tauri/src/processing/burner/builtin.rs` | 10 enum filter FFmpeg + komentar "vineboom" | **Enum tetap** (algoritma, bukan aset); komentar digeneric |
| Test di `arbiter.rs` | Assert nama efek tertentu | Ditulis ulang pakai fixture katalog |

Frontend tidak menyimpan nama VFX hardcoded (hanya label UI generik), jadi tidak diubah.

---

## 2. Sumber unduhan VFX tanpa API key (hasil riset)

### 2.1 Terbaik: Reaction Meme Server
`https://reaction-meme-server-api.vercel.app`

- **Tanpa API key**. Endpoint publik:
  - `GET /search?query=<q>&media_type=video&page=&per_page=`
  - `GET /browse?page=&per_page=`
  - `GET /download/<id>` → redirect ke media
- Respons tiap item: `id`, `name`, `mediaType`, `fileExt`, `tags[]`, `url`, `thumbnail` (base64).
- `url` langsung ke Cloudinary MP4; sudah diuji `HTTP 200`, `Content-Type: video/mp4`.
- Contoh hasil: `shehulk clapping boom sound` (`tags: vine, vine boom, shehulk, marvel`).
- Katalog ribuan item campuran video/gambar; bisa difilter `media_type=video`.

**Keterbatasan**: tidak punya field chromakey. Pipeline kita saat ini selalu memakai `chromakey=0x00FF00`; clip yang bukan greenscreen akan dikunci hijau secara tidak tepat. Perlu:
- asumsikan default `key_color = 0x00FF00` dan
- beri kontrol edit `key_color` per aset di UI (atau mode `type: full` tanpa chromakey untuk clip non-greenscreen).

### 2.2 Alternatif (cadangan, bukan primary)
- **ClipKaboom** `https://api.clipkaboom.com/v1/search?q=` — search tanpa key, ada kategori `greenscreen`, tapi `media_formats.mp4` adalah preview **berwatermark**. Download clean butuh plan berbayar.
- **yt-dlp** `ytsearch` YouTube untuk "green screen meme reaction" — tanpa key, tapi ada risiko hak cipta dan kualitas tidak konsisten.
- **Green Screen Memes API** — paling pas secara teknis (3.252 clip greenscreen + duration + ffmpeg-ready), tapi **butuh API key** dan plan berbayar untuk publikasi; ditolak sesuai preferensi Anda.
- GIPHY Clips / KLIPY butuh key & ToS melarang mirror database; Tenor sudah ditutup.

**Keputusan rencana**: primary = Reaction Meme Server (keyless JSON). Fallback opsional = ClipKaboom preview (watermarked, ditandai jelas di UI) atau import lokal. Tidak memakai API berbayar.

---

## 3. Arsitektur katalog baru (fully data-driven)

### 3.1 Model
`VideoEffect` diperluas dengan metadata dari provider:
```rust
pub struct VideoEffect {
    pub id: Option<String>,          // id provider
    pub name: String,
    pub file: String,
    pub effect_type: String,         // "greenscreen" | "full" | "sfx"
    pub key_color: String,           // default 0x00FF00, bisa diedit
    pub audio_filter: String,
    pub emotions: Vec<String>,       // dari tags provider / user
    pub description: String,         // dari name/tags provider
    pub source: String,              // "manual" | "reaction-meme-server" | ...
    pub enabled: bool,
}
```
`description` menggantikan `get_effect_semantic_description()`.

### 3.2 Katalog
- `AppData/assets/video_effects.json` tetap SSOT, tetapi **bisa kosong** saat instalasi baru.
- `catalog::load_vfx()`: baca file; jika tidak ada → `Vec::new()` (tanpa fallback bawaan).
- File source `src-tauri/assets/video_effects.json` dihapus; `include_str!` dihapus.
- Command baru:
  - `search_vfx(query, page)` → hasil dari Reaction Meme Server (nama, tags, url MP4, thumbnail).
  - `download_vfx(items)` → unduh MP4 ke `assets/video_effects/`, auto-entry katalog dengan `key_color` default + emosi dari tag, mirror pola SFX (konkurensi 3, `.part`, event `vfx-download-progress`).
  - `update_vfx_metadata(kind,id,{name,key_color,emotions,description,enabled})` untuk koreksi pasca-unduh.

### 3.3 Tag emosi dari provider
Heuristik **berbasis keyword generik** (bukan nama efek):
- `boom|shock|scare| Scream` → shock/fear
- `laugh|haha| funny` → happy
- `cry|sad|disappoint` → sad
- `confused|what|huh` → confused
- `angry|rage|slam` → angry
Ditempatkan di satu fungsi `tags_to_emotions()` yang dipakai VFX & SFX; user bisa mengubah hasilnya di UI.

### 3.4 Arbiter & prompt
- `get_effect_semantic_description()` dihapus; prompt dibangun dari `effect.description + emotions + source`.
- Heuristik offline: ambil kandidat dari `EffectsManager::all_effects()` yang `enabled` dan `emotions`-nya cocok, bukan array literal.
- `ai/prompts.rs` contoh diganti placeholder generik (`"<nama_efek_dari_katalog>"`).
- Test arbiter memakai fixture katalog buatan (dua-tiga entri), bukan nama tetap.

### 3.5 UI
- Tab **VFX** di `AssetsView` ditambah area pencarian seperti SFX:
  - input query + tombol Cari, hasil dengan thumbnail/nama/tags, checkbox multi-select, tombol "Unduh Terpilih".
  - progress bar via event `vfx-download-progress`.
- Di daftar katalog: editor `key_color`, `emotions`, `description`, toggle aktif.
- Tandai jelas jika aset berasal dari preview berwatermark (fallback ClipKaboom).
- Builtin filter tetap tampil sebagai kartu read-only dengan toggle `use_builtin_fx`.

---

## 4. Tahapan

| # | Tugas | Kriteria |
|---|---|---|
| T1 | Hapus `video_effects.json`, `include_str!`, konstanta; katalog fallback=jempty | `cargo check`; instalasi baru VFX kosong |
| T2 | Perluas `VideoEffect` + katalog (description, source) | Katalog lama tetap terbaca (serde default) |
| T3 | Modul `assets/vfx_source.rs`: search + download Reaction Meme Server, cache, rate limit | Unit test parser/model; `cargo test` |
| T4 | Command `search_vfx`, `download_vfx`, `update_vfx_metadata` + register | Command terdaftar |
| T5 | Arbiter & prompt data-driven; heuristik emosi generik | Test arbiter pakai fixture |
| T6 | UI VFX panel: search/download/edit metadata | `bun run build`; alur unduh jalan |
| T7 | Dokumentasi & atribusi | AGENTS/README |

---

## 5. Risiko & mitigasi

| Risiko | Mitigasi |
|---|---|
| Clip non-greenscreen di-key hijau salah | Default key_color bisa diedit; dukung `type: full` (tanpa chromakey) |
| ToS/hak cipta pihak ketiga | Atribusi di UI; hanya pakai endpoint publik; user bertanggung jawab saat publikasi |
| API komunitas down/berubah | Fallback import lokal & ClipKaboom preview; katalog tersimpan lokal tidak hilang |
| Nama/deskripsi berubah setelah unduh | Editor metadata di UI |
| Prompt AI membengkak | Batasi 40 efek aktif; hanya yang `enabled` + file ada |

> Catatan: filter prompt hanya aset yang benar-benar terpasang (`resolve_path().exists()`) juga akan diterapkan di T5.

---

## 6. Verifikasi akhir
- `cargo check`, `cargo test --lib` hijau.
- `bun run build` hijau.
- Source repo tidak lagi mengandung 38 nama meme hardcoded (grep `tyler1|vineboom|the rock_sus|...` di `src-tauri` = 0, kecuali test fixture generik).
- Pencarian VFX di UI mengembalikan hasil nyata; unduh beberapa clip → muncul di katalog dengan emosi dari tag; render memakai clip tersebut.

---

## 7. Status saat ini
- ✅ Analisis hardcoded & riset sumber selesai.
- ✅ Keputusan: tanpa API key, semua nama efek dihapus, builtin tetap.
- ✅ **Implementasi selesai** (T1–T7). Katalog bawaan & semua nama efek hardcoded dihapus; source VFX tanpa key ditambahkan; arbiter/prompt data-driven.
- ✅ `cargo test --lib` 17/17, `bun run build` sukses, grep nama lama = 0 hasil. Detail di `AGENTS.md` §4.53.
