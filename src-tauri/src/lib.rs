pub mod ai;
pub mod analysis;
pub mod assets;
pub mod auth;
pub mod channels;
pub mod commands;
pub mod config;
pub mod constants;
pub mod db;
pub mod deps;
pub mod error;
pub mod face;
pub mod monitor;
pub mod orchestrator;
pub mod paths;
pub mod queue;
pub mod processing;
pub mod supabase;
pub mod system;
pub mod transcription;
pub mod tts;
pub mod update;
pub mod uploaders;
pub mod utils;
pub mod video;

use rusqlite::OptionalExtension;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

/// Level log runtime (Error=1 .. Trace=5). Default Info (3).
/// Diubah lewat command `set_log_level` tanpa restart; nilai awal dibaca dari DB.
pub static LOG_LEVEL: AtomicU8 = AtomicU8::new(3);

pub fn parse_log_level(value: &str) -> u8 {
    match value.trim().to_lowercase().as_str() {
        "error" => 1,
        "warn" => 2,
        "debug" => 4,
        "trace" => 5,
        _ => 3,
    }
}

pub fn log_level_name(value: u8) -> &'static str {
    match value {
        1 => "error",
        2 => "warn",
        4 => "debug",
        5 => "trace",
        _ => "info",
    }
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "?".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        let backtrace = std::backtrace::Backtrace::force_capture();
        log::error!("PANIC di {}: {}\n{}", location, payload, backtrace);
        eprintln!("PANIC di {}: {}", location, payload);
    }));
}

pub struct AppState {
    pub cancel_token: Mutex<Option<CancellationToken>>,
    pub update_state: update::UpdateStateStore,
    pub queue: Arc<queue::QueueManager>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_hook();

    // Set up PATH environment variables for dependencies
    deps::manager::setup_env();

    let app_dir = paths::app_data_dir();
    let logs_dir = app_dir.join("logs");
    std::fs::create_dir_all(&logs_dir).ok();

    if let Err(e) = db::init(&app_dir.join("cliptzy.sqlite3")) {
        eprintln!("Gagal menginisialisasi database: {}", e);
    }

    // Level awal dari DB (diubah lewat Settings → Database → Level Log).
    if let Ok(Some(raw)) = db::with(|conn| {
        Ok(conn
            .query_row(
                "SELECT value_json FROM settings WHERE key='log_level'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?)
    }) {
        let cleaned = raw.trim().trim_matches('"');
        LOG_LEVEL.store(parse_log_level(cleaned), Ordering::SeqCst);
    }

    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Folder {
                        path: logs_dir,
                        file_name: Some("cliptzy.log".to_string()),
                    }),
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Webview),
                ])
                // Fern mengizinkan sampai Trace; filter atomik di bawah yang membatasi.
                .level(log::LevelFilter::Trace)
                .filter(|metadata| {
                    let value = match metadata.level() {
                        log::Level::Error => 1,
                        log::Level::Warn => 2,
                        log::Level::Info => 3,
                        log::Level::Debug => 4,
                        log::Level::Trace => 5,
                    };
                    value <= LOG_LEVEL.load(Ordering::Relaxed)
                })
                .max_file_size(5_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(5))
                .build(),
        )
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Arc::new(supabase::SupabaseClient::new().unwrap_or_else(
            |e| {
                log::warn!("Supabase tidak tersedia, menjalankan mode offline: {}", e);
                supabase::SupabaseClient::offline()
            },
        )))
        .manage(AppState {
            cancel_token: Mutex::new(None),
            update_state: update::UpdateStateStore::new(),
            queue: Arc::new(queue::QueueManager::new(
                config::models::AppConfig::load()
                    .map(|c| c.render_concurrency)
                    .unwrap_or(2),
            )),
        })
        .setup(|_app| {
            log::info!("Aplikasi Cliptzy dimulai. Log diaktifkan.");
            ctrlc::set_handler(move || {
                log::info!("Ctrl+C received, shutting down...");
                std::process::exit(0);
            })
            .ok();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::get_log_level,
            commands::system::set_log_level,
            commands::system::open_logs_folder,
            commands::system::get_system_metrics,
            commands::system::check_system_specs,
            commands::system::exit_app,
            commands::system::get_available_hwaccels,
            commands::system::get_installed_browsers,
            commands::system::get_output_folder_size,
            commands::system::clean_output_folder,
            commands::system::cancel_processing,
            commands::update::current_version,
            commands::update::update_status,
            commands::update::update_check,
            commands::update::update_apply,
            commands::assets::list_assets,
            commands::assets::import_asset,
            commands::assets::delete_asset,
            commands::assets::set_asset_emotions,
            commands::assets::toggle_asset,
            commands::assets::search_myinstants,
            commands::assets::download_myinstants_sfx,
            commands::assets::open_assets_folder,
            commands::assets::read_asset_audio,
            commands::assets::search_vfx,
            commands::assets::download_vfx,
            commands::assets::update_vfx_metadata,
            commands::database::list_job_history,
            commands::database::database_info,
            commands::database::list_tables,
            commands::database::export_database,
            commands::database::import_database,
            commands::database::vacuum_database,
            commands::database::clear_cache,
            commands::database::get_setting,
            commands::database::set_setting,
            commands::queue::enqueue_clips,
            commands::queue::enqueue_compilation_job,
            commands::queue::list_render_jobs,
            commands::queue::get_job_log,
            commands::queue::cancel_render_job,
            commands::queue::retry_render_job,
            commands::queue::clear_finished_jobs,
            commands::queue::get_job_effects,
            commands::database::purge_data,
            commands::ai::list_onnx_models,
            commands::ai::download_onnx_model,
            commands::ai::delete_onnx_model,
            commands::cookies::copy_cookies_file,
            commands::cookies::validate_cookies_file,
            commands::cookies::test_youtube_cookies,
            commands::config::copy_asset_file,
            commands::config::save_config_file,
            commands::config::load_config_file,
            commands::config::read_image_base64,
            commands::video::analyze_video,
            commands::video::clip_video,
            commands::video::prepare_compilation,
            commands::video::execute_compilation,
            commands::video::analyze_segment_audio,
            commands::video::list_broll_assets,
            commands::video::import_broll_file,
            commands::video::delete_broll_file,
            commands::emotion::analyze_emotions,
            commands::ai::fetch_openai_models,
            commands::ai::ask_agent,
            commands::auth::login_with_google,
            commands::auth::logout,
            commands::auth::get_user_id,
            commands::auth::is_supabase_available,
            commands::sync::sync_config_up,
            commands::sync::sync_config_down,
            commands::sync::upload_file,
            commands::sync::download_file,
            commands::auth::get_user_info,
            orchestrator::scan::scan_video,
            deps::manager::check_dependencies,
            deps::manager::install_dependencies,
            deps::manager::install_ytdlp,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
