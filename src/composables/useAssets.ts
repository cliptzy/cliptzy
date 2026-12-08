import { invoke } from "@tauri-apps/api/core";

export type AssetKind = "sfx" | "vfx" | "broll";

export interface AssetItem {
  id: string;
  name: string;
  kind: AssetKind;
  file: string;
  exists: boolean;
  enabled: boolean;
  emotions: string[];
  duration_sec?: number | null;
  size_bytes?: number | null;
  source: string;
  builtin: boolean;
}

export interface MyInstantsSound {
  id: string;
  title: string;
  mp3: string;
  url?: string;
  duration?: number | null;
}

export interface DownloadFailure {
  title: string;
  reason: string;
}

export interface DownloadSummary {
  downloaded: number;
  skipped: number;
  failed: DownloadFailure[];
}

export interface AssetDownloadProgress {
  step: string;
  progress: number;
}

export interface VfxSearchItem {
  id: string;
  name: string;
  tags: string[];
  file_ext: string;
  url: string;
}

export interface VfxMetadataUpdate {
  name: string;
  key_color: string;
  emotions: string[];
  description: string;
  enabled: boolean;
}

export const listAssets = (kind: AssetKind) =>
  invoke<AssetItem[]>("list_assets", { kind });

export const importAsset = (
  kind: AssetKind,
  sourcePath: string,
  emotions: string[] = [],
  suggestedName?: string,
) =>
  invoke<AssetItem>("import_asset", {
    kind,
    sourcePath,
    emotions,
    suggestedName: suggestedName ?? null,
  });

export const deleteAsset = (kind: AssetKind, id: string) =>
  invoke<void>("delete_asset", { kind, id });

export const setAssetEmotions = (kind: AssetKind, id: string, emotions: string[]) =>
  invoke<void>("set_asset_emotions", { kind, id, emotions });

export const toggleAsset = (kind: AssetKind, id: string, enabled: boolean) =>
  invoke<void>("toggle_asset", { kind, id, enabled });

export const searchMyInstants = (query: string, page = 1) =>
  invoke<MyInstantsSound[]>("search_myinstants", { query, page });

export const downloadMyInstantsSfx = (
  items: MyInstantsSound[],
  emotions: string[],
) => invoke<DownloadSummary>("download_myinstants_sfx", { items, emotions });

export const openAssetsFolder = (kind: AssetKind) =>
  invoke<void>("open_assets_folder", { kind });

export const readAssetAudio = (kind: AssetKind, id: string) =>
  invoke<string>("read_asset_audio", { kind, id });

export const searchVfx = (query: string, page = 1) =>
  invoke<VfxSearchItem[]>("search_vfx", { query, page });

export const downloadVfx = (items: VfxSearchItem[], emotions: string[]) =>
  invoke<DownloadSummary>("download_vfx", { items, emotions });

export const updateVfxMetadata = (
  kind: AssetKind,
  id: string,
  metadata: VfxMetadataUpdate,
) => invoke<void>("update_vfx_metadata", { kind, id, ...metadata });

const KEYWORD_EMOTIONS: Array<[RegExp, string]> = [
  [/vine.?boom|plot twist|shock|kaget|woah|terkejut|jump.?scare/i, "shock"],
  [/scream|teriak|panic|panic|takut|horor|scared/i, "fear"],
  [/laugh|haha|ketawa|ngakak|risitas|hehe/i, "happy"],
  [/cry|sedih|menangis|sad|disappoint|kecewa/i, "sad"],
  [/huh|bingung|confused|what|eh\?/i, "confused"],
  [/bruh|anjir|marah|angry|rage|slam/i, "angry"],
  [/yes|nice|wow|mantap|good|success|yeah/i, "happy"],
];

/** Tag emosi otomatis dari judul/query; bisa diedit user di UI. */
export function guessEmotions(text: string): string[] {
  const found = new Set<string>();
  for (const [pattern, emotion] of KEYWORD_EMOTIONS) {
    if (pattern.test(text)) found.add(emotion);
  }
  return found.size > 0 ? [...found] : ["neutral"];
}

export const EMOTION_OPTIONS = [
  "neutral",
  "happy",
  "angry",
  "shock",
  "fear",
  "sad",
  "confused",
];
