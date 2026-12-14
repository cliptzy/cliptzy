use crate::error::CliptzyError;
use crate::orchestrator::clip::{ClipPayload, ClipVideoUseCase};
use crate::orchestrator::compilation::{EpicMoment, ExecuteCompilationUseCase};
use crate::orchestrator::pipeline::{emit_progress, ProgressEvent};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Manager};
use tokio::sync::{broadcast, Mutex, Notify};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
pub struct RenderJob {
    pub id: String,
    pub kind: String,
    pub video_id: String,
    pub segment_index: Option<u32>,
    pub title: String,
    pub status: String,
    pub progress: f64,
    pub stage: String,
    pub label: String,
    pub output_path: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobLogEntry {
    pub id: i64,
    pub ts: i64,
    pub stage: String,
    pub level: String,
    pub message: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompilationJobPayload {
    pub video_id: String,
    pub main_audio_path: String,
    pub restreamer_urls: Vec<String>,
    pub moments: Vec<EpicMoment>,
    pub output_filename: String,
}

/// Gate konkurensi yang limitnya bisa diubah saat runtime (tanpa restart).
/// Menggantikan `tokio::Semaphore` yang permit maksimumnya immutable.
struct ConcurrencyGate {
    state: Mutex<GateState>,
    notify: Notify,
}

struct GateState {
    limit: usize,
    active: usize,
}

pub struct GatePermit {
    gate: Arc<ConcurrencyGate>,
}

impl Drop for GatePermit {
    fn drop(&mut self) {
        let gate = self.gate.clone();
        tokio::spawn(async move {
            {
                let mut state = gate.state.lock().await;
                state.active = state.active.saturating_sub(1);
            }
            gate.notify.notify_waiters();
        });
    }
}

impl ConcurrencyGate {
    fn new(limit: usize) -> Self {
        Self {
            state: Mutex::new(GateState {
                limit: limit.max(1),
                active: 0,
            }),
            notify: Notify::new(),
        }
    }

    async fn acquire(self: &Arc<Self>) -> GatePermit {
        loop {
            {
                let mut state = self.state.lock().await;
                if state.active < state.limit {
                    state.active += 1;
                    return GatePermit {
                        gate: self.clone(),
                    };
                }
            }
            self.notify.notified().await;
        }
    }

    async fn set_limit(&self, limit: usize) {
        {
            let mut state = self.state.lock().await;
            state.limit = limit.max(1);
        }
        self.notify.notify_waiters();
    }
}

pub struct QueueManager {
    gate: Arc<ConcurrencyGate>,
    tokens: Mutex<HashMap<String, CancellationToken>>,
}

impl QueueManager {
    pub fn new(concurrency: u32) -> Self {
        Self {
            gate: Arc::new(ConcurrencyGate::new(concurrency.max(1) as usize)),
            tokens: Mutex::new(HashMap::new()),
        }
    }

    /// Ubah batas konkurensi saat runtime. Kenaikan langsung membuka slot
    /// untuk job yang menunggu; penurunan berlaku saat job aktif selesai.
    pub async fn set_concurrency(&self, concurrency: u32) {
        self.gate.set_limit(concurrency.max(1) as usize).await;
    }

    async fn acquire_permit(&self) -> GatePermit {
        self.gate.acquire().await
    }

    async fn register(&self, job_id: &str, token: CancellationToken) {
        self.tokens.lock().await.insert(job_id.to_string(), token);
    }

    async fn unregister(&self, job_id: &str) {
        self.tokens.lock().await.remove(job_id);
    }

    pub async fn cancel(&self, job_id: &str) -> bool {
        let token = self.tokens.lock().await.get(job_id).cloned();
        match token {
            Some(token) => {
                token.cancel();
                true
            }
            None => false,
        }
    }

    pub async fn cancel_all(&self) {
        for token in self.tokens.lock().await.values() {
            token.cancel();
        }
    }
}

fn active_duplicate(kind: &str, video_id: &str, segment_index: Option<u32>) -> bool {
    crate::db::with(|conn| {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM render_jobs
             WHERE kind=?1 AND video_id=?2 AND segment_index IS ?3
               AND status IN ('queued','running')",
            rusqlite::params![kind, video_id, segment_index],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    })
    .unwrap_or(false)
}

fn insert_job(
    kind: &str,
    video_id: &str,
    segment_index: Option<u32>,
    title: &str,
    payload_json: &str,
) -> Result<String, CliptzyError> {
    let id = uuid::Uuid::new_v4().to_string();
    let now = crate::db::now_millis();
    crate::db::with(|conn| {
        conn.execute(
            "INSERT INTO render_jobs(id,kind,video_id,segment_index,title,status,payload_json,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,'queued',?6,?7,?7)",
            rusqlite::params![id, kind, video_id, segment_index, title, payload_json, now],
        )?;
        Ok(())
    })?;
    Ok(id)
}

fn set_status(
    job_id: &str,
    status: &str,
    output_path: Option<&str>,
    error: Option<&str>,
) {
    let now = crate::db::now_millis();
    let _ = crate::db::with(|conn| {
        conn.execute(
            "UPDATE render_jobs SET status=?1, output_path=COALESCE(?2, output_path),
                error=?3, finished_at=CASE WHEN ?1 IN ('done','failed','cancelled') THEN ?4 ELSE finished_at END,
                updated_at=?4 WHERE id=?5",
            rusqlite::params![status, output_path, error, now, job_id],
        )?;
        Ok::<(), CliptzyError>(())
    });
}

fn set_running(job_id: &str) {
    let now = crate::db::now_millis();
    let _ = crate::db::with(|conn| {
        conn.execute(
            "UPDATE render_jobs SET status='running', started_at=?1, updated_at=?1 WHERE id=?2",
            rusqlite::params![now, job_id],
        )?;
        Ok::<(), CliptzyError>(())
    });
}

fn add_log(job_id: &str, stage: &str, message: &str, detail: Option<&str>) {
    let _ = crate::db::with(|conn| {
        conn.execute(
            "INSERT INTO job_logs(job_id,ts,stage,level,message,detail) VALUES(?1,?2,?3,'info',?4,?5)",
            rusqlite::params![job_id, crate::db::now_millis(), stage, message, detail],
        )?;
        Ok::<(), CliptzyError>(())
    });
}

pub async fn enqueue_clip(app: AppHandle, payload: ClipPayload) -> Result<String, CliptzyError> {
    let segment = Some(payload.segment_index);
    if active_duplicate("clip", &payload.video_id, segment) {
        return Err(CliptzyError::Config(format!(
            "Segmen {} video {} sudah ada di antrean",
            payload.segment_index, payload.video_id
        )));
    }
    let payload_json = serde_json::to_string(&payload)?;
    let job_id = insert_job(
        "clip",
        &payload.video_id,
        segment,
        &payload.title,
        &payload_json,
    )?;

    let manager = app.state::<crate::AppState>().queue.clone();
    let token = CancellationToken::new();
    manager.register(&job_id, token.clone()).await;

    let job_id_clone = job_id.clone();
    tokio::spawn(async move {
        let _permit = manager.acquire_permit().await;

        if token.is_cancelled() {
            set_status(&job_id_clone, "cancelled", None, Some("Dibatalkan sebelum mulai"));
            manager.unregister(&job_id_clone).await;
            return;
        }

        set_running(&job_id_clone);
        add_log(
            &job_id_clone,
            "queue",
            &format!("Mulai render segmen {}", payload.segment_index),
            None,
        );
        let _ = crate::commands::video::upsert_job_history(
            &app,
            &payload.video_id,
            None,
            None,
            None,
            Some("clipper"),
            "Processing",
        )
        .await;

        let (progress_tx, progress_rx) = broadcast::channel(100);
        let forward_handle = app.clone();
        let forward_id = job_id_clone.clone();
        let forwarder = tokio::spawn(async move {
            let mut rx = progress_rx;
            while let Ok(event) = rx.recv().await {
                emit_progress(&forward_handle, Some(&forward_id), &event);
            }
        });

        let result = async {
            let ctx = crate::commands::video::build_pipeline_context(
                app.clone(),
                token.clone(),
                progress_tx,
                payload.video_id.clone(),
                Some(job_id_clone.clone()),
            )
            .await?;
            let mut use_case = ClipVideoUseCase::new(ctx);
            use_case.execute(payload).await
        }
        .await;

        forwarder.abort();

        let (status, output, error) = match &result {
            Ok(res) => ("done", Some(res.output_path.clone()), None),
            Err(e) => {
                let status = if token.is_cancelled() {
                    "cancelled"
                } else {
                    "failed"
                };
                (status, None, Some(e.to_string()))
            }
        };
        set_status(
            &job_id_clone,
            status,
            output.as_deref(),
            error.as_deref(),
        );
        add_log(
            &job_id_clone,
            "done",
            &format!("Status akhir: {}", status),
            error.as_deref(),
        );
        emit_progress(
            &app,
            Some(&job_id_clone),
            &ProgressEvent {
                stage: "done".into(),
                label: format!("Selesai ({})", status),
                current: 100,
                total: 100,
                detail: error.map(|e| e.to_string()),
            },
        );
        let _ = crate::commands::video::upsert_job_history(
            &app,
            &payload_video_id(&job_id_clone),
            None,
            None,
            None,
            Some("clipper"),
            if status == "done" { "Completed" } else { "Failed" },
        )
        .await;
        manager.unregister(&job_id_clone).await;
    });

    Ok(job_id)
}

fn payload_video_id(job_id: &str) -> String {
    crate::db::with(|conn| {
        Ok(conn.query_row(
            "SELECT video_id FROM render_jobs WHERE id=?1",
            rusqlite::params![job_id],
            |row| row.get::<_, String>(0),
        )?)
    })
    .ok()
    .unwrap_or_default()
}

pub async fn enqueue_compilation(
    app: AppHandle,
    payload: CompilationJobPayload,
) -> Result<String, CliptzyError> {
    if active_duplicate("compilation", &payload.video_id, None) {
        return Err(CliptzyError::Config(
            "Kompilasi untuk video ini sudah ada di antrean".to_string(),
        ));
    }
    let payload_json = serde_json::to_string(&payload)?;
    let job_id = insert_job(
        "compilation",
        &payload.video_id,
        None,
        &payload.output_filename,
        &payload_json,
    )?;

    let manager = app.state::<crate::AppState>().queue.clone();
    let token = CancellationToken::new();
    manager.register(&job_id, token.clone()).await;

    let job_id_clone = job_id.clone();
    let video_id = payload.video_id.clone();
    tokio::spawn(async move {
        let _permit = manager.acquire_permit().await;

        if token.is_cancelled() {
            set_status(&job_id_clone, "cancelled", None, Some("Dibatalkan sebelum mulai"));
            manager.unregister(&job_id_clone).await;
            return;
        }

        set_running(&job_id_clone);
        add_log(&job_id_clone, "queue", "Mulai render kompilasi", None);
        let _ = crate::commands::video::upsert_job_history(
            &app,
            &video_id,
            None,
            None,
            None,
            Some("compilation"),
            "Processing",
        )
        .await;

        let (progress_tx, progress_rx) = broadcast::channel(100);
        let forward_handle = app.clone();
        let forward_id = job_id_clone.clone();
        let forwarder = tokio::spawn(async move {
            let mut rx = progress_rx;
            while let Ok(event) = rx.recv().await {
                emit_progress(&forward_handle, Some(&forward_id), &event);
            }
        });

        let result = async {
            let ctx = crate::commands::video::build_pipeline_context(
                app.clone(),
                token.clone(),
                progress_tx,
                payload.video_id.clone(),
                Some(job_id_clone.clone()),
            )
            .await?;
            let mut use_case = ExecuteCompilationUseCase::new(ctx);
            use_case
                .execute(
                    payload.main_audio_path.clone(),
                    payload.restreamer_urls.clone(),
                    payload.moments.clone(),
                    payload.output_filename.clone(),
                )
                .await
        }
        .await;

        forwarder.abort();

        let (status, output, error) = match &result {
            Ok(path) => ("done", Some(path.clone()), None),
            Err(e) => {
                let status = if token.is_cancelled() {
                    "cancelled"
                } else {
                    "failed"
                };
                (status, None, Some(e.to_string()))
            }
        };
        set_status(&job_id_clone, status, output.as_deref(), error.as_deref());
        add_log(&job_id_clone, "done", &format!("Status akhir: {}", status), error.as_deref());
        emit_progress(
            &app,
            Some(&job_id_clone),
            &ProgressEvent {
                stage: "done".into(),
                label: format!("Selesai ({})", status),
                current: 100,
                total: 100,
                detail: error.map(|e| e.to_string()),
            },
        );
        let _ = crate::commands::video::upsert_job_history(
            &app,
            &video_id,
            None,
            None,
            None,
            Some("compilation"),
            if status == "done" { "Completed" } else { "Failed" },
        )
        .await;
        manager.unregister(&job_id_clone).await;
    });

    Ok(job_id)
}

pub fn list_jobs() -> Result<Vec<RenderJob>, CliptzyError> {
    crate::db::with(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id,kind,video_id,segment_index,title,status,progress,stage,label,
                    output_path,error,created_at,started_at,finished_at,updated_at
             FROM render_jobs
             ORDER BY CASE status WHEN 'running' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END,
                      created_at DESC
             LIMIT 200",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(RenderJob {
                id: row.get(0)?,
                kind: row.get(1)?,
                video_id: row.get(2)?,
                segment_index: row.get(3)?,
                title: row.get(4)?,
                status: row.get(5)?,
                progress: row.get(6)?,
                stage: row.get(7)?,
                label: row.get(8)?,
                output_path: row.get(9)?,
                error: row.get(10)?,
                created_at: row.get(11)?,
                started_at: row.get(12)?,
                finished_at: row.get(13)?,
                updated_at: row.get(14)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

pub fn get_logs(job_id: &str, after_id: i64) -> Result<Vec<JobLogEntry>, CliptzyError> {
    crate::db::with(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id,ts,stage,level,message,detail FROM job_logs
             WHERE job_id=?1 AND id>?2 ORDER BY id LIMIT 500",
        )?;
        let rows = stmt.query_map(rusqlite::params![job_id, after_id], |row| {
            Ok(JobLogEntry {
                id: row.get(0)?,
                ts: row.get(1)?,
                stage: row.get(2)?,
                level: row.get(3)?,
                message: row.get(4)?,
                detail: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

pub fn get_payload(job_id: &str) -> Result<(String, String), CliptzyError> {
    crate::db::with(|conn| {
        Ok(conn.query_row(
            "SELECT kind, payload_json FROM render_jobs WHERE id=?1",
            rusqlite::params![job_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )?)
    })
}

pub fn clear_finished() -> Result<usize, CliptzyError> {
    crate::db::with(|conn| {
        let deleted = conn.execute(
            "DELETE FROM render_jobs WHERE status IN ('done','failed','cancelled')",
            [],
        )?;
        Ok(deleted)
    })
}
