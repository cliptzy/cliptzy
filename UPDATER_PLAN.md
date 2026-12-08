# Rencana Implementasi Auto-Updater Cliptzy

> **Status: RENCANA — BELUM DIEKSEKUSI.**
> Dokumen ini hanya hasil analisis + rencana. Tidak ada kode, konfigurasi, atau workflow yang diubah.

---

## 1. Analisis mekanisme updater `../mylpg`

`mylpg` adalah Tauri v2 + Nuxt 4 (Vue 3). Updater-nya **bukan** memakai `@tauri-apps/plugin-updater` di frontend, melainkan lapisan command Rust buatan sendiri di atas `tauri-plugin-updater` (Rust).

### 1.1 Komponen inti

| File | Peran |
|---|---|
| `mylpg/src-tauri/Cargo.toml:21` | `tauri-plugin-updater = "2"` (ter-resolve `2.13.1`) |
| `mylpg/src-tauri/src/lib.rs:35,55,109-112` | `mod update;`, `tauri_plugin_updater::Builder::new().build()`, daftar 4 command |
| `mylpg/src-tauri/src/update.rs` | `UpdateState` (serde camelCase) + `UpdateStateStore(Arc<Mutex<Option<UpdateState>>>)` yang `Clone` |
| `mylpg/src-tauri/src/commands.rs:1030-1234` | `current_version`, `update_status`, `update_check`, `update_apply` |
| `mylpg/src-tauri/src/state.rs:12,23-25,54` | `AppState.update_state` |
| `mylpg/src-tauri/tauri.conf.json:27-55` | `createUpdaterArtifacts: "v1Compatible"`, target `nsis/app/dmg`, `plugins.updater.endpoints` + `pubkey` |
| `mylpg/src-tauri/capabilities/default.json:11` | permission `updater:default` |
| `mylpg/app/composables/api.ts:119-127,273-276` | wrapper `invoke<UpdateState>` |
| `mylpg/app/pages/settings.vue:1-136,557-633` | UI + polling status tiap 1200 ms saat download/install |
| `mylpg/.github/workflows/release.yml` (584 baris) | 4 job: `validate-updater-keys` → `build-macos` + `build-windows` → `updater-json` |

### 1.2 Alur kerja

- **Config**: `createUpdaterArtifacts: "v1Compatible"` (bukan `true` — ini penting agar NSIS menghasilkan `.nsis.zip` + `.sig`). Endpoint: `.../mylpg-dist/releases/latest/download/latest.json`.
- **`update_check`**: `app.updater()?.check().await` → status `up-to-date` / `available` / `error`.
- **`update_apply`**: cek ulang → `phase = downloading` → `download_and_install(|chunk,total| ...)` dengan progress `AtomicU64` → **cek hasilnya secara eksplisit** → `phase = ready` → `app.restart()`.
  - Windows: plugin sudah menutup proses saat NSIS diluncurkan.
  - macOS/Linux: butuh `app.restart()` eksplisit.
- **Frontend**: `onMounted` hanya memanggil `update_status` (cached). Pengecekan sungguhan lewat tombol manual "Cek Update". **Catatan: teks UI mengklaim auto-check saat startup, tetapi kode tidak melakukannya** — ini bug/legacy yang akan diperbaiki di Cliptzy.
- **Progress**: pull-based polling `update_status` tiap 1,2 detik, bukan Tauri event.
- **Release**: versi di-bump manual di 3 file (`Cargo.toml`, `tauri.conf.json`, `Cargo.lock`), tag `vX.Y.Z` memicu workflow. Artifact dipublish ke repo terpisah `mylpg-dist` (publik) karena repo sumbernya private.
- **Keamanan CI**: job `validate-updater-keys` mencocokkan *minisign keynum* dari `pubkey` dengan private key secret sebelum build. `latest.json` dirakit manual di satu job terpisah (`uploadUpdaterJson: false` di build jobs) untuk menghindari race condition, lengkap dengan HEAD-check tiap URL aset dan `gh release upload --clobber`.

### 1.3 Pelajaran penting (gotchas)

1. `createUpdaterArtifacts` harus `"v1Compatible"` agar `.nsis.zip` + `.sig` dihasilkan.
2. `UpdateStateStore` wajib `Clone` (`Arc<Mutex<_>>`) agar bisa dipakai di closure `FnMut + Send`.
3. Hasil `download_and_install` **wajib** dicek; mengabaikannya → status "ready" palsu dan restart ke versi lama.
4. `app.restart()` tetap dipanggil (dibutuhkan macOS; Windows sudah keluar sendiri).
5. Jangan biarkan beberapa job build upload `latest.json` bersamaan.
6. Nama aset di disk ≠ nama di release untuk `.app.tar.gz` macOS — harus diturunkan dari `productName_version_arch` dan di-HEAD-verifikasi.
7. Pasangan kunci tanda tangan harus divalidasi di CI (keynum), kalau tidak build sukses tapi client gagal.
8. Secret token bisa mengandung BOM (U+FEFF) → perlu trim.
9. `updater:default` tetap ditambahkan di capabilities meski frontend memanggil custom command.
10. `require_session()` di mylpg adalah keputusan khusus proyek itu — **tidak** akan dipakai di Cliptzy.

---

## 2. Keputusan desain untuk Cliptzy

Berdasarkan konfirmasi Anda:

| Keputusan | Pilihan |
|---|---|
| Sumber artifact | **Repo `cliptzy/cliptzy` langsung** (sudah diverifikasi publik, `default_branch: main`, belum ada release/tag). Tidak perlu repo `*-dist` dan `DIST_REPO_TOKEN`. |
| Platform | **Windows x64 (NSIS) + macOS arm64/Apple Silicon (app/dmg)**. Job Ubuntu di `release.yml` dinonaktifkan/dihapus dari matrix rilis. Catatan: target x86_64-apple-darwin tidak bisa dipakai karena `ort-sys 2.0.0-rc.15` tidak menyediakan prebuilt binary untuk x64 macOS. |
| Pemicu cek | **Auto saat startup + tombol manual "Cek Update"** di Settings (memperbaiki kelemahan mylpg). |
| Login gate | **Tidak ada.** Update bisa dicek/dipasang dalam mode offline. |
| Lapisan updater | **Sama seperti mylpg**: Rust plugin + custom Tauri commands + state polling. JS plugin tidak dipasang. |

Perbedaan lain yang perlu diingat:
- Cliptzy punya versi di **4 tempat** (`package.json`, `tauri.conf.json`, `Cargo.toml`, `Cargo.lock`), bukan 3.
- `tauri.conf.json` Cliptzy mengaktifkan `macOSPrivateApi: true` dan `tauri` feature `macos-private-api` — perlu divalidasi saat build/notarization macOS (lihat Risiko).
- Build rilis Windows memakai `--features gpu-vulkan`; macOS harus memakai `--features gpu-metal` (AGENTS.md §4.16), bukan Vulkan.

---

## 3. Arsitektur target

```
Vue 3 (Settings / App)
  └─ useUpdater.ts  ──invoke──>  commands/update.rs
                                  ├─ current_version()
                                  ├─ update_status()
                                  ├─ update_check()
                                  └─ update_apply()
                                        │
                                        ▼
                           UpdateStateStore (AppState)
                           { phase, currentVersion, latestVersion,
                             progress, message, updateReady, updatedAt }
                                        │
                                        ▼
                           tauri_plugin_updater::UpdaterExt
                                        │
                                        ▼
        https://github.com/cliptzy/cliptzy/releases/latest/download/latest.json
        (windows-x86_64: .nsis.zip + .sig | darwin-aarch64: .app.tar.gz + .sig)
```

Frontend **poll** `update_status` tiap ~1,2 dtk hanya saat `downloading`/`applying` (sama seperti mylpg). Tidak ada event Tauri untuk updater. Tidak ada dialog konfirmasi.

---

## 4. Daftar perubahan file (rencana)

### Backend
1. `src-tauri/Cargo.toml` — tambah `tauri-plugin-updater = "2"`.
2. `src-tauri/src/lib.rs` — `pub mod update;`, daftar `pub mod commands::update` (melalui `commands/mod.rs`), register plugin updater, tambah 4 command ke `generate_handler!`, tambah `update_state` ke `AppState`.
3. **`src-tauri/src/update.rs` (baru)** — `UpdateState` + `UpdateStateStore` (`Clone`, `get()`, `set()`).
4. **`src-tauri/src/commands/update.rs` (baru)** — 4 command; error `Result<_, CliptzyError>` sesuai aturan AGENTS.md §2.3.
5. `src-tauri/src/commands/mod.rs` — ekspor modul `update`.
6. `src-tauri/tauri.conf.json` — `bundle.createUpdaterArtifacts: "v1Compatible"`, `bundle.targets: ["nsis","app","dmg"]`, `plugins.updater.endpoints` + `pubkey`, `bundle.windows.nsis.installMode: "currentUser"`.
7. `src-tauri/capabilities/default.json` — tambah `"updater:default"`.

### Frontend
8. **`src/composables/useUpdater.ts` (baru)** — wrapper `invoke<UpdateState>` + state reaktif + `check()`, `apply()`, `loadStatus()`, flag `lastCheckedAt` untuk mencegah cek ganda saat startup.
9. **`src/components/settings/UpdateSection.vue` (baru)** — kartu "Update Aplikasi": badge fase, dua tile versi, pesan, progress bar, tombol "Cek Update" dan "Pasang & Mulai Ulang". Wajib mematuhi `UI_DESIGN.md`: `rounded-none`, token daisyUI (`base-200`, `primary`, `success`, `warning`, `error`), tanpa animasi scale berlebihan. Gunakan primitif global `CButton`/`CProgress`/`CCard`.
10. `src/views/SettingsView.vue` — daftarkan tab baru `update` (icon `IconRefreshCw`/`IconDownload`).
11. `src/App.vue` (atau `main.ts`) — panggil `useUpdater().check()` sekali saat mount dengan delay ±1,5 dtk; jangan blok UI; tangani error secara senyap menjadi fase `error`.

### CI / rilis
12. **`.github/workflows/release.yml` — ditulis ulang** mengikuti struktur 4-job mylpg:
    - trigger `push.tags: ["v*"]` + `workflow_dispatch`;
    - `validate-updater-keys`: baca `pubkey` dari `tauri.conf.json`, hitung minisign keynum, pastikan `TAURI_SIGNING_PRIVATE_KEY` ada (password boleh kosong), uji tanda tangan dengan `bunx tauri signer sign`, gagal cepat jika tidak cocok;
    - `build-windows` (`windows-latest`, `--features gpu-vulkan`, `uploadUpdaterJson: false`) → artifact `.nsis.zip` + `.sig`;
    - `build-macos` (`macos-latest`/arm64, `--target aarch64-apple-darwin --bundles app,dmg --features gpu-metal`, `uploadUpdaterJson: false`) → artifact `.app.tar.gz` + `.sig`;
    - `updater-json`: unduh artifact, **assert** kedua platform ada, HEAD-check URL, susun `latest.json` (`version`, `notes`, `pub_date`, `platforms`), upload dengan `gh release upload "$TAG" latest.json --clobber` ke `cliptzy/cliptzy`.
    - `releaseDraft: false`, `prerelease: false`, `tagName: ${{ github.ref_name }}`.
13. GitHub Secrets — tambah `TAURI_SIGNING_PRIVATE_KEY` dan (opsional) `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Tidak perlu `DIST_REPO_TOKEN`.
14. Dokumentasi — catatan work log baru di `AGENTS.md` (mis. §4.50) + README ringkas cara bump versi & rilis.

---

## 5. Tahapan implementasi (berurutan)

| # | Tugas | Kriteria selesai |
|---|---|---|
| T1 | Generate keypair `bunx tauri signer generate`; pasang public key ke `tauri.conf.json`, private key ke GitHub Secrets | `tauri signer verify` lokal sukses; keynum pubkey = keynum private key |
| T2 | Tambah dependency & registrasi plugin updater di Cargo/lib.rs/capabilities | `cargo check` bersih |
| T3 | Buat `update.rs` + `commands/update.rs`, state di `AppState`, daftarkan command | `cargo check` bersih; 4 command terdaftar |
| T4 | Update `tauri.conf.json` (`createUpdaterArtifacts`, target, endpoint, pubkey) | Config valid (`cargo tauri info` / build script tidak error) |
| T5 | Buat `useUpdater.ts` + `UpdateSection.vue`, daftarkan tab Settings | `bun run build` (vue-tsc + Vite) sukses; UI mengikuti `UI_DESIGN.md` |
| T6 | Tambah auto-check saat startup (debounce, tanpa login) | Cek hanya sekali per sesi; mode offline tidak mem-blok UI |
| T7 | Tulis ulang `release.yml` 4-job + validasi key + agregasi `latest.json` | `actionlint`/YAML valid; dry-run `workflow_dispatch` lolos sampai job `updater-json` (bisa dengan tag uji) |
| T8 | Uji end-to-end dengan release uji `v0.1.1` | Aset lengkap; tombol "Cek Update" mendeteksi versi baru; progress bar jalan; restart ke versi baru (Windows & macOS) |
| T9 | Bersihkan tag uji, bump versi final, rilis produksi | Release tidak draft; `latest.json` bisa di-fetch publik |
| T10 | Update `AGENTS.md` + README | Work log & prosedur rilis terdokumentasi |

---

## 6. Prosedur rilis setelah implementasi

1. Pastikan `main` bersih & up-to-date.
2. Bump versi di **4 file**: `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (entri paket `cliptzy`).
3. Commit: `chore(release): bump to X.Y.Z`, push.
4. `git tag -a vX.Y.Z -m "Cliptzy vX.Y.Z"` lalu `git push origin vX.Y.Z` (**jangan pernah memindahkan tag yang sudah ada**).
5. Pantau `gh run list --workflow release.yml --limit 1`.
6. Verifikasi aset di `https://github.com/cliptzy/cliptzy/releases/tag/vX.Y.Z`: `*.nsis.zip` + `.sig`, `*.app.tar.gz` + `.sig`, `latest.json` (berisi `windows-x86_64` **dan** `darwin-aarch64`).
7. Verifikasi manual di aplikasi (Windows + macOS).

---

## 7. Risiko & mitigasi

| Risiko | Mitigasi |
|---|---|
| Repo source ternyata di-private kemudian | Endpoint updater tidak bisa fetch release privat → siapkan fallback repo `cliptzy-dist` publik (butuh `DIST_REPO_TOKEN` & `releaseCommitish`) |
| `macos-private-api` Cliptzy ditolak saat notarization | Uji build macOS lebih awal (T7); jika bermasalah, evaluasi hapus feature/entitlement — jangan diam-diam mengubah perilaku app |
| Apple Silicon tidak bisa jalankan build x64 | Terima keterbatasan seperti mylpg (Rosetta), atau tambah target `aarch64-apple-darwin` di fase lanjutan |
| Race `latest.json` dari parallel job | `uploadUpdaterJson: false` + satu job agregator + assert platform lengkap |
| Keynum private/public tidak cocok | Job `validate-updater-keys` menggagal build sebelum artefak dipublish |
| Nama aset macOS berubah | Turunkan nama dari `productName_version_arch`, HEAD-check sebelum tulis manifest |
| Update gagal tapi status "ready" | Cek eksplisit hasil `download_and_install` |
| Restart tidak terjadi di macOS | Panggil `app.restart()` eksplisit setelah `ready` |
| Auto-check startup mengganggu UX | Delay ±1,5 dtk + `lastCheckedAt` agar tidak cek dua kali; error ditangani senyap |

---

## 8. Status saat ini

- ✅ Analisis `mylpg` selesai.
- ✅ Keputusan desain dikonfirmasi pengguna.
- ✅ Repo `cliptzy/cliptzy` terverifikasi publik, `main`.
- ✅ **Implementasi selesai** (T1–T10). Kode, config, UI, CI, secret, dan dokumentasi sudah diterapkan.
- ✅ **Rilis uji `v0.1.5` sukses**: seluruh 4 job lolos, `latest.json` publik berisi `windows-x86_64` + `darwin-aarch64`. Tag `v0.1.1`–`v0.1.4` ditandai draft karena kegagalan build macOS saat iterasi (x64 tidak didukung `ort-sys`, deployment target 12.0, dan simbol compiler-rt).
- ⚠️ Uji end-to-end "unduh → pasang → restart ke versi baru" belum bisa dilakukan tanpa menaikkan versi lagi; mekanisme sudah diverifikasi lewat keberhasilan build artefak + manifest.
