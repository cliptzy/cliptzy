<template>
 <!-- Dependensi Sistem -->
 <div class="bg-base-100 border border-neutral p-6 flex flex-col gap-5">
 <h2
 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2 shrink-0"
 >
 <IconPackage class="w-5 h-5" /> Dependensi Eksternal
 </h2>
 <!-- Dependency Status -->
 <div class="flex flex-col gap-3">
 <div
 class="flex justify-between items-center bg-base-200 border border-neutral p-3 rounded-none border-none shrink-0"
 >
 <div class="flex flex-col">
 <span
 class="text-sm font-bold text-base-content"
 >FFmpeg</span
 >
 <span
 class="text-xs font-bold"
 :class="
 depsStatus.ffmpeg_installed
 ? 'text-secondary '
 : 'text-error'
 "
 >{{ depsStatus.ffmpeg_version }}</span
 >
 </div>
 <IconCheckCircle
 v-if="depsStatus.ffmpeg_installed"
 class="w-5 h-5 text-secondary"
 />
 <IconXCircle v-else class="w-5 h-5 text-error" />
 </div>

 <div
 class="flex justify-between items-center bg-base-200 border border-neutral p-3 rounded-none border-none shrink-0"
 >
 <div class="flex flex-col">
 <span
 class="text-sm font-bold text-base-content"
 >Deno</span
 >
 <span
 class="text-xs font-bold"
 :class="
 depsStatus.deno_installed
 ? 'text-secondary '
 : 'text-error'
 "
 >{{ depsStatus.deno_version }}</span
 >
 </div>
 <IconCheckCircle
 v-if="depsStatus.deno_installed"
 class="w-5 h-5 text-secondary"
 />
 <IconXCircle v-else class="w-5 h-5 text-error" />
 </div>

 <div
 class="flex justify-between items-center bg-base-200 border border-neutral p-3 rounded-none border-none shrink-0"
 >
 <div class="flex flex-col">
 <span
 class="text-sm font-bold text-base-content"
 >yt-dlp</span
 >
 <span
 class="text-xs font-bold"
 :class="
 depsStatus.ytdlp_installed
 ? 'text-secondary '
 : 'text-error'
 "
 >{{ depsStatus.ytdlp_version }}</span
 >
 </div>
 <div class="flex items-center gap-2">
 <button
 @click="runInstallYtDlp"
 :disabled="isInstallingDeps || isInstallingYtDlp"
 class="px-2.5 py-1 text-xs font-bold transition-colors disabled:opacity-50 disabled:cursor-not-allowed rounded-none"
 :class="
 depsStatus.ytdlp_installed
 ? 'bg-base-300 text-base-content hover:bg-neutral'
 : 'bg-primary text-primary-content hover:bg-primary/90'
 "
 >
 <span v-if="isInstallingYtDlp" class="flex items-center gap-1">
 <IconLoader class="w-3 h-3 animate-spin" />
 {{ depsStatus.ytdlp_installed ? 'Memperbarui...' : 'Memasang...' }}
 </span>
 <span v-else>{{ depsStatus.ytdlp_installed ? 'Perbarui' : 'Pasang' }}</span>
 </button>
 <IconCheckCircle
 v-if="depsStatus.ytdlp_installed && !isInstallingYtDlp"
 class="w-5 h-5 text-secondary"
 />
 <IconXCircle v-else-if="!depsStatus.ytdlp_installed && !isInstallingYtDlp" class="w-5 h-5 text-error" />
 </div>
 </div>
 </div>

 <div
 v-if="isInstallingDeps || isInstallingYtDlp"
 class="flex flex-col gap-2 shrink-0 mt-auto"
 >
 <div
 class="flex justify-between text-[10px] text-base-content font-bold"
 >
 <span>{{ installProgressText }}</span>
 <span>{{ Math.round(installProgressPercent) }}%</span>
 </div>
 <CProgress
 class="w-full"
 heightClass="h-2"
 :progress="installProgressPercent"
 />
 </div>

 <button
 @click="runInstallDeps"
 :disabled="isInstallingDeps || isInstallingYtDlp"
 class="w-full py-3 mt-auto rounded-none text-xs font-bold transition-colors disabled:opacity-50 disabled:cursor-not-allowed  bg-primary text-primary-content hover:bg-primary/90 shrink-0"
 >
 <span
 v-if="isInstallingDeps"
 class="flex items-center justify-center gap-2"
 >
 <IconLoader class="w-4 h-4 animate-spin" /> Menginstal...
 </span>
 <span v-else>Instalasi Otomatis</span>
 </button>
 </div>

 <!-- Engine & API -->
 <div class="bg-base-100 border border-neutral p-6 flex flex-col gap-5 !bg-base-200">
 <h2
 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2 shrink-0"
 >
 <IconCpu class="w-5 h-5" /> Engine & Hardware
 </h2>

 <!-- Hardware Accel -->
 <div class="flex flex-col gap-3 shrink-0">
 <span class="text-xs font-bold text-base-content"
 >Akselerasi Rendering (FFmpeg)</span
 >
 <div class="grid grid-cols-2 gap-2">
 <button
 class="py-3 px-2 rounded-none transition-all text-xs font-bold text-center disabled:opacity-50 disabled:cursor-not-allowed"
 :disabled="!availableAccels.includes('cpu')"
 :class="
 settings.config.hw_accel === 'cpu'
 ? 'bg-primary text-[var(--color-primary-content)] shadow-[0_4px_15px_rgba(232,115,137,0.3)]'
 : 'bg-base-200 border border-neutral text-base-content hover:bg-base-300'
 "
 @click="settings.config.hw_accel = 'cpu'"
 >
 CPU
 </button>
 <button
 class="py-3 px-2 rounded-none transition-all text-xs font-bold text-center disabled:opacity-50 disabled:cursor-not-allowed"
 :disabled="!availableAccels.includes('mac')"
 :class="
 settings.config.hw_accel === 'mac'
 ? 'bg-primary text-[var(--color-primary-content)] shadow-[0_4px_15px_rgba(232,115,137,0.3)]'
 : 'bg-base-200 border border-neutral text-base-content hover:bg-base-300'
 "
 @click="settings.config.hw_accel = 'mac'"
 >
 Mac
 </button>
 <button
 class="py-3 px-2 rounded-none transition-all text-xs font-bold text-center disabled:opacity-50 disabled:cursor-not-allowed"
 :disabled="!availableAccels.includes('nvidia')"
 :class="
 settings.config.hw_accel === 'nvidia'
 ? 'bg-primary text-[var(--color-primary-content)] shadow-[0_4px_15px_rgba(232,115,137,0.3)]'
 : 'bg-base-200 border border-neutral text-base-content hover:bg-base-300'
 "
 @click="settings.config.hw_accel = 'nvidia'"
 >
 NVENC
 </button>
 <button
 class="py-3 px-2 rounded-none transition-all text-xs font-bold text-center disabled:opacity-50 disabled:cursor-not-allowed"
 :disabled="!availableAccels.includes('amd')"
 :class="
 settings.config.hw_accel === 'amd'
 ? 'bg-primary text-[var(--color-primary-content)] shadow-[0_4px_15px_rgba(232,115,137,0.3)]'
 : 'bg-base-200 border border-neutral text-base-content hover:bg-base-300'
 "
 @click="settings.config.hw_accel = 'amd'"
 >
 AMF
 </button>
 </div>
 <span
 class="text-[10px] text-secondary font-medium"
 v-if="isLoadingAccels"
 >Mendeteksi hardware yang tersedia...</span
 >
 </div>

 <!-- Konkurensi Rendering -->
 <div class="flex flex-col gap-2 mt-2 shrink-0">
 <div class="flex justify-between items-center">
 <span class="text-xs font-bold text-base-content"
 >Konkurensi Rendering</span
 >
 <span
 class="text-xs font-black bg-primary text-[var(--color-primary-content)] px-3 py-1 rounded-none"
 >{{ settings.config.render_concurrency }}</span
 >
 </div>
 <span class="text-[10px] text-secondary font-medium"
 >Jumlah klip dirender bersamaan — berlaku langsung tanpa restart</span
 >
 <input
 type="range"
 min="1"
 max="6"
 v-model.number="settings.config.render_concurrency"
 class="w-full h-2 bg-neutral rounded-none appearance-none cursor-pointer mt-2 accent-primary"
 />
 </div>

 <!-- Debug Face Tracking -->
 <div
 class="flex items-center justify-between bg-base-200 border border-neutral p-4 rounded-none shrink-0 mt-2"
 >
 <div class="flex flex-col">
 <span class="text-sm font-bold text-base-content"
 >Debug Mode</span
 >
 <span
 class="text-[10px] font-medium text-secondary"
 >Render MSI Afterburner OSD HUD (analisis AI & performa mesin)</span
 >
 </div>
 <button
 @click="
 settings.config.debug_mode = !settings.config.debug_mode
 "
 class="relative inline-flex h-6 w-11 flex-shrink-0 cursor-pointer rounded-none border-2 border-transparent transition-colors duration-200 ease-in-out focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-2"
 :class="
 settings.config.debug_mode
 ? 'bg-primary'
 : 'bg-neutral'
 "
 role="switch"
 :aria-checked="settings.config.debug_mode"
 >
 <span
 class="pointer-events-none inline-block h-5 w-5 transform rounded-none bg-base-200shadow ring-0 transition duration-200 ease-in-out"
 :class="
 settings.config.debug_mode
 ? 'translate-x-5'
 : 'translate-x-0'
 "
 ></span>
 </button>
 </div>
 </div>

 <!-- Penyimpanan -->
 <div class="bg-base-100 border border-neutral p-6 flex flex-col gap-5">
 <h2 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2 shrink-0">
 <IconHardDrive class="w-5 h-5" /> Penyimpanan
 </h2>
 <div class="flex flex-col items-center justify-center relative">
 <div
 v-if="isCalculatingSize"
 class="absolute inset-0 bg-base-200/50 flex items-center justify-center rounded-none backdrop-blur-sm z-10"
 >
 <span class="text-xs font-bold text-secondary animate-pulse">Menghitung...</span>
 </div>
 <div class="relative w-24 h-24 flex items-center justify-center mb-4">
 <svg class="w-full transform -rotate-90" viewBox="0 0 100 100">
 <circle cx="50" cy="50" r="40" stroke="rgba(0,0,0,0.05)" stroke-width="8" fill="none" />
 <circle
 cx="50"
 cy="50"
 r="40"
 stroke="#ca8a04"
 stroke-width="8"
 fill="none"
 stroke-linecap="round"
 stroke-dasharray="251.2"
 :stroke-dashoffset="calculateDashOffset()"
 class="transition-all duration-1000 ease-out"
 />
 </svg>
 <div class="absolute inset-0 flex flex-col items-center justify-center">
 <span class="text-xl font-black text-base-content">{{ outputSize.toFixed(2) }}</span>
 <span class="text-[10px] text-secondary font-bold">GB</span>
 </div>
 </div>
 <button
 @click="clearCache"
 :disabled="isClearing"
 class="w-full py-3 rounded-none bg-error/10 text-error text-xs font-bold hover:bg-error hover:text-[var(--color-error-content)] dark:hover:bg-error transition-colors flex items-center justify-center gap-2 disabled:opacity-50 disabled:cursor-not-allowed shrink-0"
 >
 <IconTrash2 class="w-4 h-4" />
 {{ isClearing ? "Membersihkan..." : "Bersihkan Folder Output" }}
 </button>
 </div>
 </div>

 <!-- Diagnostik / Log -->
 <div class="bg-base-100 border border-neutral p-6 flex flex-col gap-3">
 <h2 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2 shrink-0">
 <IconScrollText class="w-5 h-5" /> Diagnostik & Log
 </h2>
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
 <button @click="openLogsFolder" class="self-start text-[10px] font-bold text-secondary hover:text-base-content">
 Buka Folder Log
 </button>
 </div>
</template>

<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useSettingsStore } from "../../stores/settings";
import { useAppStore } from "../../stores/app";
import CProgress from "../CProgress.vue";

// Icons
import IconCpu from "~icons/lucide/cpu";
import IconPackage from "~icons/lucide/package";
import IconCheckCircle from "~icons/lucide/check-circle-2";
import IconXCircle from "~icons/lucide/x-circle";
import IconLoader from "~icons/lucide/loader-2";
import IconHardDrive from "~icons/lucide/hard-drive";
import IconTrash2 from "~icons/lucide/trash-2";
import IconScrollText from "~icons/lucide/scroll-text";

const settings = useSettingsStore();
const appStore = useAppStore();
const availableAccels = ref<string[]>(["cpu"]);
const isLoadingAccels = ref(true);

const depsStatus = ref({
  ffmpeg_installed: false,
  ffmpeg_version: "Memeriksa...",
  deno_installed: false,
  deno_version: "Memeriksa...",
  ytdlp_installed: false,
  ytdlp_version: "Memeriksa...",
});
const isInstallingDeps = ref(false);
const isInstallingYtDlp = ref(false);
const installProgressText = ref("");
const installProgressPercent = ref(0);

let unlistenDepsProgress: any = null;

const outputSize = ref(0.0);
const isCalculatingSize = ref(true);
const isClearing = ref(false);
const logLevel = ref("info");

const calculateDashOffset = () => {
 const maxGB = 10.0;
 const percentage = Math.min((outputSize.value / maxGB) * 100, 100);
 const circumference = 251.2;
 return circumference - (percentage / 100) * circumference;
};

const refreshSize = async () => {
 isCalculatingSize.value = true;
 try {
 const size = await invoke<number>("get_output_folder_size");
 outputSize.value = size;
 } catch (e) {
 console.error("Gagal mengambil ukuran folder:", e);
 } finally {
 isCalculatingSize.value = false;
 }
};

const clearCache = async () => {
 isClearing.value = true;
 try {
 await invoke("clean_output_folder");
 appStore.addToast({
 type: "success",
 title: "Folder Dibersihkan",
 message: `${outputSize.value.toFixed(2)} GB file dari folder output telah dihapus.`,
 duration: 3000,
 });
 outputSize.value = 0.0;
 await refreshSize();
 } catch (e: any) {
 appStore.addToast({
 type: "error",
 title: "Gagal Membersihkan",
 message: e.toString() || "Gagal membersihkan folder output",
 });
 } finally {
 isClearing.value = false;
 }
};

const onLevelChange = async () => {
 try {
 await invoke("set_log_level", { level: logLevel.value });
 appStore.addToast({ title: "Level log diubah", message: `Sekarang: ${logLevel.value}`, type: "success" });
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

const checkDeps = async () => {
  try {
    const status: any = await invoke("check_dependencies");
    depsStatus.value = status;
  } catch (e) {
    console.error("Gagal memeriksa dependensi:", e);
  }
};

const runInstallDeps = async () => {
  isInstallingDeps.value = true;
  installProgressText.value = "Menyiapkan instalasi...";
  installProgressPercent.value = 0;
  try {
    await invoke("install_dependencies");
    await checkDeps();
  } catch (e) {
    console.error("Instalasi gagal:", e);
    installProgressText.value = "Instalasi Gagal!";
  } finally {
    isInstallingDeps.value = false;
  }
};

const runInstallYtDlp = async () => {
  isInstallingYtDlp.value = true;
  installProgressText.value = "Menyiapkan instalasi yt-dlp...";
  installProgressPercent.value = 10;
  try {
    await invoke("install_ytdlp");
    await checkDeps();
  } catch (e) {
    console.error("Instalasi yt-dlp gagal:", e);
    installProgressText.value = "Instalasi yt-dlp Gagal!";
  } finally {
    isInstallingYtDlp.value = false;
  }
};

onMounted(async () => {
 checkDeps();
 refreshSize();
 try {
 logLevel.value = await invoke<string>("get_log_level");
 } catch {
 logLevel.value = "info";
 }

 unlistenDepsProgress = await listen("deps-progress", (event: any) => {
 installProgressText.value = event.payload.step;
 installProgressPercent.value = event.payload.progress;
 });

 try {
 const accels = await invoke<string[]>("get_available_hwaccels");
 availableAccels.value = accels;

 // Auto fallback to CPU if current settings is not available
 if (!accels.includes(settings.config.hw_accel)) {
 settings.config.hw_accel = "cpu";
 }
 } catch (e) {
 console.error("Gagal memeriksa hardware accel:", e);
 } finally {
 isLoadingAccels.value = false;
 }
});

onUnmounted(() => {
 if (unlistenDepsProgress) unlistenDepsProgress();
});
</script>


