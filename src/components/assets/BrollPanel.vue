<template>
  <div class="flex flex-col gap-4">
    <div class="flex items-center justify-between">
      <div>
        <h2 class="text-lg font-black tracking-wide text-base-content">B-Roll</h2>
        <p class="text-xs text-secondary">
          Video latar acak untuk mode crop Split B-roll.
        </p>
      </div>
      <CButton variant="ghost" size="sm" @click="refresh">Refresh</CButton>
    </div>

    <div class="flex items-center justify-between bg-base-200 border border-neutral px-3 py-2 rounded-none">
      <div class="flex flex-col">
        <span class="text-sm font-bold text-base-content">Aset B-Roll saat render</span>
        <span class="text-[10px] text-secondary">Video latar acak untuk mode Split B-Roll. Nonaktif = mode itu jatuh ke crop default.</span>
      </div>
      <CToggle v-model="settings.config.ai.use_broll" />
    </div>

    <div class="flex flex-wrap gap-2">
      <CButton size="sm" :loading="busy" @click="importFile">Import Video</CButton>
      <CButton variant="secondary" size="sm" @click="openFolder">Buka Folder</CButton>
    </div>

    <div v-if="items.length" class="flex flex-col gap-1">
      <div
        v-for="item in items"
        :key="item.id"
        class="flex items-center justify-between bg-base-200 border border-neutral px-3 py-2 rounded-none gap-3"
      >
        <div class="flex flex-col min-w-0">
          <span class="text-xs font-bold text-base-content truncate">{{ item.name }}</span>
          <span class="text-[10px] text-secondary font-mono">
            {{ formatSize(item.size_bytes) }}<template v-if="item.duration_sec"> · {{ item.duration_sec.toFixed(1) }}s</template>
          </span>
        </div>
        <CButton variant="danger-soft" size="icon-xs" :disabled="busy" @click="remove(item)">
          <IconTrash2 class="w-3.5 h-3.5" />
        </CButton>
      </div>
    </div>
    <div v-else class="border border-dashed border-neutral p-8 text-center text-xs text-secondary rounded-none">
      Belum ada aset B-roll. Import video untuk memulai.
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import IconTrash2 from "~icons/lucide/trash-2";
import { useAppStore } from "../../stores/app";
import { useSettingsStore } from "../../stores/settings";
import {
  deleteAsset,
  importAsset,
  listAssets,
  openAssetsFolder,
  type AssetItem,
} from "../../composables/useAssets";

const appStore = useAppStore();
const settings = useSettingsStore();
const items = ref<AssetItem[]>([]);
const busy = ref(false);

const refresh = async () => {
  try {
    items.value = await listAssets("broll");
  } catch (error) {
    appStore.addToast({ title: "Gagal memuat B-roll", message: String(error), type: "error" });
  }
};

const importFile = async () => {
  const selected = await open({
    title: "Pilih Video B-roll",
    multiple: false,
    filters: [{ name: "Video", extensions: ["mp4", "mov", "avi", "mkv", "webm"] }],
  });
  if (!selected || typeof selected !== "string") return;
  busy.value = true;
  try {
    await importAsset("broll", selected);
    await refresh();
    appStore.addToast({ title: "B-roll diimport", message: "Video siap dipakai.", type: "success" });
  } catch (error) {
    appStore.addToast({ title: "Gagal import", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

const remove = async (item: AssetItem) => {
  busy.value = true;
  try {
    await deleteAsset("broll", item.id);
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal hapus", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

const openFolder = () => openAssetsFolder("broll").catch((e) =>
  appStore.addToast({ title: "Gagal membuka folder", message: String(e), type: "error" }),
);

const formatSize = (bytes?: number | null) =>
  bytes == null ? "-" : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

onMounted(refresh);
</script>
