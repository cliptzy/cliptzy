# Rencana: Scraper MyInstants Native (Tanpa API Pihak Ketiga)

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Disetujui pengguna: scraper native sebagai **primary**, API `thakur.dev` sebagai **fallback terakhir**.

---

## 1. Analisis & keputusan

### 1.1 Mengapa
Implementasi saat ini bergantung pada dua API pihak ketiga:
- `myinstants-api.page.gd` → ternyata membalas halaman anti-bot HTML (hosting InfinityFree), tidak bisa dipakai.
- `myinstants.thakur.dev` → bekerja, tapi tetap pihak ketiga.

Situs MyInstants sendiri bisa di-scrape langsung:
- `robots.txt` tidak melarang `/en/search/` maupun `/media/sounds/`.
- Halaman pencarian di-render server (HTML statis), bukan SPA.
- Setiap hasil punya pola konsisten:
  ```html
  <div class="instant">
    <button class="small-button"
      onclick="play('/media/sounds/vine-boom.mp3', 'loader-81126', 'vine-boom-sound-70972')"></button>
    <a href="/en/instant/vine-boom-sound-70972/" class="instant-link link-secondary">
      VINE BOOM SOUND
    </a>
  </div>
  ```
- URL MP3 absolut = `https://www.myinstants.com` + arg pertama `play(...)`; sudah teruji `200 audio/mpeg`.
- Parameter pencarian yang benar adalah **`name`** (dari `<form action="/en/search/"><input name="name">`), bukan `q`.

### 1.2 Keputusan
| Aspek | Keputusan |
|---|---|
| Primary search | Scraper native HTML `https://www.myinstants.com/en/search/?name=<query>&page=<n>` |
| Fallback | `https://myinstants.thakur.dev/api/search?q=<query>&page=<n>` (kode `try_fetch` yang sudah ada) |
| Endpoint dibuang | `myinstants-api.page.gd` (anti-bot, tidak berguna) |
| Parser | Crate `scraper` (CSS selector), bukan regex untuk struktur HTML; regex hanya untuk isi atribut `onclick` |
| Download | Tetap streaming `.part → rename` + konkurensi 3 + event `assets-download-progress` |
| Durasi | Tidak tersedia di HTML; diisi otomatis via `ffprobe` setelah unduh (helper `probe_duration` sudah ada) |
| UI | Tidak berubah — model `MyInstantsSound` tetap `{id, title, mp3, url?, duration?}` |

---

## 2. Perubahan yang akan dilakukan

### 2.1 Dependency
- `src-tauri/Cargo.toml`: tambah `scraper = "0.29"` (versi terbaru, dirilis Okt 2026).
- `src-tauri/Cargo.lock` diperbarui otomatis oleh `cargo check`.
- Tidak perlu crate baru selain `scraper`: `regex`, `reqwest`, `serde`, `sha2` sudah ada.

### 2.2 `src-tauri/src/assets/myinstants.rs`
1. `search(query, page)` → urutan:
   - `scrape_search(query, page)` (primary).
   - Jika gagal/empty → `try_fetch(thakur)` (fallback).
2. Fungsi baru `scrape_search`:
   - `GET /en/search/?name=<urlencoded>&page=<n>` dengan User-Agent Cliptzy + timeout 30 dtk.
   - Tolak balasan non-HTML / status bukan 2xx.
   - `scraper::Html::parse_document`, selector:
     - `div.instant`
     - `a.instant-link` → `title` (text) + `id` (slug dari `href="/en/instant/<slug>/"`)
     - `button.small-button[onclick]` → regex `play\(\s*'([^']+)'` → path MP3
   - Prefix URL relatif dengan `https://www.myinstants.com`.
   - Dedup per `id`.
3. Fungsi baru `cached_search`:
   - Cache hasil ke `AppData/cache/myinstants/<sha256(query+page)>.json`.
   - TTL 30 menit; jika cache masih segar, kembalikan tanpa request.
   - Tulis atomik via `.json.part` → rename (pola yang sudah dipakai katalog).
4. Rate limiting: jeda ±300 ms sebelum request halaman berikutnya; hormati HTTP 429/403 dengan fallback ke API.
5. Hapus konstanta `API_BASE` (page.gd) dan primary lama; pertahankan `FALLBACK_BASE`.
6. Unit test dengan fixture HTML minimal (inline string) untuk memverifikasi ekstraksi id/title/mp3.

### 2.3 Dokumentasi
- `AGENTS.md` work log §4.52.
- `README.md`: ubah keterangan sumber SFX — "scraper native MyInstants, fallback API komunitas".
- `ASSETS_PLAN.md`: catatan bahwa primary sudah bukan API pihak ketiga.

### 2.4 Tidak berubah
- `src/composables/useAssets.ts`, `SfxPanel.vue`, command `search_myinstants` / `download_myinstants_sfx`.
- Katalog SFX, toggle enable, tag emosi, pipeline render SFX audio.
- Atribusi MyInstants di UI.

---

## 3. Tahapan

| # | Tugas | Kriteria |
|---|---|---|
| T1 | Tambah `scraper = "0.29"` | `cargo check` resolve dependency |
| T2 | Implementasi `scrape_search` + regex onclick + selector | `cargo test --lib myinstants` lulus |
| T3 | Cache pencarian + rate limit | `cargo check`; file cache muncul setelah pencarian pertama |
| T4 | Rantai primary→fallback, buang page.gd | `cargo check`; fallback terpakai saat scraper gagal |
| T5 | Perbarui dokumen | AGENTS/README/plan sinkron |
| T6 | Uji manual di UI Assets → SFX → Cari | Hasil relevan, MP3 terunduh, duplikat ter-skip |

---

## 4. Risiko & mitigasi

| Risiko | Mitigasi |
|---|---|
| Class HTML berubah (`instant`, `small-button`, `instant-link`) | Selector moderne + fallback ke API; unit test fixture |
| MyInstants memasang Cloudflare/anti-bot | Deteksi HTML challenge → fallback; jangan retry agresif |
| Beban ke situs terlalu tinggi | Cache 30 menit, jeda 300 ms, konkurensi unduh ≤3 |
| ToS/legal | Tetap atribusi; robots.txt dipatuhi; tanpa login/akses privat |
| Durasi kosong di hasil cari | Diisi `ffprobe` setelah unduh (sudah ada di `AssetItem`) |

---

## 5. Verifikasi akhir
- `cargo check` & `cargo test --lib` bersih.
- `bun run build` sukses.
- Pencarian "vine boom" di halaman Assets mengembalikan `VINE BOOM SOUND` dengan MP3 `vine-boom.mp3`.
- Download batch masih bekerja dengan progress & skip duplikat.

---

## 6. Status saat ini
- ✅ Analisis HTML & robots.txt selesai; primary dan fallback disepakati.
- ✅ **Implementasi selesai** (T1–T5). Scraper native primary + cache + fallback API; unit test parser lulus.
- ⚠️ **Belum diuji manual via UI** (T6) — butuh sesi GUI untuk menekan tombol Cari dan memverifikasi hasil di halaman Assets → SFX. Detail di `AGENTS.md` §4.52.
