use crate::assets::manager;
use crate::assets::models::{
    AssetKind, AssetItem, DownloadSummary, MyInstantsSound, VfxSearchItem,
};
use crate::error::CliptzyError;
use tauri::AppHandle;

fn parse_kind(kind: &str) -> Result<AssetKind, CliptzyError> {
    AssetKind::from_str(kind).ok_or_else(|| {
        CliptzyError::Config(format!(
            "Jenis aset '{}' tidak dikenal (sfx|vfx|broll)",
            kind
        ))
    })
}

#[tauri::command]
pub async fn list_assets(kind: String) -> Result<Vec<AssetItem>, CliptzyError> {
    manager::list(parse_kind(&kind)?)
}

#[tauri::command]
pub async fn import_asset(
    kind: String,
    source_path: String,
    emotions: Vec<String>,
    suggested_name: Option<String>,
) -> Result<AssetItem, CliptzyError> {
    manager::import(
        parse_kind(&kind)?,
        &source_path,
        emotions,
        suggested_name,
        None,
    )
}

#[tauri::command]
pub async fn delete_asset(kind: String, id: String) -> Result<(), CliptzyError> {
    manager::delete(parse_kind(&kind)?, &id)
}

#[tauri::command]
pub async fn set_asset_emotions(
    kind: String,
    id: String,
    emotions: Vec<String>,
) -> Result<(), CliptzyError> {
    manager::set_emotions(parse_kind(&kind)?, &id, emotions)
}

#[tauri::command]
pub async fn toggle_asset(kind: String, id: String, enabled: bool) -> Result<(), CliptzyError> {
    manager::toggle(parse_kind(&kind)?, &id, enabled)
}

#[tauri::command]
pub async fn search_myinstants(
    query: String,
    page: Option<u32>,
) -> Result<Vec<MyInstantsSound>, CliptzyError> {
    crate::assets::myinstants::search(&query, page.unwrap_or(1)).await
}

#[tauri::command]
pub async fn download_myinstants_sfx(
    items: Vec<MyInstantsSound>,
    emotions: Vec<String>,
    app: AppHandle,
) -> Result<DownloadSummary, CliptzyError> {
    crate::assets::myinstants::download_sfx(items, emotions, &app).await
}

/// Data URL untuk preview audio SFX di webview (tanpa fetch lokal).
#[tauri::command]
pub async fn read_asset_audio(kind: String, id: String) -> Result<String, CliptzyError> {
    let path = manager::asset_path(parse_kind(&kind)?, &id)?;
    if !path.exists() {
        return Err(CliptzyError::FileNotFound(id));
    }
    let bytes = std::fs::read(&path)?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp3")
        .to_lowercase()
        .as_str()
    {
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        _ => "audio/mpeg",
    };
    use base64::{engine::general_purpose, Engine as _};
    Ok(format!(
        "data:{};base64,{}",
        mime,
        general_purpose::STANDARD.encode(bytes)
    ))
}

#[tauri::command]
pub async fn search_vfx(query: String, page: Option<u32>) -> Result<Vec<VfxSearchItem>, CliptzyError> {
    crate::assets::vfx_source::search(&query, page.unwrap_or(1)).await
}

#[tauri::command]
pub async fn download_vfx(
    items: Vec<VfxSearchItem>,
    emotions: Vec<String>,
    app: AppHandle,
) -> Result<DownloadSummary, CliptzyError> {
    crate::assets::vfx_source::download_vfx(items, emotions, &app).await
}

#[tauri::command]
pub async fn update_vfx_metadata(
    kind: String,
    id: String,
    name: String,
    key_color: String,
    emotions: Vec<String>,
    description: String,
    enabled: bool,
) -> Result<(), CliptzyError> {
    manager::update_metadata(
        parse_kind(&kind)?,
        &id,
        name,
        key_color,
        emotions,
        description,
        enabled,
    )
}

#[tauri::command]
pub async fn open_assets_folder(kind: String) -> Result<(), CliptzyError> {
    let dir = manager::asset_dir(parse_kind(&kind)?)?;
    std::fs::create_dir_all(&dir)?;
    opener::open(&dir).map_err(|e| CliptzyError::Internal(format!("Gagal membuka folder: {}", e)))
}
