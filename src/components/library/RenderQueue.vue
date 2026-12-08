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
          <CButton variant="ghost" size="xs" @click="openInspector(job)">
            <IconActivity class="w-3.5 h-3.5" /> Efek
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

    <!-- Dialog Inspektor Efek -->
    <div
      v-if="inspectorJob"
      class="fixed inset-0 z-[70] bg-black/60 flex items-center justify-center p-4"
      @click.self="closeInspector"
    >
      <div class="bg-base-100 border border-neutral rounded-none w-full max-w-3xl max-h-[85vh] overflow-y-auto custom-scrollbar">
        <div class="flex items-center justify-between px-4 py-3 border-b border-neutral sticky top-0 bg-base-100 z-10">
          <div class="flex flex-col">
            <span class="text-sm font-black text-base-content">
              Detail Efek — {{ inspectorJob.title || inspectorJob.video_id }}
            </span>
            <span class="text-[10px] text-secondary">
              {{ inspectorJob.kind === 'compilation' ? 'Kompilasi' : 'Klip' }}
              <template v-if="inspectorJob.segment_index != null">· segmen {{ inspectorJob.segment_index }}</template>
              · {{ statusLabel(inspectorJob.status) }}
            </span>
          </div>
          <button class="p-1 text-secondary hover:text-base-content" @click="closeInspector">
            <IconX class="w-5 h-5" />
          </button>
        </div>

        <div class="p-4 flex flex-col gap-4">
          <div v-if="effectsLoading" class="text-xs text-secondary py-8 text-center">
            Memuat data efek…
          </div>
          <template v-else-if="effectsData">
            <!-- Ringkasan -->
            <div class="flex flex-wrap gap-1.5">
              <span class="text-[10px] font-bold px-1.5 py-0.5 rounded-none bg-accent/20 text-accent">
                SFX: {{ countKind('sfx') }}
              </span>
              <span class="text-[10px] font-bold px-1.5 py-0.5 rounded-none bg-primary/20 text-primary">
                VFX: {{ countKind('vfx') }}
              </span>
              <span class="text-[10px] font-bold px-1.5 py-0.5 rounded-none bg-warning/20 text-warning">
                FX Kamera: {{ countKind('builtin') }}
              </span>
              <span class="text-[10px] font-bold px-1.5 py-0.5 rounded-none bg-base-300 text-secondary">
                Terpakai di {{ usedSegmentCount }}/{{ effectsData.segments.length }} segmen
              </span>
            </div>

            <!-- Diagnosis -->
            <div
              v-if="effectsData.diagnosis.length"
              class="border border-warning/40 bg-warning/10 px-3 py-2 rounded-none"
            >
              <div class="text-[10px] uppercase font-bold text-warning tracking-wider mb-1">Diagnosis</div>
              <ul class="text-xs text-base-content list-disc pl-4">
                <li v-for="(line, i) in effectsData.diagnosis" :key="i">{{ line }}</li>
              </ul>
            </div>

            <!-- Filter -->
            <div class="flex flex-wrap gap-1.5">
              <CButton
                v-for="option in filterOptions"
                :key="option.value"
                size="xs"
                :variant="filterKind === option.value ? 'primary' : 'ghost'"
                @click="filterKind = option.value"
              >
                {{ option.label }}
              </CButton>
            </div>

            <!-- Mini timeline -->
            <div v-if="effectsData.segments.length" class="flex h-3 border border-neutral rounded-none overflow-hidden">
              <div
                v-for="(seg, i) in effectsData.segments"
                :key="i"
                class="h-full"
                :class="emotionBarClass(seg.emotion)"
                :style="{ width: `${segmentWidth(seg)}%` }"
                :title="`${seg.start.toFixed(1)}–${seg.end.toFixed(1)}s · ${seg.emotion}`"
              ></div>
            </div>

            <!-- Tabel segmen -->
            <div class="overflow-x-auto">
              <table class="w-full text-xs">
                <thead>
                  <tr class="text-left text-secondary border-b border-neutral">
                    <th class="py-1.5 pr-2 font-bold whitespace-nowrap">Waktu</th>
                    <th class="py-1.5 pr-2 font-bold">Emosi</th>
                    <th class="py-1.5 pr-2 font-bold whitespace-nowrap">Skor</th>
                    <th class="py-1.5 pr-2 font-bold">SFX</th>
                    <th class="py-1.5 pr-2 font-bold">VFX</th>
                    <th class="py-1.5 font-bold">FX Kamera</th>
                  </tr>
                </thead>
                <tbody>
                  <tr
                    v-for="(seg, i) in effectsData.segments"
                    :key="i"
                    class="border-b border-neutral/50 align-top"
                  >
                    <td class="py-1.5 pr-2 font-mono whitespace-nowrap">
                      {{ seg.start.toFixed(1) }}–{{ seg.end.toFixed(1) }}s
                    </td>
                    <td class="py-1.5 pr-2">
                      <span
                        class="text-[9px] font-bold px-1.5 py-0.5 rounded-none uppercase whitespace-nowrap"
                        :class="emotionBadge(seg.emotion)"
                      >
                        {{ seg.emotion }}
                      </span>
                    </td>
                    <td class="py-1.5 pr-2 font-mono">{{ Math.round(seg.score * 100) }}%</td>
                    <td class="py-1.5 pr-2" :class="cellDimClass('sfx', seg)">
                      <span v-for="entry in byKind(seg, 'sfx')" :key="entry.name" class="flex items-center gap-1">
                        <button
                          v-if="entry.id"
                          class="text-accent hover:text-base-content"
                          title="Putar SFX"
                          @click="previewSfx(entry)"
                        >
                          <IconPlay class="w-3 h-3" />
                        </button>
                        <span>{{ entry.name }}</span>
                        <span v-if="entry.channels" class="text-[9px] text-secondary">({{ entry.channels }})</span>
                      </span>
                      <span v-if="!byKind(seg, 'sfx').length" class="text-secondary">—</span>
                    </td>
                    <td class="py-1.5 pr-2" :class="cellDimClass('vfx', seg)">
                      <span v-for="entry in byKind(seg, 'vfx')" :key="entry.name">{{ entry.name }}</span>
                      <span v-if="!byKind(seg, 'vfx').length" class="text-secondary">—</span>
                    </td>
                    <td class="py-1.5" :class="cellDimClass('builtin', seg)">
                      <span v-for="entry in byKind(seg, 'builtin')" :key="entry.name">{{ entry.name }}</span>
                      <span v-if="!byKind(seg, 'builtin').length" class="text-secondary">—</span>
                    </td>
                  </tr>
                  <tr v-if="!effectsData.segments.length">
                    <td colspan="6" class="py-4 text-center text-secondary">
                      Tidak ada data segmen emosi untuk job ini.
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>
        </div>

        <div class="flex justify-end gap-2 px-4 py-3 border-t border-neutral sticky bottom-0 bg-base-100">
          <CButton variant="secondary" size="sm" :disabled="!effectsData" @click="copySummary">
            <IconCopy class="w-3.5 h-3.5" /> Salin Ringkasan
          </CButton>
          <CButton size="sm" @click="closeInspector">Tutup</CButton>
        </div>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import IconListVideo from "~icons/lucide/list-video";
import IconChevronDown from "~icons/lucide/chevron-down";
import IconActivity from "~icons/lucide/activity";
import IconX from "~icons/lucide/x";
import IconPlay from "~icons/lucide/play";
import IconCopy from "~icons/lucide/copy";
import { readAssetAudio } from "../../composables/useAssets";
import {
  useQueueStore,
  type EffectEntry,
  type EffectSegment,
  type JobEffects,
  type RenderJob,
} from "../../stores/queue";
import { useAppStore } from "../../stores/app";

const queue = useQueueStore();
const appStore = useAppStore();

// --- Inspektor Efek ---
const inspectorJob = ref<RenderJob | null>(null);
const effectsData = ref<JobEffects | null>(null);
const effectsLoading = ref(false);
const filterKind = ref<"all" | "sfx" | "vfx" | "builtin">("all");
const filterOptions = [
  { value: "all" as const, label: "Semua" },
  { value: "sfx" as const, label: "SFX" },
  { value: "vfx" as const, label: "VFX" },
  { value: "builtin" as const, label: "FX Kamera" },
];

const openInspector = async (job: RenderJob) => {
  inspectorJob.value = job;
  effectsData.value = null;
  filterKind.value = "all";
  effectsLoading.value = true;
  try {
    effectsData.value = await queue.fetchEffects(job.id);
  } catch (error) {
    appStore.addToast({ title: "Gagal memuat efek", message: String(error), type: "error" });
  } finally {
    effectsLoading.value = false;
  }
};

const closeInspector = () => {
  inspectorJob.value = null;
  effectsData.value = null;
};

const countKind = (kind: string) =>
  effectsData.value?.effects.filter((e) => e.kind === kind).length ?? 0;

const effectsForSegment = (seg: EffectSegment) =>
  (effectsData.value?.effects ?? []).filter((e) => e.start < seg.end && e.end > seg.start);
const byKind = (seg: EffectSegment, kind: string) =>
  effectsForSegment(seg).filter((e) => e.kind === kind);
const cellDimClass = (kind: string, _seg: EffectSegment) =>
  filterKind.value !== "all" && filterKind.value !== kind ? "opacity-40" : "";

const usedSegmentCount = computed(
  () => effectsData.value?.segments.filter((s) => effectsForSegment(s).length > 0).length ?? 0,
);
const totalDuration = computed(
  () => Math.max(1, ...(effectsData.value?.segments.map((s) => s.end) ?? [1])),
);
const segmentWidth = (seg: EffectSegment) =>
  Math.max(2, ((seg.end - seg.start) / totalDuration.value) * 100);

const emotionBadge = (emotion: string) => {
  switch (emotion) {
    case "happy": return "bg-success/20 text-success";
    case "angry":
    case "fear": return "bg-error/20 text-error";
    case "shock":
    case "confused": return "bg-warning/20 text-warning";
    case "sad": return "bg-accent/20 text-accent";
    default: return "bg-base-300 text-secondary";
  }
};
const emotionBarClass = (emotion: string) => {
  switch (emotion) {
    case "happy": return "bg-success";
    case "angry":
    case "fear": return "bg-error";
    case "shock":
    case "confused": return "bg-warning";
    case "sad": return "bg-accent";
    default: return "bg-base-300";
  }
};

const previewSfx = async (entry: EffectEntry) => {
  if (!entry.id) return;
  try {
    const url = await readAssetAudio("sfx", entry.id);
    await new Audio(url).play();
  } catch (error) {
    appStore.addToast({ title: "Gagal memutar SFX", message: String(error), type: "error" });
  }
};

const copySummary = async () => {
  const data = effectsData.value;
  if (!data) return;
  const lines: string[] = [
    `Job: ${data.job.title || data.job.video_id}`,
    `Status: ${data.job.status} · Jenis: ${data.job.kind}`,
    `SFX: ${countKind("sfx")} · VFX: ${countKind("vfx")} · FX Kamera: ${countKind("builtin")}`,
    "",
  ];
  if (data.diagnosis.length) {
    lines.push("Diagnosis:");
    for (const line of data.diagnosis) lines.push(`- ${line}`);
    lines.push("");
  }
  for (const seg of data.segments) {
    const sfx = byKind(seg, "sfx").map((e) => e.name).join(", ");
    const vfx = byKind(seg, "vfx").map((e) => e.name).join(", ");
    const fx = byKind(seg, "builtin").map((e) => e.name).join(", ");
    lines.push(
      `${seg.start.toFixed(1)}–${seg.end.toFixed(1)}s | ${seg.emotion} ${Math.round(seg.score * 100)}% | SFX: ${sfx || "-"} | VFX: ${vfx || "-"} | FX: ${fx || "-"}`,
    );
  }
  try {
    await navigator.clipboard.writeText(lines.join("\n"));
    appStore.addToast({ title: "Ringkasan disalin", message: "Tempel di mana saja.", type: "success" });
  } catch (error) {
    appStore.addToast({ title: "Gagal menyalin", message: String(error), type: "error" });
  }
};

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
