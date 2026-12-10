use crate::error::CliptzyError;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

static DB: OnceLock<DbHandle> = OnceLock::new();

#[derive(Clone)]
pub struct DbHandle {
    conn: Arc<Mutex<Connection>>,
}

impl DbHandle {
    pub fn open(path: &Path) -> Result<Self, CliptzyError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA busy_timeout=5000;
             PRAGMA foreign_keys=ON;
             PRAGMA synchronous=NORMAL;",
        )?;
        let handle = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        handle.migrate_schema()?;
        Ok(handle)
    }

    fn migrate_schema(&self) -> Result<(), CliptzyError> {
        let conn = self.conn.lock().map_err(lock_error)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 3 {
            // migrations.sql idempoten (IF NOT EXISTS) — aman dijalankan ulang dari v1/v2.
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(include_str!("migrations.sql"))?;
            tx.pragma_update(None, "user_version", 3)?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn with<T, F>(&self, f: F) -> Result<T, CliptzyError>
    where
        F: FnOnce(&Connection) -> Result<T, CliptzyError>,
    {
        let conn = self.conn.lock().map_err(lock_error)?;
        f(&conn)
    }
}

fn lock_error<T: std::fmt::Display>(error: T) -> CliptzyError {
    CliptzyError::Internal(format!("Database lock error: {}", error))
}

pub fn init(path: &Path) -> Result<(), CliptzyError> {
    let handle = DbHandle::open(path)?;
    handle.migrate_legacy()?;
    // Job render dari proses sebelumnya tidak mungkin masih berjalan:
    // tandai gagal agar tidak menggantung di halaman Library setelah restart.
    let _ = handle.with(|conn| {
        conn.execute(
            "UPDATE render_jobs SET status='failed',
                error='Aplikasi ditutup saat render masih berjalan',
                finished_at=?1, updated_at=?1
             WHERE status IN ('running','queued')",
            rusqlite::params![now_millis()],
        )?;
        Ok(())
    });
    DB.set(handle)
        .map_err(|_| CliptzyError::Internal("Database sudah diinisialisasi".to_string()))
}

pub fn handle() -> Result<&'static DbHandle, CliptzyError> {
    DB.get()
        .ok_or_else(|| CliptzyError::Internal("Database belum diinisialisasi".to_string()))
}

pub fn with<T, F>(f: F) -> Result<T, CliptzyError>
where
    F: FnOnce(&Connection) -> Result<T, CliptzyError>,
{
    handle()?.with(f)
}

/// Akses DB dari command async tanpa mem-blok tokio worker.
pub async fn with_async<T, F>(f: F) -> Result<T, CliptzyError>
where
    T: Send + 'static,
    F: FnOnce(&Connection) -> Result<T, CliptzyError> + Send + 'static,
{
    let handle = handle()?.clone();
    tokio::task::spawn_blocking(move || handle.with(f))
        .await
        .map_err(|e| CliptzyError::Internal(format!("DB task gagal: {}", e)))?
}

pub fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl DbHandle {
    /// Migrasi data lama (JSON) ke SQLite. Dijalankan sekali saat init.
    /// File lama tidak dihapus; hanya disalin.
    fn migrate_legacy(&self) -> Result<(), CliptzyError> {
        let app = crate::paths::app_data_dir();

        self.with(|conn| {
            let has_config: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM settings WHERE key='app_config')",
                [],
                |row| row.get(0),
            )?;
            if !has_config {
                let path = app.join("config.json");
                let value = if path.exists() {
                    std::fs::read_to_string(&path)?
                } else {
                    "{}".to_string()
                };
                conn.execute(
                    "INSERT INTO settings(key,value_json,updated_at) VALUES('app_config',?1,?2)",
                    params![value, now_millis()],
                )?;
                if path.exists() {
                    let backup = path.with_extension("json.bak");
                    if !backup.exists() {
                        let _ = std::fs::copy(&path, &backup);
                    }
                }
            }

            // Migrasi katalog hanya sekali: jangan duplikasi entri setiap startup.
            let asset_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0))?;
            let legacy_assets: Vec<(&str, std::path::PathBuf)> = if asset_count == 0 {
                vec![
                    ("sfx", app.join("assets/sfx.json")),
                    ("vfx", app.join("assets/video_effects.json")),
                ]
            } else {
                Vec::new()
            };
            for (kind, file) in legacy_assets {
                if !file.exists() {
                    continue;
                }
                let raw = std::fs::read_to_string(&file)?;
                let effects: Vec<crate::processing::effects::VideoEffect> =
                    serde_json::from_str(&raw).unwrap_or_default();
                if effects.is_empty() {
                    continue;
                }
                let tx = conn.unchecked_transaction()?;
                for effect in effects {
                    let id = effect
                        .id
                        .clone()
                        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                    let file_path = effect.resolve_path().to_string_lossy().to_string();
                    tx.execute(
                        "INSERT OR IGNORE INTO assets(
                            id, kind, name, file_path, key_color, description, tags_json,
                            source, duration_sec, size_bytes, enabled, created_at, updated_at
                        ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                        params![
                            id,
                            kind,
                            effect.name,
                            file_path,
                            effect.key_color,
                            effect.description,
                            serde_json::to_string(&effect.tags)?,
                            effect.source,
                            crate::processing::effects::probe_duration(Path::new(&file_path)),
                            std::fs::metadata(&file_path).ok().map(|m| m.len() as i64),
                            effect.enabled as i64,
                            now_millis(),
                            now_millis(),
                        ],
                    )?;
                    for emotion in effect.emotions {
                        tx.execute(
                            "INSERT OR IGNORE INTO asset_emotions(asset_id, emotion) VALUES(?1,?2)",
                            params![id, emotion],
                        )?;
                    }
                }
                tx.commit()?;
            }

            // Cache pencarian & pipeline lama (sekali saja; INSERT OR REPLACE idempoten
            // tapi membaca ulang file lama setiap startup tidak perlu).
            let cache_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM cache_entries", [], |row| row.get(0))?;
            if cache_count > 0 {
                let _: Option<i64> = conn
                    .query_row("SELECT 1 FROM settings LIMIT 1", [], |row| row.get(0))
                    .optional()?;
                return Ok(());
            }
            let mut cache_files = Vec::new();
            for dir in [app.join("cache/myinstants"), app.join("cache/vfx")] {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            let kind = if path.to_string_lossy().contains("myinstants") {
                                "myinstants_search"
                            } else {
                                "vfx_search"
                            };
                            cache_files.push((kind, path));
                        }
                    }
                }
            }
            if let Ok(jobs_dir) = std::fs::read_dir(app.join("jobs")) {
                for job in jobs_dir.flatten() {
                    let dir = job.path().join("cache");
                    if let Ok(entries) = std::fs::read_dir(dir) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.is_file() {
                                cache_files.push(("pipeline", path));
                            }
                        }
                    }
                }
            }
            for (kind, path) in cache_files {
                let key = path.to_string_lossy().to_string();
                let is_text = path.extension().and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("json"))
                    .unwrap_or(false);
                if is_text {
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        conn.execute(
                            "INSERT OR REPLACE INTO cache_entries(cache_key,kind,payload_json,created_at) VALUES(?1,?2,?3,?4)",
                            params![key, kind, text, now_millis()],
                        )?;
                    }
                } else if let Ok(bytes) = std::fs::read(&path) {
                    conn.execute(
                        "INSERT OR REPLACE INTO cache_entries(cache_key,kind,payload_blob,created_at) VALUES(?1,?2,?3,?4)",
                        params![key, kind, bytes, now_millis()],
                    )?;
                }
            }

            let _: Option<i64> = conn
                .query_row("SELECT 1 FROM settings LIMIT 1", [], |row| row.get(0))
                .optional()?;
            Ok(())
        })
    }
}
