<template>
  <div class="bg-base-100 border border-neutral p-6 flex flex-col gap-5">
    <h2 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2 shrink-0">
      <IconRefreshCw class="w-5 h-5" /> Update Aplikasi
    </h2>

    <div class="flex justify-between items-center bg-base-200 border border-neutral p-3 rounded-none">
      <div class="flex flex-col">
        <span class="text-sm font-bold text-base-content">Status Pembaruan</span>
        <span class="text-xs font-bold" :class="badgeClass">{{ phaseLabel }}</span>
      </div>
      <IconCheckCircle
        v-if="update?.phase === 'up-to-date'"
        class="w-5 h-5 text-success"
      />
      <IconDownload
        v-else-if="update?.phase === 'available' || update?.phase === 'ready'"
        class="w-5 h-5 text-accent"
      />
    </div>

    <div class="grid grid-cols-2 gap-3">
      <div class="bg-base-200 border border-neutral p-3 rounded-none flex flex-col gap-1">
        <span class="text-[10px] uppercase font-bold text-secondary tracking-wider">Versi saat ini</span>
        <span class="font-mono text-sm text-base-content">{{ update?.currentVersion || '-' }}</span>
      </div>
      <div class="bg-base-200 border border-neutral p-3 rounded-none flex flex-col gap-1">
        <span class="text-[10px] uppercase font-bold text-secondary tracking-wider">Versi terbaru</span>
        <span class="font-mono text-sm text-base-content">
          {{ update?.latestVersion || (update?.phase === 'up-to-date' ? update.currentVersion : '-') }}
        </span>
      </div>
    </div>

    <p
      v-if="update?.message"
      class="text-xs text-secondary border-l-2 border-neutral pl-3"
    >
      {{ update.message }}
    </p>

    <div v-if="isDownloading" class="flex flex-col gap-2">
      <div class="flex justify-between text-[10px] font-bold text-base-content">
        <span>Mengunduh pembaruan...</span>
        <span>{{ Math.round(update?.progress ?? 0) }}%</span>
      </div>
      <CProgress
        class="w-full"
        heightClass="h-2"
        :progress="update?.progress ?? 0"
      />
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <CButton
        variant="secondary"
        size="sm"
        :loading="checking"
        :disabled="checking || applying"
        @click="onCheck"
      >
        Cek Update
      </CButton>
      <CButton
        v-if="canApply"
        variant="primary"
        size="sm"
        :loading="applying"
        :disabled="applying"
        @click="onApply"
      >
        Pasang &amp; Mulai Ulang
      </CButton>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, watch } from "vue";
import IconRefreshCw from "~icons/lucide/refresh-cw";
import IconCheckCircle from "~icons/lucide/check-circle";
import IconDownload from "~icons/lucide/download";
import {
  startUpdatePolling,
  stopUpdatePolling,
  useUpdater,
} from "../../composables/useUpdater";

const { update, checking, applying, loadStatus, check, apply } = useUpdater();

onMounted(() => {
  void loadStatus();
});

watch(
  () => update.value?.phase,
  (phase) => {
    if (phase === "downloading" || phase === "applying") {
      startUpdatePolling();
    } else {
      stopUpdatePolling();
    }
  },
);

onUnmounted(() => stopUpdatePolling());

const phaseLabel = computed(() => {
  switch (update.value?.phase) {
    case "checking": return "Memeriksa...";
    case "up-to-date": return "Versi terbaru";
    case "available": return "Update tersedia";
    case "downloading": return "Mengunduh...";
    case "ready": return "Siap dipasang";
    case "applying": return "Memasang...";
    case "error": return "Gagal";
    case "idle":
    default: return "Siap";
  }
});

const badgeClass = computed(() => {
  switch (update.value?.phase) {
    case "up-to-date": return "text-success";
    case "available":
    case "ready": return "text-accent";
    case "checking":
    case "downloading":
    case "applying": return "text-warning";
    case "error": return "text-error";
    default: return "text-secondary";
  }
});

const canApply = computed(
  () =>
    update.value?.phase === "available" ||
    update.value?.phase === "ready" ||
    update.value?.updateReady === true,
);

const isDownloading = computed(
  () =>
    (update.value?.phase === "downloading" ||
      update.value?.phase === "applying") &&
    update.value?.progress != null,
);

const onCheck = () => void check(true);
const onApply = () => void apply();
</script>
