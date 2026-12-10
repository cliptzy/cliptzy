use crate::config::models::AIConfig;
use crate::error::CliptzyError;
use rusqlite::OptionalExtension;
use serde::{de::DeserializeOwned, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct FileFingerprint {
    pub size: u64,
    pub modified_secs: u64,
}

pub fn cache_dir(job_dir: &Path) -> PathBuf {
    job_dir.join("cache")
}

pub fn cache_file(job_dir: &Path, name: &str) -> PathBuf {
    cache_dir(job_dir).join(name)
}

pub fn fingerprint(path: &Path) -> Option<FileFingerprint> {
    let meta = std::fs::metadata(path).ok()?;
    let modified_secs = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(FileFingerprint {
        size: meta.len(),
        modified_secs,
    })
}

pub fn hash_payload(payload: &str) -> String {
    let mut hasher = DefaultHasher::new();
    payload.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub fn sanitize_cache_token(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Cache pipeline disimpan di SQLite (`cache_entries`), bukan file JSON.
/// Signature lama dipertahankan agar pemanggil di `clip/*` tidak berubah.
pub fn read_json_cache<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let key = path.to_string_lossy().to_string();
    let raw: String = crate::db::with(|conn| {
        Ok(conn.query_row(
            "SELECT payload_json FROM cache_entries
             WHERE cache_key=?1 AND (expires_at IS NULL OR expires_at > ?2)",
            rusqlite::params![key, crate::db::now_millis()],
            |row| row.get(0),
        )
        .optional()?)
    })
    .ok()??;

    match serde_json::from_str(&raw) {
        Ok(value) => Some(value),
        Err(e) => {
            log::warn!("Cache rusak untuk {:?}, akan diabaikan: {}", path, e);
            None
        }
    }
}

pub fn write_json_cache<T: Serialize>(path: &Path, value: &T) -> Result<(), CliptzyError> {
    let key = path.to_string_lossy().to_string();
    let content = serde_json::to_string(value)?;
    crate::db::with(|conn| {
        conn.execute(
            "INSERT INTO cache_entries(cache_key,kind,payload_json,created_at)
             VALUES(?1,'pipeline',?2,?3)
             ON CONFLICT(cache_key) DO UPDATE SET payload_json=excluded.payload_json,
                created_at=excluded.created_at",
            rusqlite::params![key, content, crate::db::now_millis()],
        )?;
        Ok(())
    })
}

/// Hapus entri transcript lama milik model Whisper lain untuk satu job/segmen.
/// Dipanggil setelah transkripsi model aktif sukses agar hanya satu versi
/// transcript yang tersimpan per segmen — mencegah kebingungan saat ganti model.
pub fn prune_other_transcripts(job_dir: &Path, idx: u32, keep_model_token: &str) -> usize {
    let prefix = cache_file(job_dir, &format!("transcript_{}_", idx))
        .to_string_lossy()
        .to_string();
    crate::db::with(|conn| {
        Ok(conn
            .execute(
                "DELETE FROM cache_entries WHERE kind='pipeline'
                 AND cache_key LIKE ?1 AND cache_key <> ?2",
                rusqlite::params![format!("{}%", prefix), keep_model_token],
            )
            .unwrap_or(0))
    })
    .unwrap_or(0)
}

pub fn is_fingerprint_valid(cached: &FileFingerprint, source_path: &Path) -> bool {
    fingerprint(source_path)
        .map(|current| current == *cached)
        .unwrap_or(false)
}

pub fn ai_model_name(config: &AIConfig) -> String {
    match config.provider.as_str() {
        "ollama" => {
            if config.ollama_model.is_empty() {
                "default".to_string()
            } else {
                config.ollama_model.clone()
            }
        }
        "openai" => {
            if config.openai_model.is_empty() {
                "gpt-4o-mini".to_string()
            } else {
                config.openai_model.clone()
            }
        }
        "gemini" => {
            if config.gemini_model.is_empty() {
                "gemini-1.5-flash".to_string()
            } else {
                config.gemini_model.clone()
            }
        }
        other => other.to_string(),
    }
}
