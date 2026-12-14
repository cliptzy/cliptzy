import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";

export interface SubtitleConfig {
  enabled: boolean;
  style: string;
  whisper_model: string;
  font: string;
  fonts_dir: string | null;
  location: string;
  delay: number;
  font_size: number;
  color: string;
  bg_color: string;
  border_style: number;
  animation: string;
  max_words: number;
}

export interface AIConfig {
  provider: string;
  ollama_host: string;
  ollama_model: string;
  gemini_key: string;
  gemini_model: string;
  openai_key: string;
  openai_model: string;
  openai_base_url: string;
  use_emotion_detection: boolean;
  use_voice_analysis: boolean;
  use_audio_analysis: boolean;
  use_text_analysis: boolean;
  use_add_meme: boolean;
  use_builtin_fx: boolean;
  use_sfx: boolean;
  use_broll: boolean;
  auto_fetch_sfx: boolean;
  max_auto_sfx_per_clip: number;
}

export interface CompilationConfig {
  compilation_type: string;
  ordering: string;
  numbering_duration: number;
  use_subtitle: boolean;
  crop_mode: string;
  /** Batas durasi segmen (detik). 0 = tidak terbatas (mode reaksi). */
  max_segment_duration: number;
}

export interface AppConfig {
  output_dir: string;
  min_duration: number;
  padding: number;

  intro_video: string | null;
  outro_video: string | null;
  watermark_image: string | null;
  watermark_position: string;
  burn_watermark: boolean;
  burn_subtitle: boolean;

  output_ratio: string;
  out_width: number | null;
  out_height: number | null;

  job_dir: string;
  crop_mode: string;
  face_tracking_mode: string;
  broll_dir: string;
  sfx_dir: string;
  vfx_dir: string;
  render_concurrency: number;

  hw_accel: string;
  debug_mode: boolean;

  browser: string | null;

  subtitle: SubtitleConfig;
  ai: AIConfig;
  compilation: CompilationConfig;
}

const defaultSettings: AppConfig = {
  output_dir: "output",
  min_duration: 60,
  padding: 10,

  intro_video: null,
  outro_video: null,
  watermark_image: null,
  watermark_position: "center",
  burn_watermark: true,
  burn_subtitle: true,

  output_ratio: "9:16",
  out_width: 720,
  out_height: 1280,

  job_dir: "",
  crop_mode: "default",
  face_tracking_mode: "cinematic",
  broll_dir: "assets/broll",
  sfx_dir: "assets/sfx",
  vfx_dir: "assets/video_effects",
  render_concurrency: 2,

  hw_accel: "cpu",
  debug_mode: false,

  browser: null,

  subtitle: {
    enabled: true,
    style: "plain",
    whisper_model: "large-v3-turbo",
    font: "Arial",
    fonts_dir: null,
    location: "bottom",
    delay: 0.0,
    font_size: 60,
    color: "&H0000FFFF",
    bg_color: "&H80000000",
    border_style: 3,
    animation: "none",
    max_words: 3,
  },
  ai: {
    provider: "ollama",
    ollama_host: "http://localhost:11434",
    ollama_model: "llama3",
    gemini_key: "",
    gemini_model: "gemini-1.5-flash",
    openai_key: "",
    openai_model: "gpt-4o-mini",
    openai_base_url: "",
    use_emotion_detection: true,
    use_voice_analysis: true,
    use_audio_analysis: true,
    use_text_analysis: true,
    use_add_meme: true,
    use_builtin_fx: true,
    use_sfx: true,
    use_broll: true,
    auto_fetch_sfx: true,
    max_auto_sfx_per_clip: 3,
  },
  compilation: {
    compilation_type: "reaction",
    ordering: "countdown",
    numbering_duration: 3.0,
    use_subtitle: true,
    crop_mode: "none",
    max_segment_duration: 0,
  },
};

import { useAppStore } from "./app";

export const useSettingsStore = defineStore("settings", () => {
  const config = ref<AppConfig>(defaultSettings);
  const isLoaded = ref(false);
  const appStore = useAppStore();

  const loadFromBackend = async () => {
    try {
      const json = await invoke<string>("load_config_file");
      config.value = JSON.parse(json) as AppConfig;
    } catch (e) {
      console.error("Failed to load config from backend, using defaults:", e);
      config.value = defaultSettings;
    } finally {
      isLoaded.value = true;
    }
  };

  const toDict = () => {
    return JSON.parse(JSON.stringify(config.value));
  };

  const setRatioPreset = (preset: string) => {
    config.value.output_ratio = preset;
    if (preset === "9:16") {
      config.value.out_width = 720;
      config.value.out_height = 1280;
    } else if (preset === "1:1") {
      config.value.out_width = 720;
      config.value.out_height = 720;
    } else if (preset === "16:9") {
      config.value.out_width = 1280;
      config.value.out_height = 720;
    } else if (preset === "original") {
      config.value.out_width = null;
      config.value.out_height = null;
    }
  };

  let debounceTimer: any = null;
  // Watch for changes and sync to Rust backend ONLY if initial load is done
  watch(
    () => config.value,
    (newConfig) => {
      if (!isLoaded.value) return; // Jangan save config default saat aplikasi baru start

      if (debounceTimer) clearTimeout(debounceTimer);
      debounceTimer = setTimeout(async () => {
        try {
          await invoke("save_config_file", {
            configJson: JSON.stringify(newConfig),
          });
          appStore.addToast({
            title: "Pengaturan Tersimpan",
            message: "Konfigurasi berhasil disinkronisasi ke engine Rust.",
            type: "success",
            duration: 3000,
          });
        } catch (e: any) {
          appStore.addToast({
            title: "Gagal Menyimpan",
            message: String(e),
            type: "error",
            duration: 5000,
          });
          console.error("Failed to save config to backend:", e);
        }
      }, 1500);
    },
    { deep: true },
  );

  return {
    config,
    isLoaded,
    loadFromBackend,
    toDict,
    setRatioPreset,
  };
});
