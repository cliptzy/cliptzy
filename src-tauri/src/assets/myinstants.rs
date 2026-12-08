use crate::assets::catalog;
use crate::assets::models::{
    AssetDownloadProgress, AssetKind, DownloadFailure, DownloadSummary, MyInstantsResponse,
    MyInstantsSound,
};
use crate::config::models::AppConfig;
use crate::error::CliptzyError;
use futures_util::StreamExt;
use regex::Regex;
use rusqlite::OptionalExtension;
use scraper::{Html, Selector};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;
use tauri::Emitter;

const SITE_BASE: &str = "https://www.myinstants.com";
const FALLBACK_BASE: &str = "https://myinstants.thakur.dev";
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

pub async fn search(query: &str, page: u32) -> Result<Vec<MyInstantsSound>, CliptzyError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(CliptzyError::Config("Query pencarian tidak boleh kosong".to_string()));
    }
    let page = page.max(1);

    if let Some(cached) = read_cache(query, page) {
        log::debug!("MyInstants cache hit: '{}' halaman {}", query, page);
        return Ok(cached);
    }

    // Primary: scraper native langsung ke situs MyInstants.
    if let Ok(Some(sounds)) = scrape_search(query, page).await {
        write_cache(query, page, &sounds);
        return Ok(sounds);
    }
    log::warn!("Scraper MyInstants gagal, mencoba API fallback");

    // Fallback terakhir: API komunitas (bukan primary).
    let fallback = format!(
        "{}/api/search?q={}&page={}",
        FALLBACK_BASE,
        urlencoding(query),
        page
    );
    if let Some(sounds) = try_fetch(&fallback).await {
        write_cache(query, page, &sounds);
        return Ok(sounds);
    }

    Err(CliptzyError::Download(
        "Gagal mencari SFX: scraper dan API fallback tidak merespons".to_string(),
    ))
}

/// Ambil halaman pencarian MyInstants dan ekstrak blok `div.instant`.
async fn scrape_search(query: &str, page: u32) -> Result<Option<Vec<MyInstantsSound>>, CliptzyError> {
    tokio::time::sleep(PAGE_DELAY).await;
    let url = format!(
        "{}/en/search/?name={}&page={}",
        SITE_BASE,
        urlencoding(query),
        page
    );
    let response = client()?.get(&url).send().await.map_err(|e| {
        CliptzyError::Download(format!("Gagal menghubungi MyInstants: {}", e))
    })?;

    if !response.status().is_success() {
        log::warn!("MyInstants mengembalikan HTTP {}", response.status());
        return Ok(None);
    }
    let html = response.text().await.map_err(|e| {
        CliptzyError::Download(format!("Gagal membaca halaman MyInstants: {}", e))
    })?;
    if !html.contains("class=\"instant\"") {
        log::warn!("Halaman MyInstants bukan hasil pencarian (anti-bot?)");
        return Ok(None);
    }

    let sounds = parse_search_html(&html);
    Ok(if sounds.is_empty() { None } else { Some(sounds) })
}

/// Parser murni (tanpa I/O) agar bisa diunit-test dengan fixture HTML.
fn parse_search_html(html: &str) -> Vec<MyInstantsSound> {
    let document = Html::parse_document(html);
    let instant_selector = match Selector::parse("div.instant") {
        Ok(selector) => selector,
        Err(_) => return Vec::new(),
    };
    let link_selector = Selector::parse("a.instant-link").ok();
    let button_selector = Selector::parse("button.small-button[onclick]").ok();
    let play_regex = Regex::new(r"play\(\s*'([^']+)'").ok();

    let mut sounds = Vec::new();
    let mut seen = HashSet::new();

    for instant in document.select(&instant_selector) {
        let link = link_selector
            .as_ref()
            .and_then(|selector| instant.select(selector).next());
        let title = link
            .map(|element| element.text().collect::<String>().trim().to_string())
            .unwrap_or_default();
        let href = link
            .and_then(|element| element.value().attr("href"))
            .unwrap_or("");
        let slug = href.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        let id = slug.to_string();

        let onclick = button_selector
            .as_ref()
            .and_then(|selector| instant.select(selector).next())
            .and_then(|element| element.value().attr("onclick"))
            .unwrap_or("");
        let mp3_path = play_regex
            .as_ref()
            .and_then(|regex| regex.captures(onclick))
            .and_then(|captures| captures.get(1))
            .map(|m| m.as_str())
            .unwrap_or("");

        if title.is_empty() || id.is_empty() || mp3_path.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let mp3 = if mp3_path.starts_with("http") {
            mp3_path.to_string()
        } else {
            format!("{}{}", SITE_BASE, mp3_path)
        };
        sounds.push(MyInstantsSound {
            id,
            title,
            mp3,
            url: format!("{}/en/instant/{}/", SITE_BASE, slug),
            duration: None,
        });
    }
    sounds
}

fn cache_key(query: &str, page: u32) -> String {
    format!("myinstants:{}:{}", query.to_lowercase(), page)
}

fn read_cache(query: &str, page: u32) -> Option<Vec<MyInstantsSound>> {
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

fn write_cache(query: &str, page: u32, sounds: &[MyInstantsSound]) {
    let key = cache_key(query, page);
    let payload = serde_json::to_string(sounds).unwrap_or_default();
    let expires = crate::db::now_millis() + CACHE_TTL.as_millis() as i64;
    if let Err(e) = crate::db::with(|conn| {
        conn.execute(
            "INSERT INTO cache_entries(cache_key,kind,payload_json,created_at,expires_at)
             VALUES(?1,'myinstants_search',?2,?3,?4)
             ON CONFLICT(cache_key) DO UPDATE SET payload_json=excluded.payload_json,
                created_at=excluded.created_at, expires_at=excluded.expires_at",
            rusqlite::params![key, payload, crate::db::now_millis(), expires],
        )?;
        Ok(())
    }) {
        log::warn!("Gagal menulis cache MyInstants: {}", e);
    }
}

async fn try_fetch(url: &str) -> Option<Vec<MyInstantsSound>> {
    let response = client().ok()?.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let text = response.text().await.ok()?;
    if text.trim_start().starts_with('<') {
        return None; // halaman anti-bot, bukan JSON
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
                let result = download_one(&item, &file, &emotions, Some(&emitter), &completed, total).await;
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
    app: Option<&tauri::AppHandle>,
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
    if let Some(app) = app {
        let _ = app.emit(
            "assets-download-progress",
            AssetDownloadProgress {
                step: format!("Unduh {}/{} — {}", done, total, item.title),
                progress: percent,
            },
        );
    }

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
        description: item.title.clone(),
        tags: Vec::new(),
        duration_sec: crate::processing::effects::probe_duration(&dest),
    })
}

fn emotion_keyword(emotion: &str) -> &'static str {
    match emotion.to_lowercase().as_str() {
        "shock" => "shock",
        "fear" => "scream",
        "happy" => "laugh",
        "sad" => "sad",
        "confused" => "huh",
        "angry" => "angry",
        _ => "funny",
    }
}

fn queue_insert(id: &str, query: &str, status: &str, payload: &str) {
    let _ = crate::db::with(|conn| {
        conn.execute(
            "INSERT INTO download_queue(id,kind,source,query,status,progress,payload_json,created_at,updated_at)
             VALUES(?1,'sfx','myinstants',?2,?3,0,?4,?5,?5)
             ON CONFLICT(id) DO UPDATE SET status=excluded.status,
                payload_json=excluded.payload_json, updated_at=excluded.updated_at",
            rusqlite::params![id, query, status, payload, crate::db::now_millis()],
        )?;
        Ok(())
    });
}

/// Unduh SFX on-demand dari MyInstants yang durasinya muat dalam jendela segmen.
/// Mengembalikan jumlah SFX baru yang aktif tersimpan (0 atau 1 per panggilan).
pub async fn fetch_sfx_for_emotion(
    emotion: &str,
    max_duration: f64,
) -> Result<usize, CliptzyError> {
    let emotion_lower = emotion.to_lowercase();
    let keyword = emotion_keyword(&emotion_lower);

    // Pakai ulang SFX yang pernah diunduh tapi tidak muat untuk jendela sebelumnya:
    // bila sekarang durasinya pas, cukup aktifkan kembali tanpa unduh ulang.
    {
        let mut existing = catalog::load_sfx();
        let reusable_pos = existing.iter().position(|e| {
            e.emotions.iter().any(|emo| emo.eq_ignore_ascii_case(&emotion_lower))
                && e.resolve_path().exists()
                && e.duration() <= max_duration + 0.25
        });
        if let Some(pos) = reusable_pos {
            let reused_id = existing[pos].id.clone().unwrap_or_default();
            let reused_name = existing[pos].name.clone();
            existing[pos].enabled = true;
            let payload = serde_json::json!({
                "id": reused_id,
                "title": reused_name,
                "emotion": emotion_lower,
                "max_duration": max_duration,
                "reused": true,
            })
            .to_string();
            catalog::save(AssetKind::Sfx, &existing)?;
            queue_insert(
                &format!("myinstants:{}", reused_id),
                keyword,
                "done",
                &payload,
            );
            log::info!(
                "SFX on-demand memakai ulang '{}' yang sudah tersimpan",
                reused_name
            );
            return Ok(1);
        }
    }

    let candidates = search(keyword, 1).await?;
    let existing = catalog::load_sfx();
    let existing_ids: HashSet<&str> = existing
        .iter()
        .filter_map(|e| e.id.as_deref())
        .collect();

    let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut tried = 0usize;

    for item in candidates.into_iter().take(6) {
        if item.id.trim().is_empty() || item.mp3.trim().is_empty() {
            continue;
        }
        if existing_ids.contains(item.id.as_str()) {
            continue;
        }
        tried += 1;
        let file = format!("{}__{}.mp3", slug(&item.id), slug(&item.title));
        let queue_id = format!("myinstants:{}", item.id);
        let payload = serde_json::json!({
            "id": item.id, "title": item.title, "mp3": item.mp3,
            "emotion": emotion_lower, "max_duration": max_duration,
        })
        .to_string();
        queue_insert(&queue_id, keyword, "downloading", &payload);

        let emotions = vec![emotion_lower.clone()];
        match download_one(&item, &file, &emotions, None, &counter, 1).await {
            Ok(mut entry) => {
                let duration = entry.duration_sec.unwrap_or(f64::MAX);
                if duration <= max_duration + 0.25 {
                    entry.enabled = true;
                    let mut catalog_entries = catalog::load_sfx();
                    catalog_entries.retain(|e| e.id.as_deref() != Some(item.id.as_str()));
                    catalog_entries.push(entry);
                    catalog::save(AssetKind::Sfx, &catalog_entries)?;
                    queue_insert(&queue_id, keyword, "done", &payload);
                    log::info!(
                        "SFX on-demand tersimpan: '{}' ({:.2}s, batas {:.2}s)",
                        item.title, duration, max_duration
                    );
                    return Ok(1);
                }
                // Terlalu panjang untuk klip ini: tetap disimpan (nonaktif) —
                // bisa dipakai ulang nanti untuk jendela yang lebih panjang.
                entry.enabled = false;
                let mut catalog_entries = catalog::load_sfx();
                catalog_entries.retain(|e| e.id.as_deref() != Some(item.id.as_str()));
                catalog_entries.push(entry);
                catalog::save(AssetKind::Sfx, &catalog_entries)?;
                let stored_payload = serde_json::json!({
                    "id": item.id, "title": item.title, "mp3": item.mp3,
                    "emotion": emotion_lower, "max_duration": max_duration,
                    "duration": duration, "note": "too_long_stored",
                })
                .to_string();
                queue_insert(&queue_id, keyword, "done", &stored_payload);
                log::info!(
                    "SFX on-demand '{}' terlalu panjang ({:.2}s > {:.2}s), tetap disimpan (nonaktif)",
                    item.title, duration, max_duration
                );
            }
            Err(reason) => {
                log::debug!("SFX on-demand '{}' gagal: {}", item.title, reason);
                queue_insert(&queue_id, keyword, "failed", &payload);
            }
        }
        let _ = tried;
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_instant_blocks_from_search_html() {
        let html = r#"
        <div id="instants_container">
          <div class="instant">
            <button class="small-button" onclick="play('/media/sounds/vine-boom.mp3', 'loader-1', 'vine-boom-sound-70972')"></button>
            <a href="/en/instant/vine-boom-sound-70972/" class="instant-link link-secondary">VINE BOOM SOUND</a>
          </div>
          <div class="instant">
            <button class="small-button" onclick="play('/media/sounds/bruh.mp3', 'loader-2', 'bruh-123')"></button>
            <a href="/en/instant/bruh-123/" class="instant-link link-secondary">BRUH</a>
          </div>
          <div class="instant">
            <button class="small-button" onclick="play('/media/sounds/dup.mp3', 'loader-3', 'bruh-123')"></button>
            <a href="/en/instant/bruh-123/" class="instant-link link-secondary">BRUH duplicate</a>
          </div>
        </div>"#;

        let sounds = parse_search_html(html);
        assert_eq!(sounds.len(), 2, "duplikat harus dibuang");
        assert_eq!(sounds[0].id, "vine-boom-sound-70972");
        assert_eq!(sounds[0].title, "VINE BOOM SOUND");
        assert_eq!(
            sounds[0].mp3,
            "https://www.myinstants.com/media/sounds/vine-boom.mp3"
        );
        assert_eq!(
            sounds[0].url,
            "https://www.myinstants.com/en/instant/vine-boom-sound-70972/"
        );
        assert!(sounds[0].duration.is_none());
    }
}
