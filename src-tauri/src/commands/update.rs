use crate::error::CliptzyError;
use crate::update::{now_millis, UpdateState};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_updater::UpdaterExt;

/// Versi dari `tauri.conf.json`; fallback ke versi Cargo jika tidak ada.
fn app_version(app: &AppHandle) -> String {
    app.config()
        .version
        .clone()
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

fn build_state(
    phase: &str,
    current_version: &str,
    latest_version: Option<String>,
    progress: Option<u8>,
    message: Option<String>,
    update_ready: bool,
) -> UpdateState {
    UpdateState {
        phase: phase.to_string(),
        current_version: current_version.to_string(),
        latest_version,
        progress,
        message,
        update_ready,
        updated_at: now_millis(),
    }
}

fn updater_error(e: impl std::fmt::Display) -> CliptzyError {
    CliptzyError::Internal(format!("Updater: {}", e))
}

/// Versi aplikasi sesuai `tauri.conf.json` (sumber kebenaran untuk updater).
#[tauri::command]
pub fn current_version(app: AppHandle) -> String {
    app_version(&app)
}

/// Snapshot terakhir. Dipanggil frontend saat mount dan saat polling progres.
#[tauri::command]
pub fn update_status(app: AppHandle, state: State<'_, crate::AppState>) -> UpdateState {
    let current = app_version(&app);
    state
        .update_state
        .get()
        .unwrap_or_else(|| build_state("idle", &current, None, None, None, false))
}

/// Memeriksa rilis terbaru dari `latest.json`. Tidak memerlukan login.
#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<UpdateState, CliptzyError> {
    let store = state.update_state.clone();
    let current = app_version(&app);

    store.set(build_state(
        "checking", &current, None, None, None, false,
    ));

    let result = app.updater().map_err(updater_error)?.check().await;

    let next = match result {
        Ok(Some(update)) => build_state(
            "available",
            &update.current_version,
            Some(update.version),
            None,
            update.body,
            false,
        ),
        Ok(None) => build_state("up-to-date", &current, None, None, None, false),
        Err(e) => {
            log::warn!("Gagal memeriksa update: {}", e);
            build_state(
                "error",
                &current,
                None,
                None,
                Some(format!("Gagal memeriksa update: {}", e)),
                false,
            )
        }
    };

    store.set(next.clone());
    Ok(next)
}

/// Mengunduh dan memasang update. Progress ditulis ke store agar bisa
/// di-poll frontend. Tidak memerlukan login.
#[tauri::command]
pub async fn update_apply(
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<UpdateState, CliptzyError> {
    let store = state.update_state.clone();
    let current = app_version(&app);

    store.set(build_state(
        "downloading", &current, None, Some(0), None, false,
    ));

    // Cek ulang: snapshot sebelumnya bisa sudah kedaluwarsa.
    let update = match app.updater().map_err(updater_error)?.check().await {
        Ok(Some(update)) => update,
        Ok(None) => {
            let next = build_state("up-to-date", &current, None, Some(100), None, false);
            store.set(next.clone());
            return Ok(next);
        }
        Err(e) => {
            let next = build_state(
                "error",
                &current,
                None,
                None,
                Some(format!("Gagal memeriksa update: {}", e)),
                false,
            );
            store.set(next.clone());
            return Ok(next);
        }
    };

    let latest_version = update.version.clone();
    let counter = Arc::new(AtomicU64::new(0));
    let progress_store = store.clone();
    let bytes = counter.clone();

    let result = update
        .download_and_install(
            |chunk, total| {
                let downloaded = bytes.fetch_add(chunk as u64, Ordering::Relaxed);
                let percent = match total {
                    Some(total) if total > 0 => ((downloaded * 100) / total).min(100) as u8,
                    _ => 0,
                };
                progress_store.set(build_state(
                    "downloading",
                    &current,
                    Some(latest_version.clone()),
                    Some(percent),
                    None,
                    false,
                ));
            },
            || {},
        )
        .await;

    // Wajib dicek: mengabaikan error menghasilkan status "ready" palsu dan
    // aplikasi restart ke versi lama.
    match result {
        Ok(()) => {
            store.set(build_state(
                "ready",
                &current,
                Some(latest_version),
                Some(100),
                Some("Update siap dipasang. Aplikasi akan dimulai ulang.".to_string()),
                true,
            ));

            // Windows: plugin sudah keluar setelah installer NSIS diluncurkan.
            // macOS/Linux: butuh restart eksplisit.
            app.restart();
        }
        Err(e) => {
            store.set(build_state(
                "error",
                &current,
                Some(latest_version),
                None,
                Some(format!("Gagal memasang update: {}", e)),
                false,
            ));
        }
    }

    Ok(store.get().unwrap_or_else(|| {
        build_state(
            "error",
            &current,
            None,
            None,
            Some("Status updater tidak tersedia".to_string()),
            false,
        )
    }))
}
