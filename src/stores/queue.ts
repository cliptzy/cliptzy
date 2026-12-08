import { defineStore } from "pinia";
import { onUnmounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface RenderJob {
  id: string;
  kind: string;
  video_id: string;
  segment_index?: number | null;
  title: string;
  status: "queued" | "running" | "done" | "failed" | "cancelled" | string;
  progress: number;
  stage: string;
  label: string;
  output_path?: string | null;
  error?: string | null;
  created_at: number;
  started_at?: number | null;
  finished_at?: number | null;
  updated_at: number;
}

export interface JobLogEntry {
  id: number;
  ts: number;
  stage: string;
  level: string;
  message: string;
  detail?: string | null;
}

export interface EffectSegment {
  start: number;
  end: number;
  emotion: string;
  score: number;
}

export interface EffectEntry {
  id?: string | null;
  kind: "sfx" | "vfx" | "builtin" | string;
  name: string;
  start: number;
  end: number;
  duration: number;
  source: string;
  channels?: string | null;
}

export interface JobEffects {
  job: RenderJob;
  segments: EffectSegment[];
  effects: EffectEntry[];
  diagnosis: string[];
}

interface ProgressPayload {
  stage: string;
  label: string;
  current: number;
  total: number;
  detail?: string | null;
  jobId?: string | null;
}

let syntheticSeq = -1;

export const useQueueStore = defineStore("queue", () => {
  const jobs = ref<RenderJob[]>([]);
  const logs = ref<Record<string, JobLogEntry[]>>({});
  const expanded = ref<Record<string, boolean>>({});
  const isLoading = ref(false);
  let unlisten: UnlistenFn | null = null;

  const activeJobs = () =>
    jobs.value.filter((j) => j.status === "running" || j.status === "queued");

  const loadJobs = async () => {
    isLoading.value = true;
    try {
      jobs.value = await invoke<RenderJob[]>("list_render_jobs");
    } catch (error) {
      console.error("Gagal memuat antrean render:", error);
    } finally {
      isLoading.value = false;
    }
  };

  const toggleLog = async (job: RenderJob) => {
    const open = !expanded.value[job.id];
    expanded.value = { ...expanded.value, [job.id]: open };
    if (open && !logs.value[job.id]) {
      try {
        logs.value = {
          ...logs.value,
          [job.id]: await invoke<JobLogEntry[]>("get_job_log", {
            jobId: job.id,
            afterId: 0,
          }),
        };
      } catch (error) {
        console.error("Gagal memuat log job:", error);
      }
    }
  };

  const cancelJob = async (jobId: string) => {
    await invoke("cancel_render_job", { jobId });
    await loadJobs();
  };

  const retryJob = async (jobId: string) => {
    await invoke("retry_render_job", { jobId });
    await loadJobs();
  };

  const clearFinished = async () => {
    await invoke("clear_finished_jobs");
    await loadJobs();
  };

  const fetchEffects = async (jobId: string) =>
    invoke<JobEffects>("get_job_effects", { jobId });

  const startListening = async () => {
    if (unlisten) return;
    unlisten = await listen<ProgressPayload>("clip-progress", (event) => {
      const payload = event.payload;
      if (!payload.jobId) return;
      const job = jobs.value.find((j) => j.id === payload.jobId);
      if (job) {
        if (payload.total > 0) {
          job.progress = (payload.current / payload.total) * 100;
        }
        job.stage = payload.stage;
        job.label = payload.label;
        if (job.status === "queued") job.status = "running";
        if (payload.current >= payload.total && payload.total > 0) {
          void loadJobs();
        }
      }
      if (expanded.value[payload.jobId]) {
        const entry: JobLogEntry = {
          id: syntheticSeq--,
          ts: Math.floor(Date.now() / 1000),
          stage: payload.stage,
          level: "info",
          message: payload.label,
          detail: payload.detail ?? null,
        };
        logs.value = {
          ...logs.value,
          [payload.jobId]: [...(logs.value[payload.jobId] ?? []), entry].slice(-300),
        };
      }
    });
  };

  const stopListening = () => {
    unlisten?.();
    unlisten = null;
  };

  onUnmounted(stopListening);

  return {
    jobs,
    logs,
    expanded,
    isLoading,
    activeJobs,
    loadJobs,
    toggleLog,
    cancelJob,
    retryJob,
    clearFinished,
    fetchEffects,
    startListening,
    stopListening,
  };
});
