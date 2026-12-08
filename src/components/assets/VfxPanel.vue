<template>
  <div class="flex flex-col gap-4">
    <div class="flex items-center justify-between">
      <div>
        <h2 class="text-lg font-black tracking-wide text-base-content">VFX</h2>
        <p class="text-xs text-secondary">
          Efek video greenscreen & filter kamera bawaan.
        </p>
      </div>
      <div class="flex gap-2">
        <CButton variant="ghost" size="sm" @click="refresh">Refresh</CButton>
        <CButton size="sm" :loading="busy" @click="importFile">Import VFX</CButton>
      </div>
    </div>

    <div class="bg-base-200 border border-neutral p-4 rounded-none flex items-center justify-between gap-4">
      <div class="flex flex-col">
        <span class="text-sm font-bold text-base-content">Filter Bawaan FFmpeg</span>
        <span class="text-[10px] text-secondary">
          {{ builtin.length }} efek kamera tanpa file aset (screen shake, flash, B&W, dll).
        </span>
      </div>
      <CToggle v-model="settings.config.ai.use_builtin_fx" />
    </div>

    <div v-if="builtin.length" class="grid grid-cols-1 md:grid-cols-2 gap-2">
      <div
        v-for="item in builtin"
        :key="item.id"
        class="bg-base-200/50 border border-neutral p-2 rounded-none"
      >
        <span class="text-xs font-bold text-base-content">{{ item.name }}</span>
      </div>
    </div>

    <div class="text-[10px] uppercase font-bold text-secondary tracking-wider mt-2">
      Efek File ({{ files.length }})
    </div>

    <div v-if="files.length" class="flex flex-col gap-1">
      <div
        v-for="item in files"
        :key="item.id"
        class="flex items-center justify-between bg-base-200 border border-neutral px-3 py-2 rounded-none gap-3"
      >
        <div class="flex flex-col min-w-0">
          <span class="text-xs font-bold text-base-content truncate">{{ item.name }}</span>
          <span class="text-[10px] text-secondary font-mono">
            {{ item.exists ? "Terpasang" : "Belum diunduh" }} · {{ item.duration_sec?.toFixed(1) ?? "-" }}s
          </span>
        </div>
        <div class="flex items-center gap-2">
          <CToggle
            :model-value="item.enabled"
            :disabled="!item.exists"
            @update:model-value="(v: boolean) => toggleItem(item, v)"
          />
          <CButton variant="danger-soft" size="icon-xs" :disabled="busy" @click="remove(item)">
            <IconTrash2 class="w-3.5 h-3.5" />
          </CButton>
        </div>
      </div>
    </div>
    <div v-else class="border border-dashed border-neutral p-8 text-center text-xs text-secondary rounded-none">
      Katalog VFX bawaan belum ada di disk. Import file .mp4 untuk menambah.
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import IconTrash2 from "~icons/lucide/trash-2";
import { useAppStore } from "../../stores/app";
import { useSettingsStore } from "../../stores/settings";
import {
  deleteAsset,
  importAsset,
  listAssets,
  toggleAsset,
  type AssetItem,
} from "../../composables/useAssets";

const appStore = useAppStore();
const settings = useSettingsStore();
const items = ref<AssetItem[]>([]);
const busy = ref(false);

const builtin = computed(() => items.value.filter((i) => i.builtin));
const files = computed(() => items.value.filter((i) => !i.builtin));

const refresh = async () => {
  try {
    items.value = await listAssets("vfx");
  } catch (error) {
    appStore.addToast({ title: "Gagal memuat VFX", message: String(error), type: "error" });
  }
};

const importFile = async () => {
  const selected = await open({
    title: "Pilih Video VFX (greenscreen)",
    multiple: false,
    filters: [{ name: "Video", extensions: ["mp4", "mov", "webm"] }],
  });
  if (!selected || typeof selected !== "string") return;
  busy.value = true;
  try {
    await importAsset("vfx", selected);
    await refresh();
    appStore.addToast({ title: "VFX diimport", message: "Efek siap dipakai.", type: "success" });
  } catch (error) {
    appStore.addToast({ title: "Gagal import", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

const remove = async (item: AssetItem) => {
  busy.value = true;
  try {
    await deleteAsset("vfx", item.id);
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal hapus", message: String(error), type: "error" });
  } finally {
    busy.value = false;
  }
};

const toggleItem = async (item: AssetItem, enabled: boolean) => {
  try {
    await toggleAsset("vfx", item.id, enabled);
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal mengubah", message: String(error), type: "error" });
  }
};

onMounted(refresh);
</script>
