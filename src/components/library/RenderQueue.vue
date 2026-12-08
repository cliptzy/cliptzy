<template>
  <section class="mb-6">
    <div class="flex items-center justify-between mb-3">
      <h2 class="text-lg font-black text-base-content tracking-wide flex items-center gap-2">
        <IconListVideo class="w-5 h-5" /> Antrean Render
        <span v-if="activeCount" class="text-xs font-bold text-warning">
          {{ activeCount }} aktif
        </span>
      </h2>
      <div class="flex gap-2">
        <CButton variant="ghost" size="xs" :loading="queue.isLoading" @click="queue.loadJobs">
          Refresh
        </CButton>
        <CButton
          v-if="finishedCount"
          variant="ghost"
          size="xs"
          @click="onClearFinished"
        >
          Bersihkan Selesai ({{ finishedCount }})
        </CButton>
      </div>
    </div>

    <div v-if="queue.jobs.length" class="flex flex-col gap-2">
      <div
        v-for="job in queue.jobs"
        :key="job.id"
        class="bg-base-200 border border-neutral rounded-none"
      >
        <div class="flex items-center gap-3 px-3 py-2">
          <div class="flex flex-col min-w-0 flex-1">
            <span class="text-xs font-bold text-base-content truncate">
              {{ job.title || job.video_id }}
              <span v-if="job.segment_index != null" class="text-secondary font-mono">
                · seg {{ job.segment_index }}
              </span>
              <span class="text-secondary">· {{ job.kind === 'compilation' ? 'Kompilasi' : 'Klip' }}</span>
            </span>
            <span class="text-[10px] text-secondary truncate">
              {{ job.stage }} — {{ job.label || job.status }}
            </span>
          </div>
          <span
            class="text-[10px] font-bold px-1.5 py-0.5 rounded-none uppercase"
            :class="badgeClass(job.status)"
          >
            {{ statusLabel(job.status) }}
          </span>
          <span class="font-mono text-xs text-base-content w-12 text-right">
            {{ Math.round(job.progress) }}%
          </span>
          <CButton
            v-if="job.status === 'running' || job.status === 'queued'"
            variant="danger-soft"
            size="xs"
            @click="onCancel(job.id)"
          >
            Batal
          </CButton>
          <CButton
            v-if="job.status === 'failed' || job.status === 'cancelled'"
            variant="secondary"
            size="xs"
            @click="onRetry(job.id)"
          >
            Ulangi
          </CButton>
          <button
            class="p-1 text-secondary hover:text-base-content"
            :title="queue.expanded[job.id] ? 'Sembunyikan log' : 'Tampilkan log'"
            @click="queue.toggleLog(job)"
          >
            <IconChevronDown
              class="w-4 h-4 transition-transform"
              :class="{ 'rotate-180': queue.expanded[job.id] }"
            />
          </button>
        </div>
        <CProgress
          class="mx-3 mb-2"
          heightClass="h-1.5"
          :progress="job.progress"
          :fillClass="progressFill(job.status)"
        />
        <p v-if="job.error" class="px-3 pb-2 text-[10px] text-error font-mono">{{ job.error }}</p>

        <div
          v-if="queue.expanded[job.id]"
          class="border-t border-neutral px-3 py-2 bg-base-100"
        >
          <div
            :ref="(el) => setLogContainer(job.id, el as HTMLElement | null)"
            class="max-h-48 overflow-y-auto custom-scrollbar font-mono text-[10px] leading-relaxed text-secondary"
          >
            <div v-for="entry in queue.logs[job.id] ?? []" :key="entry.id">
              <span class="text-accent">[{{ entry.stage }}]</span>
              {{ entry.message }}
              <span v-if="entry.detail" class="opacity-70">— {{ entry.detail }}</span>
            </div>
            <div v-if="!(queue.logs[job.id]?.length)" class="text-secondary">
              Belum ada log.
            </div>
          </div>
        </div>
      </div>
    </div>

    <div
      v-else
      class="border border-dashed border-neutral p-6 text-center text-xs text-secondary rounded-none"
    >
      Tidak ada pekerjaan render. Mulai rendering dari Studio.
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import IconListVideo from "~icons/lucide/list-video";
import IconChevronDown from "~icons/lucide/chevron-down";
import { useQueueStore } from "../../stores/queue";
import { useAppStore } from "../../stores/app";

const queue = useQueueStore();
const appStore = useAppStore();

// Auto-scroll ke log terbaru setiap panel yang sedang terbuka diperbarui.
const logContainers = ref<Record<string, HTMLElement | null>>({});
const setLogContainer = (jobId: string, el: HTMLElement | null) => {
  logContainers.value[jobId] = el;
};
const scrollLogsToBottom = async () => {
  await nextTick();
  for (const [jobId, open] of Object.entries(queue.expanded)) {
    if (!open) continue;
    const el = logContainers.value[jobId];
    if (el) el.scrollTop = el.scrollHeight;
  }
};
watch(() => queue.logs, scrollLogsToBottom, { deep: true });
watch(() => queue.expanded, scrollLogsToBottom, { deep: true });

const activeCount = computed(() => queue.activeJobs().length);
const finishedCount = computed(
  () => queue.jobs.filter((j) => ["done", "failed", "cancelled"].includes(j.status)).length,
);

let pollTimer: ReturnType<typeof setInterval> | null = null;

const statusLabel = (status: string) => {
  switch (status) {
    case "running": return "Berjalan";
    case "queued": return "Antre";
    case "done": return "Selesai";
    case "failed": return "Gagal";
    case "cancelled": return "Dibatalkan";
    default: return status;
  }
};

const badgeClass = (status: string) => {
  switch (status) {
    case "running": return "bg-warning/20 text-warning";
    case "queued": return "bg-base-300 text-secondary";
    case "done": return "bg-success/20 text-success";
    case "failed": return "bg-error/20 text-error";
    default: return "bg-base-300 text-secondary";
  }
};

const progressFill = (status: string) => {
  if (status === "failed") return "bg-error";
  if (status === "done") return "bg-success";
  return "bg-primary";
};

const onCancel = async (jobId: string) => {
  try {
    await queue.cancelJob(jobId);
  } catch (error) {
    appStore.addToast({ title: "Gagal membatalkan", message: String(error), type: "error" });
  }
};

const onRetry = async (jobId: string) => {
  try {
    await queue.retryJob(jobId);
    appStore.addToast({ title: "Job diulang", message: "Masuk antrean lagi.", type: "success" });
  } catch (error) {
    appStore.addToast({ title: "Gagal mengulang", message: String(error), type: "error" });
  }
};

const onClearFinished = async () => {
  try {
    await queue.clearFinished();
  } catch (error) {
    appStore.addToast({ title: "Gagal membersihkan", message: String(error), type: "error" });
  }
};

onMounted(async () => {
  await queue.loadJobs();
  await queue.startListening();
  pollTimer = setInterval(() => {
    if (queue.activeJobs().length > 0) void queue.loadJobs();
  }, 4000);
});

onUnmounted(() => {
  if (pollTimer) clearInterval(pollTimer);
  queue.stopListening();
});
</script>
