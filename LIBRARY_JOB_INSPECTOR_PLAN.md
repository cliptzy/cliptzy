# Rencana: Inspektor Efek Per Job di Library (+ Diagnosis “SFX Tidak Terdengar”)

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Pemicu: klip menghasilkan 2 job; job ke-2 tidak ada SFX sama sekali.
> Target: pengguna bisa melihat per job — detik keberapa, emosi apa, SFX/VFX/FX apa —
> dalam dialog yang rapi (bukan JSON mentah), plus alasan kenapa efek tidak muncul.

---

## 1. Analisis penyebab (dari kode saat ini)

Diurutkan dari yang paling mungkin:

### H1. Segmen itu memang tidak menjadwalkan SFX sama sekali ⭐ paling mungkin
`candidate_effects()` mencampur SFX dan VFX dalam **satu daftar** yang diurutkan berdasarkan kecocokan durasi. Untuk tiap segmen, heuristik hanya menjadwalkan **kandidat pertama** (efek kedua hanya pada skor ≥0.85). Jadi bila kandidat teratas jatuh ke klip VFX (atau efek builtin), segmen tersebut **tidak punya SFX** — bukan bug, tapi konsekuensi desain “satu slot efek per segmen”. Job ke-2 kemungkinan besar segmennya memilih VFX/builtin, atau emosinya netral/skor rendah sehingga tidak ada efek terjadwal.

### H2. SFX terjadwal tetapi file-nya tidak ada saat burn
`burner/mod.rs` membuang efek yang `resolve_path()`-nya tidak ada dengan **hanya `log::warn!` global** — tidak tercatat di log job. Ini bisa terjadi bila entri katalog menunjuk file yang belum/tidak jadi terunduh (mis. race saat dua job fetch SFX bersamaan: keduanya load katalog → save katalog menimpa satu sama lain).

### H3. SFX mono vs `adelay` dua kanal
`apply_sfx_audio()` memakai `delays="<ms>|<ms>"` (dua nilai, untuk stereo). MP3 hasil unduhan bisa mono; pada beberapa build ffmpeg ini membuat filter audio gagal diam-diam di tahap amix atau SFX tidak terdengar. Perlu verifikasi dengan ffprobe kanal file-nya.

### H4. Cache emosi dari run sebelumnya
`emotions_{idx}` di-cache per video+segmen. Bila cache lama dipakai ulang (SEBELUM toggle SFX diaktifkan), `scheduled_effects` di dalamnya kosong filter-ulang di subtitle phase hanya menyaring ulang daftar yang sama — tidak menjadwalkan SFX baru.

### H5. SFX terfilter toggle
Bila `use_sfx` mati saat render, semua efek audio dibuang di `subtitle.rs` — tanpa jejak apa pun di log job.

**Kesimpulan analisis**: semua penyebab di atas saat ini **tidak terlihat oleh pengguna**. Perbaikannya dua lapis: (a) instrumentasi agar setiap keputusan efek tercatat per job, (b) dialog inspeksi di Library. Perbaikan akar (H2/H3) dilakukan setelah data membuktikan penyebabnya.

---

## 2. Desain

### 2.1 Instrumentasi (tahap P0 — fondasi diagnosis)
Catat keputusan efek ke `job_logs` lewat jalur yang sudah ada (`emit_progress` ber-`job_id` otomatis menulis ke `job_logs`):

| Titik | Yang dicatat (stage) |
|---|---|
| `clip/subtitle.rs` setelah filter efektif | `effect` — “SFX terpilih: `<nama>` @<detik> (durasi <d>s)” untuk tiap efek yang lolos; `effect-skip` — “SFX dilewati (toggle nonaktif): `<nama>`” untuk yang terfilter |
| `processing/burner/mod.rs` saat file tidak ditemukan | `effect-skip` — “File tidak ditemukan: `<path>`” (sebelumnya hanya warn global) |
| `arbiter.rs` heuristik (opsional) | `effect-skip` — kandidat teratas segmen ini adalah VFX sehingga SFX tidak dijadwalkan |

### 2.2 Command data inspeksi: `get_job_effects(job_id)`
Mengembalikan (bukan JSON mentah ke UI, tapi struktur rapi):
```ts
interface JobEffects {
  job: RenderJobSummary;               // judul, status, kind, segmen
  segments: Array<{ start, end, emotion, score }>;
  effects: Array<{
    kind: "sfx" | "vfx" | "builtin";
    name: string;
    start: number; end: number; duration: number;
    source: string;
  }>;
  diagnosis: string[];                 // mis. "Segmen 2 tidak memiliki SFX terjadwal"
}
```
Sumber data:
- Metadata job + payload dari tabel `render_jobs`.
- `segments` + `scheduled_effects` + `scheduled_builtin_effects` dari cache emosi (`jobs/{video_id}/cache/emotions_{idx}` → `cache_entries`) untuk job clip; untuk kompilasi dari daftar momen di payload.
- `diagnosis` digabungkan dari: efek terjadwal kosong per jenis, entri `effect-skip` di `job_logs`, dan aturan sederhana (mis. “tidak ada SFX terjadwal — kandidat teratas adalah VFX” hanya bila terbukti dari log).

### 2.3 UI Dialog Inspektor Efek
- Tombol **Detail Efek** di tiap baris antrean (ikon activity/info), terutama untuk job selesai/gagal.
- Dialog overlay (`fixed inset-0`, `rounded-none`, token daisyUI):
  - **Header**: judul job, badge status, jenis (Klip/Kompilasi), segmen.
  - **Ringkasan chips**: `SFX: n • VFX: n • FX Bawaan: n • terpakai di n/m segmen`.
  - **Tabel timeline**: baris per segmen — kolom Waktu (`0.0–2.0s`), Emosi (badge berwarna), Skor, SFX (nama), VFX (nama), FX Kamera. Jumlah baris mengikuti segmen emosi dari cache.
  - **Panel diagnosis**: daftar alasan “kenapa tidak ada SFX” dalam bahasa manusia (dari `diagnosis` + log skip).
  - Aksi: **Salin Ringkasan** (teks manusiawi untuk laporan bug), Tutup.

### 2.4 Ide tambahan (di usulan, bisa dipilih)
1. **Filter chips** di dialog: Semua / SFX / VFX / FX — menyorot baris yang relevan.
2. **Mini timeline bar**: strip horizontal proporsional durasi segmen, berwarna per emosi, dengan penanda posisi efek — visualisasi cepat tanpa membaca tabel.
3. **Preview SFX**: klik nama SFX untuk mendengar bunyinya (memakai `read_asset_audio` yang sudah ada).
4. **Info teknis per aset**: durasi & kanal audio (mono/stereo) dari ffprobe — langsung menjawab H3 saat inspeksi.
5. **Export debug bundle**: satu tombol menyalin ringkasan efek + log job ke clipboard untuk laporan bug.

### 2.5 Perbaikan akar (P3, setelah data membuktikan)
- H3: `adelay` satu nilai (berlaku semua kanal) atau `aformat=channel_layouts=stereo` sebelum delay.
- H2: helper upsert satu aset di katalog (hindari load-modify-save yang saling menimpa antarkompetisi job).
- H1 (bila diinginkan): jadwalkan SFX dan VFX di **slot terpisah** per segmen kuat (maks. 1 SFX + 1 VFX), bukan satu daftar berebut.

---

## 3. Tahapan

| # | Tugas | Kriteria |
|---|---|---|
| T1 | Instrumentasi P0: catat efek terpilih & yang dilewati ke `job_logs` | Log job memuat baris `effect`/`effect-skip` |
| T2 | Command `get_job_effects` + diagnosis | Respons rapi; kompilasi & clip sama-sama jalan |
| T3 | Dialog inspektor di Library (tabel + chips + diagnosis + salin ringkasan) | `bun run build`; dialog terbuka per job |
| T4 | Ide tambahan terpilih (filter/mini-timeline/preview SFX) | Dialog makin mudah dibaca |
| T5 | Perbaikan akar sesuai temuan (H2/H3) + verifikasi ulang job bermasalah | Job ke-2 yang sama kini berbunyi / alasannya jelas |

---

## 4. Status saat ini
- ✅ Analisis penyebab selesai (5 hipotesis terurut dari kode).
- ✅ **Implementasi selesai** (P0–P3 + ide filter/mini-timeline/preview/kanal). Instrumentasi log efek, command `get_job_effects`, dialog inspektor, perbaikan mono `adelay` dan upsert anti-race.
- ✅ `cargo test --lib` 18/18, `bun run build` sukses. Detail di `AGENTS.md` §4.59.
