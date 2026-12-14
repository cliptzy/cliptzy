<template>
  <div class="flex flex-col gap-4">
    <div class="flex items-center justify-between">
      <div>
        <h2 class="text-lg font-black tracking-wide text-base-content">VFX</h2>
        <p class="text-xs text-secondary">
          Klip reaksi greenscreen & filter kamera bawaan.
        </p>
      </div>
      <div class="flex gap-2">
        <CButton variant="ghost" size="sm" @click="refresh">Refresh</CButton>
        <CButton size="sm" :loading="busy" @click="importFile">Import VFX</CButton>
      </div>
    </div>

    <!-- Pencarian & unduh massal -->
    <section class="border border-neutral bg-base-200/40 p-4 rounded-none flex flex-col gap-3">
      <div class="flex flex-col">
        <span class="text-sm font-black text-base-content">Cari Klip Reaksi</span>
        <span class="text-[10px] text-secondary">
          Sumber komunitas tanpa API key. Hasil di-cache 30 menit.
        </span>
      </div>
      <div class="flex flex-wrap gap-2">
        <input
          v-model="query"
          class="flex-1 min-w-[200px] bg-base-200 border border-neutral rounded-none px-3 py-2 text-xs text-base-content focus:outline-none focus:ring-1 focus:ring-primary"
          placeholder="Contoh: shocked, laugh, angry..."
          @keyup.enter="search(1)"
        />
        <CButton size="sm" :loading="searching" @click="search(1)">Cari</CButton>
      </div>
      <div class="flex flex-wrap items-center gap-1">
        <span class="text-[10px] text-secondary uppercase font-bold mr-1">Tag emosi:</span>
        <button
          v-for="emotion in draftEmotions"
          :key="emotion"
          class="text-[9px] px-1.5 py-0.5 bg-accent/20 text-accent rounded-none"
          @click="removeDraftEmotion(emotion)"
        >{{ emotion }} ×</button>
        <select
          class="text-[9px] bg-base-300 text-secondary border-none rounded-none px-1"
          value=""
          @change="(e: Event) => addDraftEmotion((e.target as HTMLSelectElement).value)"
        >
          <option value="" disabled>+ tag</option>
          <option v-for="opt in EMOTION_OPTIONS" :key="opt" :value="opt">{{ opt }}</option>
        </select>
      </div>
      <div v-if="results.length" class="flex flex-col gap-1 max-h-64 overflow-y-auto custom-scrollbar">
        <label
          v-for="item in results"
          :key="item.id"
          class="flex items-center gap-3 bg-base-200/50 border border-neutral px-3 py-2 rounded-none cursor-pointer hover:bg-base-300/50"
        >
          <input v-model="selected" type="checkbox" :value="item.id" class="accent-primary" />
          <span class="flex-1 text-xs text-base-content truncate">{{ item.name }}</span>
          <span class="text-[9px] text-secondary truncate max-w-[180px]">
            {{ item.tags.slice(0, 3).join(', ') }}
          </span>
        </label>
      </div>
      <div v-else-if="searched" class="text-xs text-secondary text-center py-3">
        Tidak ada hasil video. Coba kata kunci lain.
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <CButton variant="accent" size="sm" :loading="downloading" :disabled="!selected.length" @click="downloadSelected">
          Unduh {{ selected.length }} Terpilih
        </CButton>
        <CButton v-if="page > 1" variant="ghost" size="sm" @click="search(page - 1)">Sebelumnya</CButton>
        <CButton v-if="results.length >= 20" variant="ghost" size="sm" @click="search(page + 1)">Berikutnya</CButton>
      </div>
      <div v-if="downloadProgress" class="flex flex-col gap-1">
        <div class="flex justify-between text-[10px] font-bold text-base-content">
          <span>{{ downloadProgress.step }}</span>
          <span>{{ Math.round(downloadProgress.progress) }}%</span>
        </div>
        <CProgress heightClass="h-2" :progress="downloadProgress.progress" />
      </div>
      <p v-if="summary" class="text-[10px] text-secondary">
        {{ summary.downloaded }} diunduh · {{ summary.skipped }} dilewati · {{ summary.failed.length }} gagal.
      </p>
      <p class="text-[9px] text-secondary">
        Klip dari komunitas Reaction Meme Server. Periksa kembali warna key sebelum dipakai.
      </p>
    </section>

    <!-- Master toggle VFX -->
    <div class="bg-base-200 border border-neutral p-4 rounded-none flex items-center justify-between gap-4">
      <div class="flex flex-col">
        <span class="text-sm font-bold text-base-content">VFX Meme saat render</span>
        <span class="text-[10px] text-secondary">
          Klip reaksi greenscreen dipilih AI mengikuti momen lucu/kaget.
        </span>
      </div>
      <CToggle v-model="settings.config.ai.use_add_meme" />
    </div>

    <!-- Filter bawaan -->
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
        class="bg-base-200 border border-neutral px-3 py-2 rounded-none"
      >
        <div class="flex items-center justify-between gap-3">
          <div class="flex flex-col min-w-0">
            <span class="text-xs font-bold text-base-content truncate">{{ item.name }}</span>
            <span class="text-[10px] text-secondary font-mono">
              {{ item.exists ? 'Terpasang' : 'Belum diunduh' }} · {{ item.duration_sec?.toFixed(1) ?? '-' }}s
            </span>
          </div>
          <div class="flex items-center gap-2">
            <CToggle :model-value="item.enabled" @update:model-value="(v: boolean) => toggleItem(item, v)" />
            <CButton variant="secondary" size="icon-xs" @click="toggleEdit(item.id)">
              <IconSettings2 class="w-3.5 h-3.5" />
            </CButton>
            <CButton variant="danger-soft" size="icon-xs" :disabled="busy" @click="remove(item)">
              <IconTrash2 class="w-3.5 h-3.5" />
            </CButton>
          </div>
        </div>
        <div v-if="editingId === item.id" class="mt-3 pt-3 border-t border-neutral grid grid-cols-1 md:grid-cols-2 gap-2">
          <label class="flex flex-col gap-1">
            <span class="text-[9px] uppercase font-bold text-secondary">Nama</span>
            <input v-model="draft.name" class="bg-base-100 border border-neutral rounded-none px-2 py-1 text-xs" />
          </label>
          <label class="flex flex-col gap-1">
            <span class="text-[9px] uppercase font-bold text-secondary">Warna key</span>
            <input v-model="draft.key_color" class="bg-base-100 border border-neutral rounded-none px-2 py-1 text-xs font-mono" />
          </label>
          <label class="flex flex-col gap-1 md:col-span-2">
            <span class="text-[9px] uppercase font-bold text-secondary">Emosi (koma)</span>
            <input v-model="draft.emotions" class="bg-base-100 border border-neutral rounded-none px-2 py-1 text-xs" />
          </label>
          <label class="flex flex-col gap-1 md:col-span-2">
            <span class="text-[9px] uppercase font-bold text-secondary">Deskripsi</span>
            <input v-model="draft.description" class="bg-base-100 border border-neutral rounded-none px-2 py-1 text-xs" />
          </label>
          <div class="flex gap-2 md:col-span-2">
            <CButton size="xs" @click="saveMetadata(item)">Simpan</CButton>
            <CButton variant="ghost" size="xs" @click="editingId = null">Batal</CButton>
          </div>
        </div>
      </div>
    </div>
    <div v-else class="border border-dashed border-neutral p-8 text-center text-xs text-secondary rounded-none">
      Belum ada VFX. Cari klip di atas atau import file .mp4.
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import IconTrash2 from "~icons/lucide/trash-2";
import IconSettings2 from "~icons/lucide/settings-2";
import { useAppStore } from "../../stores/app";
import { useSettingsStore } from "../../stores/settings";
import {
  deleteAsset,
  downloadVfx,
  EMOTION_OPTIONS,
  guessEmotions,
  importAsset,
  listAssets,
  searchVfx,
  toggleAsset,
  updateVfxMetadata,
  type AssetDownloadProgress,
  type AssetItem,
  type DownloadSummary,
  type VfxSearchItem,
} from "../../composables/useAssets";

const appStore = useAppStore();
const settings = useSettingsStore();
const items = ref<AssetItem[]>([]);
const busy = ref(false);
const query = ref("");
const results = ref<VfxSearchItem[]>([]);
const selected = ref<string[]>([]);
const draftEmotions = ref<string[]>([]);
const page = ref(1);
const searching = ref(false);
const downloading = ref(false);
const searched = ref(false);
const summary = ref<DownloadSummary | null>(null);
const downloadProgress = ref<AssetDownloadProgress | null>(null);
const editingId = ref<string | null>(null);
const draft = ref({ name: "", key_color: "0x00FF00", emotions: "", description: "" });
let unlisten: UnlistenFn | null = null;

const builtin = computed(() => items.value.filter((i) => i.builtin));
const files = computed(() => items.value.filter((i) => !i.builtin));

const refresh = async () => {
  try {
    items.value = await listAssets("vfx");
  } catch (error) {
    appStore.addToast({ title: "Gagal memuat VFX", message: String(error), type: "error" });
  }
};

const search = async (targetPage: number) => {
  if (!query.value.trim()) return;
  searching.value = true;
  page.value = targetPage;
  try {
    results.value = await searchVfx(query.value, targetPage);
    searched.value = true;
    selected.value = [];
    draftEmotions.value = guessEmotions(query.value);
  } catch (error) {
    appStore.addToast({ title: "Gagal mencari VFX", message: String(error), type: "error" });
  } finally {
    searching.value = false;
  }
};

const downloadSelected = async () => {
  const chosen = results.value.filter((r) => selected.value.includes(r.id));
  if (!chosen.length) return;
  downloading.value = true;
  summary.value = null;
  downloadProgress.value = { step: "Menyiapkan unduhan...", progress: 0 };
  try {
    summary.value = await downloadVfx(chosen, draftEmotions.value);
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal mengunduh VFX", message: String(error), type: "error" });
  } finally {
    downloading.value = false;
    downloadProgress.value = null;
  }
};

const importFile = async () => {
  const selectedPath = await open({
    title: "Pilih Video VFX (greenscreen)",
    multiple: false,
    filters: [{ name: "Video", extensions: ["mp4", "mov", "webm"] }],
  });
  if (!selectedPath || typeof selectedPath !== "string") return;
  busy.value = true;
  try {
    await importAsset("vfx", selectedPath);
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

const toggleEdit = (item: AssetItem | string) => {
  const id = typeof item === "string" ? item : item.id;
  if (editingId.value === id) {
    editingId.value = null;
    return;
  }
  const current = typeof item === "string" ? items.value.find((i) => i.id === id) : item;
  if (!current) return;
  editingId.value = current.id;
  draft.value = {
    name: current.name,
    key_color: "0x00FF00",
    emotions: current.emotions.join(", "),
    description: "",
  };
};

const saveMetadata = async (item: AssetItem) => {
  try {
    await updateVfxMetadata("vfx", item.id, {
      name: draft.value.name,
      key_color: draft.value.key_color,
      emotions: draft.value.emotions.split(",").map((v) => v.trim()).filter(Boolean),
      description: draft.value.description,
      enabled: item.enabled,
    });
    editingId.value = null;
    await refresh();
    appStore.addToast({ title: "Metadata disimpan", message: item.name, type: "success" });
  } catch (error) {
    appStore.addToast({ title: "Gagal menyimpan", message: String(error), type: "error" });
  }
};

const addDraftEmotion = (emotion: string) => {
  if (emotion && !draftEmotions.value.includes(emotion)) draftEmotions.value.push(emotion);
};
const removeDraftEmotion = (emotion: string) => {
  draftEmotions.value = draftEmotions.value.filter((e) => e !== emotion);
};

onMounted(async () => {
  await refresh();
  unlisten = await listen<AssetDownloadProgress>(
    "vfx-download-progress",
    (event) => { downloadProgress.value = event.payload; },
  );
});

onUnmounted(() => unlisten?.());
</script>
