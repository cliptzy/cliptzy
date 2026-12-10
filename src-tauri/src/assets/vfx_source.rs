use crate::assets::catalog;
use crate::assets::models::{
    AssetDownloadProgress, AssetKind, DownloadFailure, DownloadSummary, VfxSearchItem,
    VfxSearchItemRaw, VfxSearchResponse,
};
use crate::assets::tags::tags_to_emotions;
use crate::error::CliptzyError;
use crate::processing::effects::VideoEffect;
use futures_util::StreamExt;
use rusqlite::OptionalExtension;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;
use tauri::Emitter;

const API_BASE: &str = "https://reaction-meme-server-api.vercel.app";
const MAX_PARALLEL: usize = 3;
const CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const PAGE_DELAY: Duration = Duration::from_millis(300);

fn client() -> Result<reqwest::Client, CliptzyError> {
    reqwest::Client::builder()
        .user_agent("Cliptzy/0.1 (+https://github.com/cliptzy/cliptzy)")
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| CliptzyError::Internal(format!("Gagal membuat HTTP client: {}", e)))
}

fn urlencoding(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect()
}

fn slug(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    cleaned.trim().replace(' ', "_").to_lowercase()
}

fn cache_key(query: &str, page: u32) -> String {
    format!("vfx:{}:{}", query.to_lowercase(), page)
}

fn read_cache(query: &str, page: u32) -> Option<Vec<VfxSearchItem>> {
    let key = cache_key(query, page);
    let row: (String, Option<i64>) = crate::db::with(|conn| {
        Ok(conn.query_row(
            "SELECT payload_json, expires_at FROM cache_entries WHERE cache_key=?1",
            rusqlite::params![key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
    })
    .ok()??;
    if let Some(expires) = row.1 {
        if crate::db::now_millis() > expires {
            return None;
        }
    }
    serde_json::from_str(&row.0).ok()
}

fn write_cache(query: &str, page: u32, items: &[VfxSearchItem]) {
    let key = cache_key(query, page);
    let payload = serde_json::to_string(items).unwrap_or_default();
    let expires = crate::db::now_millis() + CACHE_TTL.as_millis() as i64;
    if let Err(e) = crate::db::with(|conn| {
        conn.execute(
            "INSERT INTO cache_entries(cache_key,kind,payload_json,created_at,expires_at)
             VALUES(?1,'vfx_search',?2,?3,?4)
             ON CONFLICT(cache_key) DO UPDATE SET payload_json=excluded.payload_json,
                created_at=excluded.created_at, expires_at=excluded.expires_at",
            rusqlite::params![key, payload, crate::db::now_millis(), expires],
        )?;
        Ok(())
    }) {
        log::warn!("Gagal menulis cache VFX: {}", e);
    }
}

fn to_item(raw: VfxSearchItemRaw) -> VfxSearchItem {
    VfxSearchItem {
        id: raw.id.to_string(),
        name: raw.name,
        tags: raw.tags,
        file_ext: raw.file_ext,
        url: raw.url,
    }
}

pub async fn search(query: &str, page: u32) -> Result<Vec<VfxSearchItem>, CliptzyError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(CliptzyError::Config("Query pencarian VFX kosong".to_string()));
    }
    let page = page.max(1);
    if let Some(cached) = read_cache(query, page) {
        return Ok(cached);
    }

    tokio::time::sleep(PAGE_DELAY).await;
    let url = format!(
        "{}/search?query={}&media_type=video&page={}&per_page=20",
        API_BASE,
        urlencoding(query),
        page
    );
    let response = client()?
        .get(&url)
        .send()
        .await
        .map_err(|e| CliptzyError::Download(format!("Gagal mencari VFX: {}", e)))?;
    if !response.status().is_success() {
        return Err(CliptzyError::Download(format!(
            "Sumber VFX mengembalikan HTTP {}",
            response.status()
        )));
    }
    let parsed: VfxSearchResponse = response
        .json()
        .await
        .map_err(|e| CliptzyError::Download(format!("Respons VFX tidak valid: {}", e)))?;

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for raw in parsed.payload.results {
        if raw.url.is_empty() || raw.name.is_empty() {
            continue;
        }
        if !raw.file_ext.is_empty()
            && !matches!(raw.file_ext.to_lowercase().as_str(), "mp4" | "mov" | "webm" | "m4v")
        {
            continue;
        }
        let item = to_item(raw);
        if seen.insert(item.id.clone()) {
            items.push(item);
        }
    }
    write_cache(query, page, &items);
    Ok(items)
}

fn vfx_dir() -> Result<PathBuf, CliptzyError> {
    let config = crate::config::models::AppConfig::load()?;
    Ok(crate::paths::app_data_dir().join(config.vfx_dir))
}

/// Unduh banyak klip VFX sekaligus.
pub async fn download_vfx(
    items: Vec<VfxSearchItem>,
    extra_emotions: Vec<String>,
    app: &tauri::AppHandle,
) -> Result<DownloadSummary, CliptzyError> {
    std::fs::create_dir_all(vfx_dir()?)?;

    let mut seen = HashSet::new();
    let mut tasks = Vec::new();
    let mut skipped = 0usize;
    for item in items {
        let ext = if item.file_ext.is_empty() {
            "mp4".to_string()
        } else {
            item.file_ext.clone()
        };
        let file = format!("{}__{}.{}", item.id, slug(&item.name), ext);
        if !seen.insert(file.clone()) || vfx_dir()?.join(&file).exists() {
            skipped += 1;
            continue;
        }
        let mut url = item.url.clone();
        if url.starts_with("http://") {
            url = url.replacen("http://", "https://", 1);
        }
        tasks.push((item, file, url));
    }

    let total = tasks.len();
    let completed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let emitter = app.clone();
    let entries = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));

    let results = futures_util::stream::iter(tasks)
        .map(|(item, file, url)| {
            let emitter = emitter.clone();
            let completed = completed.clone();
            let entries = entries.clone();
            let extra = extra_emotions.clone();
            async move {
                match download_one(&item, &file, &url, &extra, &emitter, &completed, total).await {
                    Ok(entry) => {
                        entries.lock().map(|mut v| v.push(entry)).ok();
                        None
                    }
                    Err(reason) => Some(DownloadFailure {
                        title: item.name.clone(),
                        reason,
                    }),
                }
            }
        })
        .buffer_unordered(MAX_PARALLEL)
        .collect::<Vec<_>>()
        .await;

    let failed: Vec<DownloadFailure> = results.into_iter().flatten().collect();
    let downloaded = entries.lock().map(|v| v.len()).unwrap_or(0);

    if downloaded > 0 {
        let mut catalog_entries = catalog::load_vfx();
        if let Ok(mut added) = entries.lock() {
            catalog_entries.append(&mut added);
        }
        catalog::save(AssetKind::Vfx, &catalog_entries)?;
    }

    let _ = app.emit(
        "vfx-download-progress",
        AssetDownloadProgress {
            step: format!("Selesai: {} VFX diunduh", downloaded),
            progress: 100.0,
        },
    );

    Ok(DownloadSummary {
        downloaded,
        skipped,
        failed,
    })
}

#[allow(clippy::too_many_arguments)]
async fn download_one(
    item: &VfxSearchItem,
    file: &str,
    url: &str,
    extra: &[String],
    app: &tauri::AppHandle,
    completed: &std::sync::Arc<std::sync::atomic::AtomicUsize>,
    total: usize,
) -> Result<VideoEffect, String> {
    use std::sync::atomic::Ordering;

    let dest = vfx_dir().map_err(|e| e.to_string())?.join(file);
    let temp = dest.with_extension("mp4.part");
    let response = client()
        .map_err(|e| e.to_string())?
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Gagal fetch VFX: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    if !content_type.contains("video") && !content_type.contains("octet-stream") {
        return Err(format!("Bukan video (content-type: {})", content_type));
    }

    let mut handle = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut handle, &chunk).map_err(|e| e.to_string())?;
    }
    drop(handle);

    let size = std::fs::metadata(&temp).map_err(|e| e.to_string())?.len();
    if size == 0 || size > 100_000_000 {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Ukuran video tidak wajar: {} byte", size));
    }
    std::fs::rename(&temp, &dest).map_err(|e| e.to_string())?;

    let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
    let percent = if total > 0 {
        (done as f32 * 100.0 / total as f32).min(100.0)
    } else {
        100.0
    };
    let _ = app.emit(
        "vfx-download-progress",
        AssetDownloadProgress {
            step: format!("Unduh {}/{} — {}", done, total, item.name),
            progress: percent,
        },
    );

    let metadata = format!("{} {}", item.name, item.tags.join(" "));
    Ok(VideoEffect {
        name: item.name.clone(),
        file: file.to_string(),
        effect_type: "greenscreen".to_string(),
        key_color: "0x00FF00".to_string(),
        audio_filter: String::new(),
        emotions: tags_to_emotions(&metadata, extra),
        id: Some(item.id.clone()),
        enabled: true,
        source: "reaction-meme-server".to_string(),
        description: item.tags.join(", "),
        tags: item.tags.clone(),
        duration_sec: crate::processing::effects::probe_duration(&dest),
        use_count: 0,
        last_used_at: 0,
    })
}
