import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface UpdateState {
  phase:
    | "idle"
    | "checking"
    | "up-to-date"
    | "available"
    | "downloading"
    | "ready"
    | "applying"
    | "error";
  currentVersion: string;
  latestVersion?: string | null;
  progress?: number | null;
  message?: string | null;
  updateReady: boolean;
  updatedAt: number;
}

// State module-level supaya pengecekan saat startup dan halaman Settings
// memakai snapshot yang sama (tidak ada invoke ganda).
const update = ref<UpdateState | null>(null);
const checking = ref(false);
const applying = ref(false);
const lastCheckedAt = ref(0);
let pollTimer: ReturnType<typeof setInterval> | null = null;
let autoCheckStarted = false;

function errorState(message: string): UpdateState {
  return {
    phase: "error",
    currentVersion: update.value?.currentVersion ?? "",
    message,
    updateReady: false,
    updatedAt: Date.now(),
  };
}

export async function loadUpdateStatus(): Promise<UpdateState> {
  try {
    update.value = await invoke<UpdateState>("update_status");
  } catch (error) {
    update.value = errorState(String(error));
  }
  return update.value;
}

export async function checkForUpdates(force = false): Promise<UpdateState> {
  if (checking.value || applying.value) return update.value ?? errorState("");

  if (
    !force &&
    lastCheckedAt.value > 0 &&
    Date.now() - lastCheckedAt.value < 60_000
  ) {
    return await loadUpdateStatus();
  }

  checking.value = true;
  lastCheckedAt.value = Date.now();
  try {
    update.value = await invoke<UpdateState>("update_check");
  } catch (error) {
    const message = String(error);
    // Belum ada release publik (conditional saat development) bukan error.
    const NoRelease =
      message.includes("404") ||
      message.toLowerCase().includes("not found") ||
      message.toLowerCase().includes("could not fetch a valid release json");
    update.value = NoRelease
      ? {
            phase: "up-to-date",
            currentVersion: update.value?.currentVersion ?? "",
            message: "Belum ada rilis publik yang tersedia.",
            updateReady: false,
            updatedAt: Date.now(),
          }
        : errorState(message);
  } finally {
    checking.value = false;
  }
  return update.value;
}

export async function applyUpdate(): Promise<UpdateState | null> {
  if (applying.value) return update.value;
  applying.value = true;
  update.value = {
    ...(update.value ?? {
      phase: "downloading",
      currentVersion: "",
      updateReady: false,
      updatedAt: Date.now(),
    }),
    phase: "downloading",
    progress: 0,
  };

  // update_apply bisa tidak pernah kembali (Windows keluar saat NSIS jalan,
  // macOS restart), jadi status di-poll sampai proses berakhir.
  startUpdatePolling();
  try {
    update.value = await invoke<UpdateState>("update_apply");
  } catch (error) {
    update.value = errorState(String(error));
  } finally {
    applying.value = false;
    stopUpdatePolling();
  }
  return update.value;
}

export function startUpdatePolling() {
  if (pollTimer !== null) return;
  pollTimer = setInterval(() => {
    void loadUpdateStatus();
  }, 1200);
}

export function stopUpdatePolling() {
  if (pollTimer === null) return;
  clearInterval(pollTimer);
  pollTimer = null;
}

/** Dipanggil sekali dari App.vue saat aplikasi dimount. */
export function startAutoUpdateCheck() {
  if (autoCheckStarted) return;
  autoCheckStarted = true;
  setTimeout(() => {
    void checkForUpdates(false);
  }, 1500);
}

export function useUpdater() {
  return {
    update,
    checking,
    applying,
    loadStatus: loadUpdateStatus,
    check: checkForUpdates,
    apply: applyUpdate,
    startPolling: startUpdatePolling,
    stopPolling: stopUpdatePolling,
  };
}
