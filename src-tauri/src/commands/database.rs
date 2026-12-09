use crate::error::CliptzyError;
use rusqlite::{params, OptionalExtension};

#[derive(serde::Serialize)]
pub struct TableInfo {
    pub name: String,
    pub count: i64,
}

#[derive(serde::Serialize)]
pub struct DatabaseInfo {
    pub path: String,
    pub size_bytes: u64,
}

fn db_path() -> std::path::PathBuf {
    crate::paths::app_data_dir().join("cliptzy.sqlite3")
}

#[tauri::command]
pub async fn list_job_history() -> Result<Vec<serde_json::Value>, CliptzyError> {
    crate::db::with_async(|conn| {
        let mut stmt = conn.prepare(
            "SELECT payload_json FROM jobs ORDER BY updated_at DESC LIMIT 200",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&row?) {
                out.push(value);
            }
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn database_info() -> Result<DatabaseInfo, CliptzyError> {
    let path = db_path();
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(DatabaseInfo {
        path: path.to_string_lossy().to_string(),
        size_bytes: size,
    })
}

#[tauri::command]
pub async fn list_tables() -> Result<Vec<TableInfo>, CliptzyError> {
    crate::db::with_async(|conn| {
        let mut names: Vec<String> = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )?;
            for row in stmt.query_map([], |row| row.get::<_, String>(0))? {
                names.push(row?);
            }
        }
        let mut out = Vec::new();
        for name in names {
            let count: i64 = conn.query_row(
                &format!("SELECT COUNT(*) FROM \"{}\"", name.replace('"', "")),
                [],
                |row| row.get(0),
            )?;
            out.push(TableInfo { name, count });
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn export_database(destination: String) -> Result<String, CliptzyError> {
    let target = destination.clone();
    crate::db::with_async(move |conn| {
        conn.execute("VACUUM INTO ?1", params![target])?;
        Ok(destination)
    })
    .await
}

#[tauri::command]
pub async fn import_database(source: String) -> Result<(), CliptzyError> {
    if !std::path::Path::new(&source).exists() {
        return Err(CliptzyError::FileNotFound(source));
    }
    crate::db::with_async(move |conn| {
        let attach = format!("ATTACH DATABASE ?1 AS imported");
        conn.execute(&attach, params![source])?;
        let tx = conn.unchecked_transaction()?;
        for table in ["settings", "assets", "asset_emotions", "jobs", "cache_entries", "download_queue"] {
            let columns = match table {
                "settings" => "key, value_json, updated_at",
                "assets" => "id, kind, name, file_path, key_color, description, tags_json, source, duration_sec, size_bytes, enabled, created_at, updated_at",
                "asset_emotions" => "asset_id, emotion",
                "jobs" => "id, video_id, mode, status, payload_json, created_at, updated_at",
                "cache_entries" => "cache_key, kind, payload_json, payload_blob, fingerprint, created_at, expires_at",
                _ => "id, kind, source, query, status, progress, payload_json, created_at, updated_at",
            };
            let sql = format!(
                "INSERT OR REPLACE INTO main.{table} ({columns}) SELECT {columns} FROM imported.{table}"
            );
            tx.execute(&sql, [])?;
        }
        tx.commit()?;
        conn.execute_batch("DETACH DATABASE imported")?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn vacuum_database() -> Result<(), CliptzyError> {
    crate::db::with_async(|conn| {
        conn.execute_batch("VACUUM")?;
        Ok(())
    })
    .await
}

/// Hapus data tertentu yang dapat memengaruhi hasil output klip.
/// Target divalidasi ketat di backend; nilai tak dikenal ditolak.
#[tauri::command]
pub async fn purge_data(target: String) -> Result<usize, CliptzyError> {
    crate::db::with_async(move |conn| {
        let removed = match target.as_str() {
            // Hasil transkripsi Whisper (dipakai subtitle & emosi teks).
            "transcripts" => conn.execute(
                "DELETE FROM cache_entries WHERE kind='pipeline' AND cache_key LIKE '%transcript_%'",
                [],
            )?,
            // Analisis emosi + jadwal SFX/VFX yang diturunkan darinya.
            "emotions" => conn.execute(
                "DELETE FROM cache_entries WHERE kind='pipeline' AND cache_key LIKE '%emotions_%'",
                [],
            )?,
            // Seluruh cache pipeline job (transkrip, emosi, sinkronisasi restreamer, dll.).
            "pipeline_cache" => conn.execute("DELETE FROM cache_entries WHERE kind='pipeline'", [])?,
            // Cache pencarian aset MyInstants/VFX.
            "search_cache" => conn.execute(
                "DELETE FROM cache_entries WHERE kind IN ('myinstants_search','vfx_search')",
                [],
            )?,
            // Riwayat job untuk Dashboard/Library.
            "jobs" => conn.execute("DELETE FROM jobs", [])?,
            // Antrean render: hanya job yang sudah selesai agar job aktif tidak rusak.
            "render_queue" => {
                conn.execute(
                    "DELETE FROM job_logs WHERE job_id IN
                        (SELECT id FROM render_jobs WHERE status IN ('done','failed','cancelled'))",
                    [],
                )? + conn.execute(
                    "DELETE FROM render_jobs WHERE status IN ('done','failed','cancelled')",
                    [],
                )?
            }
            // Riwayat unduhan aset SFX/VFX.
            "download_queue" => conn.execute("DELETE FROM download_queue", [])?,
            other => {
                return Err(CliptzyError::Config(format!(
                    "Target purge tidak dikenal: {}",
                    other
                )));
            }
        };
        Ok(removed)
    })
    .await
}

#[tauri::command]
pub async fn clear_cache(kind: Option<String>) -> Result<usize, CliptzyError> {
    crate::db::with_async(move |conn| {
        let removed = match kind {
            Some(kind) => conn.execute("DELETE FROM cache_entries WHERE kind=?1", params![kind])?,
            None => conn.execute("DELETE FROM cache_entries", [])?,
        };
        Ok(removed)
    })
    .await
}

#[tauri::command]
pub async fn get_setting(key: String) -> Result<Option<String>, CliptzyError> {
    crate::db::with_async(move |conn| {
        Ok(conn.query_row("SELECT value_json FROM settings WHERE key=?1", params![key], |row| row.get(0))
            .optional()?)
    })
    .await
}

#[tauri::command]
pub async fn set_setting(key: String, value_json: String) -> Result<(), CliptzyError> {
    crate::db::with_async(move |conn| {
        conn.execute(
            "INSERT INTO settings(key,value_json,updated_at) VALUES(?1,?2,?3)
             ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json, updated_at=excluded.updated_at",
            params![key, value_json, crate::db::now_millis()],
        )?;
        Ok(())
    })
    .await
}
