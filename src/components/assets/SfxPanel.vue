<template>
  <div class="flex flex-col gap-5">
    <!-- Pustaka SFX -->
    <section class="flex flex-col gap-3">
      <div class="flex items-center justify-between">
        <div>
          <h2 class="text-lg font-black tracking-wide text-base-content">Pustaka SFX</h2>
          <p class="text-xs text-secondary">
            Hanya SFX dengan toggle aktif yang dipakai AI saat render.
          </p>
        </div>
        <div class="flex gap-2">
          <CButton variant="ghost" size="sm" @click="refresh">Refresh</CButton>
          <CButton variant="secondary" size="sm" @click="importFile">Import Audio</CButton>
        </div>
      </div>

      <div v-if="items.length" class="flex flex-col gap-1">
        <div
          v-for="item in items"
          :key="item.id"
          class="flex items-center gap-3 bg-base-200 border border-neutral px-3 py-2 rounded-none"
        >
          <CToggle :model-value="item.enabled" @update:model-value="(v: boolean) => toggleItem(item, v)" />
          <button
            class="p-1 text-accent disabled:opacity-40"
            :disabled="!item.exists"
            title="Preview"
            @click="previewFile(item)"
          >
            <IconPlay class="w-4 h-4" />
          </button>
          <div class="flex flex-col min-w-0 flex-1">
            <span class="text-xs font-bold text-base-content truncate">{{ item.name }}</span>
            <div class="flex flex-wrap gap-1 mt-1">
              <button
                v-for="emotion in item.emotions"
                :key="emotion"
                class="text-[9px] px-1.5 py-0.5 bg-base-300 text-secondary rounded-none"
                title="Klik untuk hapus"
                @click="removeEmotion(item, emotion)"
              >
                {{ emotion }} ×
              </button>
              <select
                class="text-[9px] bg-base-300 text-secondary border-none rounded-none px-1"
                value=""
                @change="(e: Event) => addEmotion(item, (e.target as HTMLSelectElement).value)"
              >
                <option value="" disabled>+ tag</option>
                <option v-for="opt in EMOTION_OPTIONS" :key="opt" :value="opt">{{ opt }}</option>
              </select>
            </div>
          </div>
          <span class="text-[10px] text-secondary font-mono">
            {{ item.duration_sec?.toFixed(1) ?? "-" }}s
          </span>
          <CButton variant="danger-soft" size="icon-xs" :disabled="busy" @click="remove(item)">
            <IconTrash2 class="w-3.5 h-3.5" />
          </CButton>
        </div>
      </div>
      <div v-else class="border border-dashed border-neutral p-6 text-center text-xs text-secondary rounded-none">
        Belum ada SFX. Cari di MyInstants atau import file audio.
      </div>
    </section>

    <!-- Master toggle + unduhan otomatis -->
    <section class="border-t border-neutral pt-5 flex flex-col gap-3">
      <div class="flex items-center justify-between bg-base-200 border border-neutral px-3 py-2 rounded-none">
        <div class="flex flex-col">
          <span class="text-sm font-bold text-base-content">Efek Suara (SFX) saat render</span>
          <span class="text-[10px] text-secondary">SFX dari pustaka dipilih mengikuti emosi & durasi momen.</span>
        </div>
        <CToggle v-model="settings.config.ai.use_sfx" />
      </div>

      <div class="flex flex-col gap-2" :class="{ 'opacity-50 pointer-events-none': !settings.config.ai.use_sfx }">
        <div class="flex items-center justify-between bg-base-200/50 px-3 py-2 rounded-none">
          <div class="flex flex-col pr-2">
            <span class="text-sm font-bold text-base-content">Unduh SFX Otomatis</span>
            <span class="text-[10px] text-secondary">Fetch SFX baru dari MyInstants saat tidak ada SFX lokal yang cocok.</span>
          </div>
          <CToggle v-model="settings.config.ai.auto_fetch_sfx" />
        </div>
        <div
          class="flex items-center justify-between bg-base-200/50 px-3 py-2 rounded-none"
          :class="{ 'opacity-50 pointer-events-none': !settings.config.ai.auto_fetch_sfx }"
        >
          <div class="flex flex-col pr-2">
            <span class="text-sm font-bold text-base-content">Maks. SFX Otomatis / Klip</span>
            <span class="text-[10px] text-secondary">Batas jumlah SFX baru yang diunduh otomatis per klip (0 = nonaktif).</span>
          </div>
          <input
            v-model.number="settings.config.ai.max_auto_sfx_per_clip"
            type="number"
            min="0"
            max="10"
            class="w-20 bg-base-100 border border-neutral rounded-none px-2 py-1 text-xs text-base-content"
          />
        </div>
      </div>
    </section>

    <!-- Pencarian MyInstants -->
    <section class="border-t border-neutral pt-5 flex flex-col gap-3">
      <div>
        <h2 class="text-lg font-black tracking-wide text-base-content">Cari SFX · MyInstants</h2>
        <p class="text-xs text-secondary">
          Cari banyak suara sekaligus, lalu unduh semuanya dalam satu klik.
        </p>
      </div>

      <div class="flex flex-wrap gap-2">
        <input
          v-model="query"
          class="flex-1 min-w-[200px] bg-base-200 border border-neutral rounded-none px-3 py-2 text-xs text-base-content focus:outline-none focus:ring-1 focus:ring-primary"
          placeholder="Contoh: vine boom, laugh, scream..."
          @keyup.enter="search(1)"
        />
        <CButton size="sm" :loading="searching" @click="search(1)">Cari</CButton>
      </div>

      <div class="flex flex-wrap items-center gap-1">
        <span class="text-[10px] text-secondary uppercase font-bold mr-1">Tag otomatis:</span>
        <button
          v-for="emotion in draftEmotions"
          :key="emotion"
          class="text-[9px] px-1.5 py-0.5 bg-accent/20 text-accent rounded-none"
          @click="removeDraftEmotion(emotion)"
        >
          {{ emotion }} ×
        </button>
        <select
          class="text-[9px] bg-base-300 text-secondary border-none rounded-none px-1"
          value=""
          @change="(e: Event) => addDraftEmotion((e.target as HTMLSelectElement).value)"
        >
          <option value="" disabled>+ tag</option>
          <option v-for="opt in EMOTION_OPTIONS" :key="opt" :value="opt">{{ opt }}</option>
        </select>
      </div>

      <div v-if="results.length" class="flex flex-col gap-1 max-h-72 overflow-y-auto custom-scrollbar">
        <label
          v-for="sound in results"
          :key="sound.id"
          class="flex items-center gap-3 bg-base-200/50 border border-neutral px-3 py-2 rounded-none cursor-pointer hover:bg-base-300/50"
        >
          <input v-model="selected" type="checkbox" :value="sound.id" class="accent-primary" />
          <button type="button" class="p-1 text-accent" @click.prevent="previewUrl(sound.mp3)">
            <IconPlay class="w-4 h-4" />
          </button>
          <span class="flex-1 text-xs text-base-content truncate">{{ sound.title }}</span>
          <span class="text-[10px] text-secondary font-mono">
            {{ sound.duration?.toFixed(1) ?? "-" }}s
          </span>
        </label>
      </div>
      <div v-else-if="searched" class="text-xs text-secondary py-4 text-center">
        Tidak ada hasil. Coba kata kunci lain.
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <CButton
          variant="accent"
          size="sm"
          :loading="downloading"
          :disabled="!selected.length"
          @click="downloadSelected"
        >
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
        {{ summary.downloaded }} diunduh · {{ summary.skipped }} dilewati ·
        {{ summary.failed.length }} gagal. SFX baru dinonaktifkan secara default — aktifkan di pustaka.
      </p>

      <p class="text-[9px] text-secondary border-t border-neutral pt-2">
        Suara berasal dari MyInstants.com melalui myinstants-api.page.gd.
      </p>
    </section>
  </div>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import IconPlay from "~icons/lucide/play";
import IconTrash2 from "~icons/lucide/trash-2";
import { useAppStore } from "../../stores/app";
import { useSettingsStore } from "../../stores/settings";
import {
  deleteAsset,
  downloadMyInstantsSfx,
  EMOTION_OPTIONS,
  guessEmotions,
  importAsset,
  listAssets,
  readAssetAudio,
  searchMyInstants,
  setAssetEmotions,
  toggleAsset,
  type AssetDownloadProgress,
  type AssetItem,
  type DownloadSummary,
  type MyInstantsSound,
} from "../../composables/useAssets";

const appStore = useAppStore();
const settings = useSettingsStore();
const items = ref<AssetItem[]>([]);
const busy = ref(false);
const query = ref("");
const results = ref<MyInstantsSound[]>([]);
const selected = ref<string[]>([]);
const draftEmotions = ref<string[]>([]);
const page = ref(1);
const searching = ref(false);
const downloading = ref(false);
const searched = ref(false);
const downloadProgress = ref<AssetDownloadProgress | null>(null);
const summary = ref<DownloadSummary | null>(null);
let unlisten: UnlistenFn | null = null;

const refresh = async () => {
  try {
    items.value = await listAssets("sfx");
  } catch (error) {
    appStore.addToast({ title: "Gagal memuat SFX", message: String(error), type: "error" });
  }
};

const search = async (targetPage: number) => {
  if (!query.value.trim()) return;
  searching.value = true;
  page.value = targetPage;
  try {
    results.value = await searchMyInstants(query.value, targetPage);
    searched.value = true;
    selected.value = [];
    draftEmotions.value = guessEmotions(query.value);
  } catch (error) {
    appStore.addToast({ title: "Gagal mencari SFX", message: String(error), type: "error" });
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
    summary.value = await downloadMyInstantsSfx(chosen, draftEmotions.value);
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal mengunduh", message: String(error), type: "error" });
  } finally {
    downloading.value = false;
    downloadProgress.value = null;
  }
};

const toggleItem = async (item: AssetItem, enabled: boolean) => {
  try {
    await toggleAsset("sfx", item.id, enabled);
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal mengubah", message: String(error), type: "error" });
  }
};

const addEmotion = async (item: AssetItem, emotion: string) => {
  if (!emotion) return;
  await setAssetEmotions("sfx", item.id, [...new Set([...item.emotions, emotion])]);
  await refresh();
};

const removeEmotion = async (item: AssetItem, emotion: string) => {
  await setAssetEmotions("sfx", item.id, item.emotions.filter((e) => e !== emotion));
  await refresh();
};

const addDraftEmotion = (emotion: string) => {
  if (emotion && !draftEmotions.value.includes(emotion)) draftEmotions.value.push(emotion);
};
const removeDraftEmotion = (emotion: string) => {
  draftEmotions.value = draftEmotions.value.filter((e) => e !== emotion);
};

const remove = async (item: AssetItem) => {
  try {
    await deleteAsset("sfx", item.id);
    await refresh();
  } catch (error) {
    appStore.addToast({ title: "Gagal hapus", message: String(error), type: "error" });
  }
};

const importFile = async () => {
  const selectedPath = await open({
    title: "Pilih File Audio SFX",
    multiple: false,
    filters: [{ name: "Audio", extensions: ["mp3", "wav", "ogg", "m4a"] }],
  });
  if (!selectedPath || typeof selectedPath !== "string") return;
  try {
    await importAsset("sfx", selectedPath, draftEmotions.value);
    await refresh();
    appStore.addToast({ title: "SFX diimport", message: "Aktifkan toggle untuk dipakai AI.", type: "success" });
  } catch (error) {
    appStore.addToast({ title: "Gagal import", message: String(error), type: "error" });
  }
};

const previewUrl = (url: string) => {
  const audio = new Audio(url);
  audio.play().catch((e) => appStore.addToast({ title: "Gagal preview", message: String(e), type: "error" }));
};

const previewFile = async (item: AssetItem) => {
  try {
    previewUrl(await readAssetAudio("sfx", item.id));
  } catch (error) {
    appStore.addToast({ title: "Gagal preview", message: String(error), type: "error" });
  }
};

onMounted(async () => {
  await refresh();
  unlisten = await listen<AssetDownloadProgress>(
    "assets-download-progress",
    (event) => { downloadProgress.value = event.payload; },
  );
});

onUnmounted(() => unlisten?.());
</script>
