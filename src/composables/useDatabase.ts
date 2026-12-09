import { invoke } from "@tauri-apps/api/core";

export interface TableInfo {
  name: string;
  count: number;
}

export interface DatabaseInfo {
  path: string;
  size_bytes: number;
}

export const listJobHistory = () => invoke<Record<string, unknown>[]>("list_job_history");
export const databaseInfo = () => invoke<DatabaseInfo>("database_info");
export const listTables = () => invoke<TableInfo[]>("list_tables");
export const exportDatabase = (destination: string) =>
  invoke<string>("export_database", { destination });
export const importDatabase = (source: string) =>
  invoke<void>("import_database", { source });
export const vacuumDatabase = () => invoke<void>("vacuum_database");
export const clearCache = (kind?: string) =>
  invoke<number>("clear_cache", { kind: kind ?? null });
export const purgeData = (target: string) => invoke<number>("purge_data", { target });
export const getSetting = (key: string) =>
  invoke<string | null>("get_setting", { key });
export const setSetting = (key: string, valueJson: string) =>
  invoke<void>("set_setting", { key, valueJson });
