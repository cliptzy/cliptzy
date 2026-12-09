<template>
  <div class="bg-base-100 border border-neutral p-6 flex flex-col gap-5 rounded-none">
    <div class="flex items-center justify-between">
      <h2 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2">
        <IconDatabase class="w-5 h-5" /> Database
      </h2>
      <CButton variant="ghost" size="sm" :loading="loading" @click="refresh">Refresh</CButton>
    </div>

    <p class="text-xs text-secondary">
      Semua konfigurasi, aset, cache, dan riwayat tersimpan terpusat di SQLite.
      File media (MP3/MP4) tetap di folder aset; database hanya menyimpan path & metadata.
    </p>

    <div v-if="info" class="bg-base-200 border border-neutral p-3 rounded-none flex flex-col gap-1">
      <span class="text-[10px] uppercase font-bold text-secondary tracking-wider">Lokasi database</span>
      <span class="font-mono text-xs text-base-content break-all">{{ info.path }}</span>
      <span class="font-mono text-xs text-secondary">{{ formatSize(info.size_bytes) }}</span>
    </div>

    <div v-if="tables.length" class="flex flex-col gap-1">
      <span class="text-[10px] uppercase font-bold text-secondary tracking-wider">Tabel</span>
      <div
        v-for="table in tables"
        :key="table.name"
        class="flex items-center justify-between bg-base-200/50 border border-neutral px-3 py-2 rounded-none"
      >
        <span class="text-xs font-bold text-base-content font-mono">{{ table.name }}</span>
        <span class="text-xs text-secondary font-mono">{{ table.count }} baris</span>
      </div>
    </div>

    <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
      <CButton size="sm" :loading="busy" @click="onExport">Export Database</CButton>
      <CButton variant="secondary" size="sm" :loading="busy" @click="onImport">Import Database</CButton>
      <CButton variant="secondary" size="sm" :loading="busy" @click="onVacuum">Vacuum (Optimalkan)</CButton>
      <CButton variant="danger-soft" size="sm" :loading="busy" @click="onClearCache">Bersihkan Cache</CButton>
    </div>

    <p class="text-[10px] text-secondary">
      Export membuat salinan penuh database. Import mengganti seluruh isi database saat ini —
      export dulu untuk cadangan.
    </p>

    <div class="border-t border-neutral pt-4 flex flex-col gap-2">
      <div class="flex flex-col">
        <span class="text-sm font-bold text-base-content">Bersihkan Data</span>
        <span class="text-[10px] text-secondary">
          Hapus cache/data yang memengaruhi hasil klip. Tombol Hapus perlu diklik dua kali
          (konfirmasi) dan otomatis batal setelah 3 detik.
        </span>
      </div>

      <div
        v-for="row in purgeRows"
        :key="row.target"
        class="flex items-center justify-between gap-3 bg-base-200/50 border border-neutral px-3 py-2 rounded-none"
      >
        <div class="flex flex-col">
          <span class="text-xs font-bold text-base-content">{{ row.label }}</span>
          <span class="text-[10px] text-secondary">{{ row.description }}</span>
        </div>
        <CButton
          :variant="armed === row.target ? 'danger-soft' : 'secondary'"
          size="xs"
          :loading="purging === row.target"
          :disabled="busy && purging !== row.target"
          @click="onPurge(row.target)"
        >
          {{ armed === row.target ? "Yakin?" : "Hapus" }}
        </CButton>
      </div>
    </div>

    <div class="border-t border-neutral pt-4 flex flex-col gap-2">
      <div class="flex items-center justify-between gap-3">
        <div class="flex flex-col">
          <span class="text-sm font-bold text-base-content">Level Log</span>
          <span class="text-[10px] text-secondary">
            Berlaku langsung tanpa restart. File: logs/cliptzy.log (rotasi 5 MB × 5).
          </span>
        </div>
        <select
          v-model="logLevel"
          class="bg-base-200 border border-neutral rounded-none px-2 py-1.5 text-xs text-base-content"
          @change="onLevelChange"
        >
          <option value="error">Error</option>
          <option value="warn">Warning</option>
          <option value="info">Info</option>
          <option value="debug">Debug</option>
          <option value="trace">Trace</option>
        </select>
      </div>
      <CButton variant="ghost" size="xs" @click="openLogsFolder">Buka Folder Log</CButton>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import IconDatabase from "~icons/lucide/database";
import { useAppStore } from "../../stores/app";
import {
  clearCache,
  databaseInfo,
  exportDatabase,
  importDatabase,
  listTables,
  purgeData,
  vacuumDatabase,
  type DatabaseInfo,
  type TableInfo,
} from "../../composables/useDatabase";

const appStore = useAppStore();
const info = ref<DatabaseInfo | null>(null);
const tables = ref<TableInfo[]>([]);
const loading = ref(false);
const busy = ref(false);
const logLevel = ref("info");

const onLevelChange = async () => {
  try {
    await invoke("set_log_level", { level: logLevel.value });
    appStore.addToast({
      title: "Level log diubah",
      message: `Sekarang: ${logLevel.value}`,
      type: "success",
    });
  } catch (error) {
    appStore.addToast({ title: "Gagal mengubah level", message: String(error), type: "error" });
  }
};

const openLogsFolder = async () => {
  try {
    await invoke("open_logs_folder");
  } catch (error) {
    appStore.addToast({ title: "Gagal membuka folder log", message: String(error), type: "error" });
  }
};

const refresh = async () => {
  loading.value = true;
  try {
    [info.value, tables.value] = await Promise.all([databaseInfo(), listTables()]);
  } catch (error) {
    appStore.addToast({ title: "Gagal memuat database", message: String(error), type: "error" });
  } finally {
    loading.value = false;
  }
};

const onExport = async () => {
  const destination = await save({
    title: "Export Database Cliptzy",
    defaultPath: "cliptzy-backup.sqlite3",
    filters: [{ name: "SQLite", extensions: ["sqlite3"] }],
  });
  if (!destination) return;
  busy.value = true;
  try {
    await exportDatabase(destination);
    appStore.addToast({ title: "Database diexport", message: destination, type: "success" });
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Export gagal", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

const onImport = async () => {
  const selected = await open({
    title: "Pilih Database untuk Diimport",
    multiple: false,
    filters: [{ name: "SQLite", extensions: ["sqlite3"] }],
  });
  if (!selected || typeof selected !== "string") return;
  busy.value = true;
  try {
    await importDatabase(selected);
    appStore.addToast({ title: "Database diimport", message: "Restart aplikasi disarankan.", type: "success" });
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Import gagal", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

const onVacuum = async () => {
  busy.value = true;
  try {
    await vacuumDatabase();
    appStore.addToast({ title: "Vacuum selesai", message: "Database dioptimalkan.", type: "success" });
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Vacuum gagal", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

const onClearCache = async () => {
  busy.value = true;
  try {
    const removed = await clearCache();
    appStore.addToast({
      title: "Cache dibersihkan",
      message: `${removed} entri dihapus.`,
      type: "success",
    });
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal membersihkan cache", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

// --- Bersihkan Data (konfirmasi dua klik) ---
const purgeRows = [
  {
    target: "transcripts",
    label: "Cache Transkrip (Whisper)",
    description: "Subtitle & emosi teks dihitung ulang saat render berikutnya.",
  },
  {
    target: "emotions",
    label: "Cache Emosi & Jadwal Efek",
    description: "Analisis emosi, skor fusion, serta SFX/VFX terjadwal dibuat ulang.",
  },
  {
    target: "search_cache",
    label: "Cache Pencarian Aset",
    description: "Hasil pencarian MyInstants/VFX diambil ulang dari internet.",
  },
  {
    target: "pipeline_cache",
    label: "Semua Cache Pipeline",
    description: "Mencakup transkrip, emosi, dan sinkronisasi restreamer.",
  },
  {
    target: "jobs",
    label: "Riwayat Job",
    description: "Daftar aktivitas di Dashboard/Library. Output klip tidak terhapus.",
  },
  {
    target: "render_queue",
    label: "Antrean Render Selesai",
    description: "Job selesai/gagal/batal beserta log-nya. Job aktif dipertahankan.",
  },
  {
    target: "download_queue",
    label: "Riwayat Unduhan Aset",
    description: "Catatan unduhan SFX/VFX. File aset tetap ada.",
  },
] as const;

const armed = ref<string | null>(null);
const purging = ref<string | null>(null);
let armedTimer: ReturnType<typeof setTimeout> | undefined;

const onPurge = async (target: string) => {
  if (armed.value !== target) {
    armed.value = target;
    clearTimeout(armedTimer);
    armedTimer = setTimeout(() => (armed.value = null), 3000);
    return;
  }
  clearTimeout(armedTimer);
  armed.value = null;
  purging.value = target;
  try {
    const removed = await purgeData(target);
    appStore.addToast({
      title: "Data dibersihkan",
      message: `${removed} baris dihapus.`,
      type: "success",
    });
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal membersihkan data", message: String(error), type: "error" });
  } finally {
    purging.value = null;
  }
};

const formatSize = (bytes: number) =>
  bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

onMounted(async () => {
  await refresh();
  try {
    logLevel.value = await invoke<string>("get_log_level");
  } catch {
    logLevel.value = "info";
  }
});
</script>
