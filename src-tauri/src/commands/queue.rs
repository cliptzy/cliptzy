use crate::error::CliptzyError;
use crate::orchestrator::clip::ClipPayload;
use crate::queue::{
    clear_finished, enqueue_clip, enqueue_compilation, get_logs, get_payload, list_jobs,
    CompilationJobPayload, JobLogEntry, RenderJob,
};
use rusqlite::OptionalExtension;
use serde::Serialize;
use tauri::{AppHandle, State};

#[derive(Debug, Clone, Serialize)]
pub struct EffectSegment {
    pub start: f64,
    pub end: f64,
    pub emotion: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectEntry {
    pub id: Option<String>,
    pub kind: String,
    pub name: String,
    pub start: f64,
    pub end: f64,
    pub duration: f64,
    pub source: String,
    pub channels: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobEffects {
    pub job: RenderJob,
    pub segments: Vec<EffectSegment>,
    pub effects: Vec<EffectEntry>,
    pub diagnosis: Vec<String>,
}

fn probe_channels(path: &std::path::Path) -> Option<String> {
    let output = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=channels,channel_layout",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .ok()?;
    let exit_status = output.status;
    if !exit_status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let first = text.lines().next()?.trim().to_string();
    if first.is_empty() {
        None
    } else {
        Some(first)
    }
}

#[tauri::command]
pub async fn enqueue_clips(
    app: AppHandle,
    payloads: Vec<ClipPayload>,
) -> Result<Vec<String>, CliptzyError> {
    let mut ids = Vec::new();
    for payload in payloads {
        ids.push(enqueue_clip(app.clone(), payload).await?);
    }
    Ok(ids)
}

#[tauri::command]
pub async fn enqueue_compilation_job(
    app: AppHandle,
    payload: CompilationJobPayload,
) -> Result<String, CliptzyError> {
    enqueue_compilation(app, payload).await
}

#[tauri::command]
pub async fn list_render_jobs() -> Result<Vec<RenderJob>, CliptzyError> {
    list_jobs()
}

#[tauri::command]
pub async fn get_job_log(
    job_id: String,
    after_id: Option<i64>,
) -> Result<Vec<JobLogEntry>, CliptzyError> {
    get_logs(&job_id, after_id.unwrap_or(0))
}

#[tauri::command]
pub async fn cancel_render_job(
    state: State<'_, crate::AppState>,
    job_id: String,
) -> Result<bool, CliptzyError> {
    Ok(state.queue.cancel(&job_id).await)
}

#[tauri::command]
pub async fn retry_render_job(
    job_id: String,
    app: AppHandle,
) -> Result<String, CliptzyError> {
    let (kind, payload_json) = get_payload(&job_id)?;
    match kind.as_str() {
        "clip" => {
            let payload: ClipPayload = serde_json::from_str(&payload_json)?;
            enqueue_clip(app, payload).await
        }
        "compilation" => {
            let payload: CompilationJobPayload = serde_json::from_str(&payload_json)?;
            enqueue_compilation(app, payload).await
        }
        other => Err(CliptzyError::Config(format!(
            "Jenis job tidak dikenal: {}",
            other
        ))),
    }
}

#[tauri::command]
pub async fn clear_finished_jobs() -> Result<usize, CliptzyError> {
    clear_finished()
}

/// Data inspeksi efek per job untuk dialog Library (bukan JSON mentah ke UI).
#[tauri::command]
pub async fn get_job_effects(job_id: String) -> Result<JobEffects, CliptzyError> {
    let job = crate::queue::list_jobs()?
        .into_iter()
        .find(|j| j.id == job_id)
        .ok_or_else(|| CliptzyError::FileNotFound(job_id.clone()))?;
    let (_kind, payload_json) = get_payload(&job_id)?;

    let mut segments: Vec<EffectSegment> = Vec::new();
    let mut effects: Vec<EffectEntry> = Vec::new();
    let mut cache_found = true;

    if job.kind == "clip" {
        let payload: ClipPayload = serde_json::from_str(&payload_json)?;
        let job_dir = crate::paths::app_data_dir().join("jobs").join(&payload.video_id);
        let cache_key = crate::orchestrator::job_cache::cache_file(
            &job_dir,
            &format!("emotions_{}.json", payload.segment_index),
        )
        .to_string_lossy()
        .to_string();
        let raw: Option<String> = crate::db::with(|conn| {
            Ok(conn
                .query_row(
                    "SELECT payload_json FROM cache_entries WHERE cache_key=?1",
                    rusqlite::params![cache_key],
                    |row| row.get::<_, String>(0),
                )
                .optional()?)
        })?;
        match raw.and_then(|text| {
            serde_json::from_str::<crate::orchestrator::clip::models::EmotionCacheEntry>(&text)
                .ok()
        }) {
            Some(entry) => {
                segments = entry
                    .segments
                    .iter()
                    .map(|s| EffectSegment {
                        start: s.start_time,
                        end: s.end_time,
                        emotion: format!("{:?}", s.emotion).to_lowercase(),
                        score: s.score as f64,
                    })
                    .collect();
                for scheduled in &entry.scheduled_effects {
                    let is_sfx = scheduled.effect.is_audio();
                    let path = scheduled.effect.resolve_path();
                    effects.push(EffectEntry {
                        id: scheduled.effect.id.clone(),
                        kind: if is_sfx { "sfx".into() } else { "vfx".into() },
                        name: scheduled.effect.name.clone(),
                        start: scheduled.start_time,
                        end: scheduled.end_time,
                        duration: scheduled.end_time - scheduled.start_time,
                        source: scheduled.effect.source.clone(),
                        channels: if is_sfx && path.exists() {
                            probe_channels(&path)
                        } else {
                            None
                        },
                    });
                }
                for builtin in &entry.scheduled_builtin_effects {
                    effects.push(EffectEntry {
                        id: None,
                        kind: "builtin".into(),
                        name: format!("{:?}", builtin.effect_type),
                        start: builtin.start_time,
                        end: builtin.end_time,
                        duration: builtin.end_time - builtin.start_time,
                        source: "builtin".into(),
                        channels: None,
                    });
                }
            }
            None => {
                cache_found = false;
            }
        }
    } else if job.kind == "compilation" {
        let payload: CompilationJobPayload = serde_json::from_str(&payload_json)?;
        segments = payload
            .moments
            .iter()
            .map(|m| EffectSegment {
                start: m.start,
                end: m.end,
                emotion: "kompilasi".to_string(),
                score: 0.0,
            })
            .collect();
    }

    effects.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));

    // Diagnosis berbasis data tersimpan + log skip per job.
    let skip_messages: Vec<String> = get_logs(&job_id, 0)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| entry.stage == "effect-skip")
        .map(|entry| entry.message)
        .collect();

    let mut diagnosis: Vec<String> = Vec::new();
    if !cache_found {
        diagnosis.push(
            "Data emosi untuk job ini tidak ditemukan di cache (mungkin sudah dibersihkan)."
                .to_string(),
        );
    }
    let sfx_count = effects.iter().filter(|e| e.kind == "sfx").count();
    let has_strong_emotion = segments.iter().any(|s| s.emotion != "neutral");
    if sfx_count == 0 && has_strong_emotion {
        diagnosis.push(
            "Tidak ada SFX yang terjadwal meskipun ada segmen dengan emosi kuat."
                .to_string(),
        );
    }
    if effects.is_empty() && cache_found {
        diagnosis.push(
            "Tidak ada efek terjadwal sama sekali (semua segmen netral atau skor rendah)."
                .to_string(),
        );
    }
    for message in skip_messages.iter().take(5) {
        diagnosis.push(message.clone());
    }
    if job.kind == "compilation" {
        diagnosis.push(
            "Kompilasi: jadwal efek per momen tidak disimpan terpisah — lihat log job."
                .to_string(),
        );
    }

    Ok(JobEffects {
        job,
        segments,
        effects,
        diagnosis,
    })
}
