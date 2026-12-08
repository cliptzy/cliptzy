use crate::assets::catalog;
use crate::assets::models::{
    AssetDownloadProgress, AssetKind, DownloadFailure, DownloadSummary, MyInstantsResponse,
    MyInstantsSound,
};
use crate::config::models::AppConfig;
use crate::error::CliptzyError;
use futures_util::StreamExt;
use std::collections::HashSet;
use std::path::PathBuf;
use tauri::Emitter;

const API_BASE: &str = "https://myinstants-api.page.gd";
const FALLBACK_BASE: &str = "https://myinstants.thakur.dev";
const MAX_PARALLEL: usize = 3;

fn client() -> Result<reqwest::Client, CliptzyError> {
    reqwest::Client::builder()
        .user_agent("Cliptzy/0.1 (+https://github.com/cliptzy/cliptzy)")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| CliptzyError::Internal(format!("Gagal membuat HTTP client: {}", e)))
}

pub async fn search(query: &str, page: u32) -> Result<Vec<MyInstantsSound>, CliptzyError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(CliptzyError::Config("Query pencarian tidak boleh kosong".to_string()));
    }
    let query = urlencoding(query);
    let page = page.max(1);

    // Primary: myinstants-api.page.gd. Hosting InfinityFree kadang membalas
    // halaman anti-bot challenge (HTML), bukan JSON — fallback ke API alternatif.
    let primary = format!("{}/search?q={}&page={}", API_BASE, query, page);
    if let Some(sounds) = try_fetch(&primary).await {
        return Ok(sounds);
    }
    log::warn!("MyInstantsAPI primary tidak merespons JSON, mencoba fallback");

    let fallback = format!("{}/api/search?q={}&page={}", FALLBACK_BASE, query, page);
    if let Some(sounds) = try_fetch(&fallback).await {
        return Ok(sounds);
    }

    Err(CliptzyError::Download(
        "Gagal menghubungi kedua endpoint MyInstantsAPI".to_string(),
    ))
}

async fn try_fetch(url: &str) -> Option<Vec<MyInstantsSound>> {
    let response = client().ok()?.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let text = response.text().await.ok()?;
    if text.trim_start().starts_with('<') {
        return None; // anti-bot challenge page
    }
    serde_json::from_str::<MyInstantsResponse>(&text)
        .ok()
        .map(|parsed| {
            parsed
                .data
                .into_iter()
                .map(|mut sound| {
                    if sound.mp3.is_empty() {
                        sound.mp3 = sound.url.clone();
                    }
                    sound
                })
                .collect()
        })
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

fn sfx_dir() -> Result<PathBuf, CliptzyError> {
    let config = AppConfig::load()?;
    Ok(crate::paths::app_data_dir().join(config.sfx_dir))
}

/// Unduh banyak SFX sekaligus dengan konkurensi terbatas.
pub async fn download_sfx(
    items: Vec<MyInstantsSound>,
    emotions: Vec<String>,
    app: &tauri::AppHandle,
) -> Result<DownloadSummary, CliptzyError> {
    std::fs::create_dir_all(sfx_dir()?)?;

    let mut seen = HashSet::new();
    let mut tasks = Vec::new();
    let mut skipped = 0usize;

    for item in items {
        if item.id.trim().is_empty() || item.mp3.trim().is_empty() {
            continue;
        }
        if !item.mp3.starts_with("https://") {
            continue;
        }
        let file = format!("{}__{}.mp3", slug(&item.id), slug(&item.title));
        if !seen.insert(file.clone()) || sfx_dir()?.join(&file).exists() {
            skipped += 1;
            continue;
        }
        tasks.push((item, file));
    }

    let total = tasks.len();
    let completed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let emitter = app.clone();
    let entries = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));

    let results = futures_util::stream::iter(tasks)
        .map(|(item, file)| {
            let emitter = emitter.clone();
            let completed = completed.clone();
            let entries = entries.clone();
            let emotions = emotions.clone();
            async move {
                let result = download_one(&item, &file, &emotions, &emitter, &completed, total).await;
                match result {
                    Ok(entry) => {
                        entries.lock().map(|mut v| v.push(entry)).ok();
                        None
                    }
                    Err(reason) => Some(DownloadFailure {
                        title: item.title.clone(),
                        reason,
                    }),
                }
            }
        })
        .buffer_unordered(MAX_PARALLEL)
        .collect::<Vec<_>>()
        .await;

    let failures: Vec<DownloadFailure> = results.into_iter().flatten().collect();
    let downloaded = entries.lock().map(|v| v.len()).unwrap_or(0);

    if downloaded > 0 {
        let mut catalog_entries = catalog::load_sfx();
        if let Ok(mut added) = entries.lock() {
            catalog_entries.append(&mut added);
        }
        catalog::save(AssetKind::Sfx, &catalog_entries)?;
    }

    let _ = app.emit(
        "assets-download-progress",
        AssetDownloadProgress {
            step: format!("Selesai: {} SFX diunduh", downloaded),
            progress: 100.0,
        },
    );

    Ok(DownloadSummary {
        downloaded,
        skipped,
        failed: failures,
    })
}

#[allow(clippy::too_many_arguments)]
async fn download_one(
    item: &MyInstantsSound,
    file: &str,
    emotions: &[String],
    app: &tauri::AppHandle,
    completed: &std::sync::Arc<std::sync::atomic::AtomicUsize>,
    total: usize,
) -> Result<crate::processing::effects::VideoEffect, String> {
    use std::sync::atomic::Ordering;

    let dest = sfx_dir().map_err(|e| e.to_string())?.join(file);
    let temp = dest.with_extension("mp3.part");

    let response = client()
        .map_err(|e| e.to_string())?
        .get(&item.mp3)
        .send()
        .await
        .map_err(|e| format!("Gagal fetch MP3: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }

    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    if !content_type.contains("audio") && !content_type.contains("octet-stream") {
        return Err(format!("Bukan audio (content-type: {})", content_type));
    }

    let mut file_handle = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut file_handle, &chunk).map_err(|e| e.to_string())?;
    }
    drop(file_handle);

    let size = std::fs::metadata(&temp).map_err(|e| e.to_string())?.len();
    if size == 0 || size > 15_000_000 {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Ukuran MP3 tidak wajar: {} byte", size));
    }
    std::fs::rename(&temp, &dest).map_err(|e| e.to_string())?;

    let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
    let percent = if total > 0 {
        (done as f32 * 100.0 / total as f32).min(100.0)
    } else {
        100.0
    };
    let _ = app.emit(
        "assets-download-progress",
        AssetDownloadProgress {
            step: format!("Unduh {}/{} — {}", done, total, item.title),
            progress: percent,
        },
    );

    Ok(crate::processing::effects::VideoEffect {
        name: item.title.clone(),
        file: file.to_string(),
        effect_type: "sfx".to_string(),
        key_color: String::new(),
        audio_filter: String::new(),
        emotions: emotions.to_vec(),
        id: Some(item.id.clone()),
        // Aman: user harus mengaktifkan SFX baru secara eksplisit.
        enabled: false,
        source: "myinstants".to_string(),
    })
}
