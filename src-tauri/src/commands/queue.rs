use crate::error::CliptzyError;
use crate::orchestrator::clip::ClipPayload;
use crate::queue::{
    clear_finished, enqueue_clip, enqueue_compilation, get_logs, get_payload, list_jobs,
    CompilationJobPayload, JobLogEntry, RenderJob,
};
use tauri::{AppHandle, State};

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
