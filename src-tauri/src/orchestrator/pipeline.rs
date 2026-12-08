use serde::Serialize;
use tauri::Emitter;

#[derive(Serialize, Clone, Debug)]
pub struct ProgressEvent {
    pub stage: String,
    pub label: String,
    pub current: u32,
    pub total: u32,
    pub detail: Option<String>,
}

pub fn emit_progress(
    handle: &tauri::AppHandle,
    job_id: Option<&str>,
    event: &ProgressEvent,
) {
    let mut payload = serde_json::to_value(event).unwrap_or(serde_json::Value::Null);
    if let Some(id) = job_id {
        if let serde_json::Value::Object(map) = &mut payload {
            map.insert("jobId".to_string(), serde_json::Value::String(id.to_string()));
        }
        record_job_progress(id, event);
    }
    let _ = handle.emit("clip-progress", payload);
}

/// Throttled DB bila job_id ada: update progress + catat log hanya bila berubah.
fn record_job_progress(job_id: &str, event: &ProgressEvent) {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static LAST: std::sync::OnceLock<Mutex<HashMap<String, (i64, String, String)>>> =
        std::sync::OnceLock::new();
    let last = LAST.get_or_init(|| Mutex::new(HashMap::new()));
    let percent = if event.total > 0 {
        ((event.current as u64 * 100) / event.total as u64) as i64
    } else {
        0
    };
    let key = (percent, event.stage.clone(), event.label.clone());
    {
        let mut guard = match last.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.get(job_id) == Some(&key) {
            return;
        }
        guard.insert(job_id.to_string(), key);
    }
    let now = crate::db::now_millis();
    let _ = crate::db::with(|conn| {
        conn.execute(
            "UPDATE render_jobs SET progress=?, stage=?, label=?, updated_at=? WHERE id=? AND status='running'",
            rusqlite::params![percent as f64, event.stage, event.label, now, job_id],
        )?;
        conn.execute(
            "INSERT INTO job_logs(job_id,ts,stage,level,message,detail) VALUES(?1,?2,?3,'info',?4,?5)",
            rusqlite::params![job_id, now, event.stage, event.label, event.detail],
        )?;
        Ok(())
    });
}

use crate::config::models::AppConfig;
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

pub type ProgressTx = broadcast::Sender<ProgressEvent>;

pub struct PipelineContext {
    pub job_dir: PathBuf,
    pub video_id: String,
    /// ID antrean rendering (None untuk alur lama non-antrean).
    pub job_id: Option<String>,
    pub config: AppConfig,
    pub cancel_token: CancellationToken,
    pub progress_tx: ProgressTx,
    pub app_handle: tauri::AppHandle,
    pub metadata: HashMap<String, serde_json::Value>,
    pub deps: crate::deps::AppDependencies,
}

#[async_trait::async_trait]
pub trait PipelineStage: Send + Sync {
    fn name(&self) -> &str;
    async fn execute(&self, ctx: &mut PipelineContext) -> Result<(), crate::error::CliptzyError>;
    fn can_skip(&self, _ctx: &PipelineContext) -> bool {
        false
    }
}
