# Rencana Upgrade Model ONNX — Penggantian 5 Model Analisis Emosi & Deteksi Wajah

> **Status**: Disetujui pengguna (2026-12-08) — **tanpa benchmark manual**; model lama sudah terbukti
> tidak akurat di klip nyata (bukti: job `Brtla3XZODw` skor fusion mentok 0,35, `text: []`, §4.61).
> Dokumen ini ditulis dulu untuk persetujuan, implementasi menyusul per fase.
> Setelah semua fase selesai, dokumen ini dihapus (pola plan sebelumnya) dan diringkas di `AGENTS.md`.

---

## 1. Konteks & Masalah

Registry saat ini (`src-tauri/src/ai/onnx.rs`, SSOT §4.36/§4.40):

| ID | Model sekarang | Dibuat | Kelemahan utama untuk Cliptzy |
|---|---|---|---|
| `visual` | `onnx-community/face-emotion-detection-ONNX` (ViT-Base FER2013, ~343 MB) | 2025 (fine-tune komunitas) | Hanya FER2013: 48×48 grayscale di-upscale, label crowdsourced bernoise → akurasi 71,55% (model card), probabilitas tipis → memaksa hack kalibrasi anti-false-angry di `visual.rs`. |
| `voice` | `wav2vec2_superb_er.onnx` (SUPERB/Wav2Vec2, ~380 MB) | 2021 | Dilatih di IEMOCAP (akting Inggris), hanya 4 kelas (neu/hap/ang/sad). Tidak ada Fear/Surprise/Disgust. Domain jauh dari commentary gaming ID/EN. |
| `audio` | AST AudioSet 0.4593 (`ast_audioset.onnx`, ~350 MB) | 2021 | Bukan yang terburuk (45,9 mAP), tapi pipeline kita membangun mel-spectrogram manual (FFT + filterbank + normalisasi `std*2.0` yang janggal) — sumber bug potensial. |
| `text` | MiniLM `tanaos-emotion-detection-v1` (~180 MB, 8 kelas) | 2024 | Multilingual cukup baik, tetapi file ~180 MB dan kelas kasar. (Kosongnya `text: []` di job terakhir adalah bug path §4.61, sudah diperbaiki — bukan salah model.) |
| `text_tokenizer` | Tokenizer MiniLM (~17 MB) | — | Ikut diganti bersama model teks. |
| `face` | SeetaFace `seeta_fd_frontal_v1.0.bin` (~2 MB, via crate `rustface`) | 2016–17 | Frontal-only, tanpa landmark, era sebelum detector modern. Paling lemah di wajah kecil/teroklusi headset — persis facecam streamer. |

Kriteria pemilihan pengganti:

1. **Akurasi di domain nyata** (wajah facecam, speech commentary campur ID/EN, audio game berisik) di atas akurasi benchmark semata.
2. **ONNX tersedia atau dapat diexport resmi** — aplikasi hanya memakai `ort` (DirectML/CPU), tidak menambah runtime ML baru.
3. **Ukuran RAM**: sesi model hidup bersamaan saat `render_concurrency = 2` (sudah pernah DirectML OOM `8007000E`). Utamakan varian base/small/int8.
4. **Lisensi** memungkinkan penggunaan & penautan unduhan dari aplikasi desktop (diverifikasi per fase sebelum registry diubah).
5. ID registry (`visual`, `voice`, `audio`, `text`, `face`) **tetap stabil** — hanya `file`/`url`/metadata yang berubah, sehingga UI Models (`list_onnx_models`) tidak berubah.

## 2. Peta Penggantian

| ID | Sekarang | Pengganti yang direncanakan | Kenapa |
|---|---|---|---|
| `face` | SeetaFace (rustface) | **YuNet 2023mar** (OpenCV Zoo, ONNX, 75 rb param) | WIDER Face AP 0,834/0,824/0,708; <1 MB; output 5 landmark; jauh lebih baik di wajah kecil/teroklusi. |
| `voice` | Wav2Vec2 SUPERB (4 kelas) | **emotion2vec+ base** (ONNX komunitas `pankotaro/emotion2vec-plus-base-onnx`) | Dilatih 4.788 jam speech emosi pseudo-labeled lintas bahasa; 9 kelas (termasuk fearful/disgusted/surprised); ~90M param. |
| `visual` | ViT FER2013-only (71,55%) | **ViT multi-dataset** (`jihedjabnoun/vit-face-emotion-recognition`: EmoSet+FER2013+RAF-DB+RAVDESS, F1 makro 0,825). ONNX sudah tersedia di `onnx-community/vit-face-emotion-recognition-ONNX` (`onnx/model.onnx` fp32 343 MB + varian int8 87 MB) — **tidak perlu konversi/hosting sendiri** | Wajah nyata beragam; arsitektur sama ViT-Base 224×224 → migrasi kecil; probabilitas diharapkan lebih terkalibrasi (mengurangi kebutuhan hack margin). Cadangan: `deanngkl/vit-tiny-fer` bila ukuran/latensi bermasalah. |
| `audio` | AST 45,9 mAP + mel manual | **Dasheng-base AudioSet classifier** (49,7 mAP) — export ONNX sendiri dari checkpoint Zenodo | Input waveform mentah 16 kHz → pipeline mel manual dihapus total; resolusi per detik (bukan per chunk 10 dtk) menyatu dengan bucket 1 detik. |
| `text` | MiniLM tanaos 8 kelas (~180 MB) | **`Zeolit/lettuce-thymos-26m-v1`** (int8 ONNX 28 MB, 22 bahasa incl. Indonesia, 28 label GoEmotions → grouping Ekman) | 6× lebih kecil, label granular, sudah int8. Cadangan bila tokenizer tidak kompatibel: `Horizon-Labs/multilingual-emotions-small` (mmBERT, ada tokenizer.json + ONNX resmi). |

Model yang **diexport sendiri** (audio Dasheng, dan mungkin voice bila repo komunitas hanya fp32 besar): file ONNX di-host sebagai aset GitHub Release tag **`models-v1`** di repo `cliptzy/cliptzy` (tag tidak cocok pola `v*` di `release.yml`, jadi tidak memicu workflow rilis aplikasi). URL registry menunjuk ke aset tersebut. Model dengan ONNX upstream/komunitas resmi (YuNet, thymos, visual onnx-community) menaut langsung ke upstream.

## 3. Fase Implementasi

### P0 — Fondasi: versioning cache + verifikasi kandidat

- **Cache versioning (wajib sebelum ganti model apa pun)**:
  - Tambah field `analysis_version: u32` (`#[serde(default)]` = 0) ke `EmotionCacheEntry` ([`clip/models.rs`](src-tauri/src/orchestrator/clip/models.rs)); konstanta `CURRENT_ANALYSIS_VERSION = 2` di tempat yang sama.
  - [`emotion.rs`](src-tauri/src/orchestrator/clip/emotion.rs): syarat pakai cache ditambah `cached.analysis_version == CURRENT_ANALYSIS_VERSION`; semua penulis entry mengisi versi baru. Entry lama (versi 0) otomatis tidak dipakai ulang → dianalisis ulang dengan model baru. Pembaca lain (subtitle, debug ASS, inspektor `get_job_effects`) tidak perlu berubah.
  - Cache keyframes wajah bersifat in-memory saja (`FRAME_CACHE` di `face/tracker.rs`) — tidak ada masalah persisten saat detector diganti.
- **Verifikasi per kandidat** (HEAD request + inspeksi graph ONNX dengan `onnxruntime` Python):
  - Nama file persis & URL unduhan dapat diakses; input/output names & shapes; label order (`id2label` untuk visual, daftar kelas voice/text); preprocessing (mean/std visual, sample rate); ukuran file.
  - Lisensi: YuNet (BSD-3-Clause OpenCV), emotion2vec (**custom "model-license" — cek klausul redistribusi/penautan; bila bermasalah, tetap pakai sebagai unduhan runtime dari upstream seperti model sekarang, atau pakai port komunitas dengan lisensi jelas**), jihedjabnoun (Apache-2.0), Dasheng (Apache-2.0, checkpoint Zenodo), thymos (cek repo).

### P1 — Face detector: SeetaFace → YuNet

- Modul baru `face/yunet.rs` (atau di dalam `frame_extractor.rs`): preprocessing letterbox, decoding YuNet (strides 8/16/32, anchor per level sesuai config OpenCV Zoo), NMS, output `bbox + 5 landmark` dalam bentuk yang sama dengan hasil deteksi `rustface` saat ini agar `tracker.rs`/`tracker_strategy.rs` tidak berubah kontraknya (normalisasi `cx/cy` tetap).
- Titik integrasi: pembuatan detector di jalur `get_face_keyframes` (dipakai tracker semua mode cinematic/dinamis/statis dan analyzer visual mode fast).
- Registry: `face` → file `face_detection_yunet_2023mar.onnx` (~0,3 MB), URL OpenCV Zoo/HF `opencv/opencv_zoo`.
- Hapus dependensi `rustface` dari `Cargo.toml` bila tidak ada pemakai lain (grep dulu).
- Opsional lanjutan (fase terpisah, hanya bila stabil): pakai titik tengah mata dari landmark untuk `cx` menggantikan hack bbox 55% (§4.34).
- Test: unit test decoding/NMS dengan tensor sintetis kecil.

### P2 — Voice: Wav2Vec2 SUPERB → emotion2vec+ base

- [`voice.rs`](src-tauri/src/analysis/voice.rs): model dari registry `voice`; input waveform 16 kHz per chunk VAD tetap (chunking tidak berubah di fase ini; frame-level 50 Hz adalah peningkatan terpisah bila dibutuhkan).
- Mapping 9 kelas → `EmotionLabel`:
  - `angry → Angry`, `disgusted → Angry` (konsisten konvensi visual/text saat ini), `fearful → Fear`, `happy → Happy`, `neutral → Neutral`, `sad → Sad`, `surprised → Shock`, `other/unknown → lewati` (tidak ada segmen).
- Bila ONNX upstream hanya fp32 besar (±360 MB), lakukan kuantisasi dinamis int8 saat P0 dan host di `models-v1`; verifikasi distribusi skor smoke tidak runtuh.
- Update unit test mapping (`map_superb_to_emotion` → mapping baru).

### P3 — Visual: FER2013-only → ViT multi-dataset

- ONNX sudah tersedia di `onnx-community/vit-face-emotion-recognition-ONNX` (hasil konversi otomatis model yang sama): pakai `onnx/model.onnx` (fp32) sebagai default; varian `onnx/model_int8.onnx` (87 MB) dipertimbangkan bila RAM/latensi bermasalah. Registry menaut langsung ke repo tersebut — tidak perlu konversi/hosting.
- Sesuaikan di [`visual.rs`](src-tauri/src/analysis/visual.rs):
  - Urutan label dari `id2label` model baru (verifikasi P0; diperkirakan Anger/Disgust/Fear/Happiness/Neutral/Sadness/Surprise).
  - Normalisasi sesuai preprocessing model baru (kemungkinan ImageNet mean/std, bukan 0,5 generik seperti model sekarang — verifikasi P0 adalah gerbangnya).
  - Pertahankan kalibrasi anti-false-angry (`<0.28 → Neutral`, Angry ≥0,42 & margin ≥0,10) dulu; setelah smoke test, amati distribusi skor dari cache emosi/inspektor dan sesuaikan hanya bila distribusi jelas bergeser.
- Registry: `visual` → `visual_m2.onnx`, URL aset release.

### P4 — Audio: AST + mel manual → Dasheng-base

- Export: bungkus encoder Dasheng-base + head classifier AudioSet resmi (LayerNorm → Linear 527 → sigmoid, sesuai snippet resmi Dasheng) dari checkpoint Zenodo `dasheng_audioset_mAP497.pt`; `torch.onnx.export` dengan dynamic axes batch/time; verifikasi numerik vs PyTorch pada wav contoh (toleransi kecil) sebelum di-host sebagai `audio_m2.onnx`.
- Tulis ulang [`audio.rs`](src-tauri/src/analysis/audio.rs):
  - Baca WAV 16 kHz mono (kode baca/resample yang ada dipertahankan), potong per **1 detik** waveform (selaras bucket fusion), inference, sigmoid.
  - Mapping indeks AudioSet → emosi tetap persis seperti sekarang (`map_audioset_to_emotion` tidak berubah), threshold 0,15 tetap.
  - Hapus kode mel filterbank/Hann/FFT manual + test-nya (`build_mel_filterbank`, `test_build_mel_filterbank`).
- Registry: `audio` → `audio_m2.onnx`, URL aset release.
- Interim opsional bila export terhambat: ganti file AST ke varian int8 `onnx-community` (±90 MB) tanpa mengubah kode — keputusan di tengah fase, bukan default.

### P5 — Text: MiniLM tanaos → thymos-26m

- Registry: `text` → file ONNX int8 thymos (28 MB), `text_tokenizer` → tokenizer XLM-R repo yang sama (verifikasi `tokenizer.json` dapat dimuat `tokenizers` crate di P0; fallback ke `Horizon-Labs/multilingual-emotions-small`).
- [`text.rs`](src-tauri/src/analysis/text.rs):
  - Input tetap `input_ids`/`attention_mask` (+`token_type_ids` bila ada — kode deteksi yang ada sudah adaptif).
  - Output 28 logit sigmoid (multi-label) → fungsi baru `map_goemotions_to_emotion(probs)` dengan grouping Ekman (acuan mapping GoEmotions paper / `ekman_mapping.json` Horizon-Labs):
    - **Angry**: anger, annoyance, disapproval, disgust
    - **Happy**: joy, amusement, excitement, optimism, love, gratitude, relief, pride, admiration, approval, desire, caring
    - **Fear**: fear, nervousness
    - **Sad**: sadness, grief, remorse, embarrassment
    - **Shock**: surprise, realization
    - **Confused**: confusion
    - **Neutral**: neutral (curiosity dll. → lewati)
  - Skor segmen = probabilitas maks per grup; ambang pencatatan 0,35 dipertahankan; `max_tokens` chunking 512 → 128 (konteks model).
  - `load_transcript_segments` (§4.61) tidak berubah.
- Update test mapping teks.

### P6 — Pembersihan & dokumentasi

- File model lama di disk pengguna menjadi yatim karena registry kini menunjuk file baru dengan ID yang sama — diterima; file lama dapat dihapus manual dari folder models bila diinginkan.
- Hapus dependensi tak terpakai (`rustface`), update daftar model di `AGENTS.md` per fase (§4.62 dst.), hapus dokumen plan ini saat semua fase selesai.
- Frontend: tidak ada perubahan yang direncanakan (ModelsSection dinamis dari backend, §4.40). Bila teks bantuan menyebut nama model tertentu, sesuaikan seperlunya dengan token daisyUI & `rounded-none` (aturan UI_DESIGN).

## 4. Verifikasi (pengganti benchmark manual — keputusan pengguna)

Per fase:
- `cargo check` bersih; `cargo test --lib` hijau (test mapping baru/diperbarui; target ≥19 test).
- `bun run build` hanya bila frontend tersentuh.

Final (semua fase):
- `bun tauri dev` smoke: bersihkan cache emosi lama (Settings → Database → clear cache) lalu render 1 segmen yang sudah dikenal (mis. `JxBIAOU6ylM` segmen 1).
- Periksa lewat **Inspektor Efek Library** (§4.59) dan log: `text` kini non-kosong, kelas voice baru (fear/shock) mungkin muncul, distribusi skor tidak lagi mentok di pola lama, tidak ada `analyzer failed` baru (fallback DirectML→CPU tetap dapat diterima), dan efek terjadwal pada momen kuat.
- Uji 2 job konkuren tetap berjalan tanpa OOM baru.

## 5. Risiko & Rollback

| Risiko | Mitigasi |
|---|---|
| IO/graph ONNX kandidat berbeda dari ekspektasi | Gerbang P0: inspeksi graph sebelum kode ditulis. |
| Lisensi emotion2vec tidak jelas untuk penautan | Keputusan P0; opsi: tetap unduh dari upstream komunitas (sama seperti pola model sekarang) atau tunda P2. |
| Export Dasheng/visual menghasilkan ONNX yang lambat di DirectML | Fallback CPU sudah ada di `OnnxModelManager`; ukur di smoke test; bila lambat, pakai int8 atau tunda fase itu saja. |
| Tokenizer thymos (SentencePiece) tidak kompatibel dengan crate `tokenizers` | Fallback registry ke `Horizon-Labs/multilingual-emotions-small` (sudah ada ONNX + tokenizer.json). |
| Model baru lebih buruk di domain gaming | Rollback per fase cukup revert 1 commit (registry + analyzer) — tiap fase di-commit terpisah. Cache versi 2 tetap valid untuk model lama bila versi dinaikkan lagi saat rollback (naikkan konstanta bila perlu). |
| Upload aset `models-v1` butuh aksi operator | File ONNX hasil export dihasilkan di mesin dev; upload via `gh release create models-v1` / `upload` oleh operator dengan akses repo, sebelum URL registry diarahkan ke sana. |

## 6. Estimasi Urutan Kerja

P0 (fondasi+verifikasi) → P1 YuNet → P2 voice → P5 text (kecil, independen) → P3 visual (konversi+hosting) → P4 Dasheng (export+hosting+rewrite) → P6. Setiap fase: implementasi → test → commit terpisah → push.
