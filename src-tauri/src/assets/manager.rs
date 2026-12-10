use crate::assets::catalog;
use crate::assets::models::{AssetItem, AssetKind};
use crate::config::models::AppConfig;
use crate::error::CliptzyError;
use crate::processing::effects::{probe_duration, VideoEffect};
use std::path::{Path, PathBuf};

pub fn asset_dir(kind: AssetKind) -> Result<PathBuf, CliptzyError> {
    let config = AppConfig::load()?;
    let relative = match kind {
        AssetKind::Sfx => config.sfx_dir,
        AssetKind::Vfx => config.vfx_dir,
        AssetKind::Broll => config.broll_dir,
    };
    Ok(crate::paths::app_data_dir().join(relative))
}

fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "asset".to_string()
    } else {
        cleaned
    }
}

fn to_item(effect: &VideoEffect, kind: AssetKind) -> AssetItem {
    let path = effect.resolve_path();
    AssetItem {
        id: effect.id.clone().unwrap_or_else(|| effect.name.clone()),
        name: effect.name.clone(),
        kind,
        file: effect.file.clone(),
        exists: path.exists(),
        enabled: effect.enabled,
        emotions: effect.emotions.clone(),
        duration_sec: if path.exists() { probe_duration(&path) } else { None },
        size_bytes: std::fs::metadata(&path).ok().map(|m| m.len()),
        source: effect.source.clone(),
        builtin: false,
    }
}

pub fn list(kind: AssetKind) -> Result<Vec<AssetItem>, CliptzyError> {
    match kind {
        AssetKind::Sfx => Ok(catalog::load_sfx()
            .iter()
            .map(|e| to_item(e, kind))
            .collect()),
        AssetKind::Vfx => {
            let mut items: Vec<AssetItem> = catalog::load_vfx()
                .iter()
                .map(|e| to_item(e, kind))
                .collect();
            items.extend(crate::processing::burner::builtin::list_builtin_assets());
            Ok(items)
        }
        AssetKind::Broll => {
            let dir = asset_dir(kind)?;
            if !dir.exists() {
                return Ok(Vec::new());
            }
            let mut items = Vec::new();
            for entry in std::fs::read_dir(dir)? {
                let path = entry?.path();
                if !path.is_file() {
                    continue;
                }
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if !matches!(ext.as_str(), "mp4" | "mov" | "avi" | "mkv" | "webm") {
                    continue;
                }
                let file = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                items.push(AssetItem {
                    id: file.clone(),
                    name: Path::new(&file)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    kind,
                    file: file.clone(),
                    exists: true,
                    enabled: true,
                    emotions: Vec::new(),
                    duration_sec: probe_duration(&path),
                    size_bytes: std::fs::metadata(&path).ok().map(|m| m.len()),
                    source: "manual".to_string(),
                    builtin: false,
                });
            }
            items.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(items)
        }
    }
}

fn find_entry<'a>(effects: &'a mut Vec<VideoEffect>, id: &str) -> Option<&'a mut VideoEffect> {
    effects.iter_mut().find(|e| {
        e.id.as_deref() == Some(id) || e.name == id || e.file == id
    })
}

pub fn import(
    kind: AssetKind,
    source_path: &str,
    emotions: Vec<String>,
    suggested_name: Option<String>,
    id: Option<String>,
) -> Result<AssetItem, CliptzyError> {
    let source = Path::new(source_path);
    if !source.exists() {
        return Err(CliptzyError::FileNotFound(source_path.to_string()));
    }
    let dir = asset_dir(kind)?;
    std::fs::create_dir_all(&dir)?;

    let original = suggested_name
        .or_else(|| source.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "asset".to_string());
    let file = sanitize_name(&original);
    let dest = dir.join(&file);

    if dest.exists() {
        return Err(CliptzyError::Config(format!(
            "Aset dengan nama '{}' sudah ada",
            file
        )));
    }
    std::fs::copy(source, &dest)?;

    if kind == AssetKind::Broll {
        return Ok(AssetItem {
            id: file.clone(),
            name: Path::new(&file).file_stem().unwrap_or_default().to_string_lossy().to_string(),
            kind,
            file,
            exists: true,
            enabled: true,
            emotions,
            duration_sec: probe_duration(&dest),
            size_bytes: std::fs::metadata(&dest).ok().map(|m| m.len()),
            source: "manual".to_string(),
            builtin: false,
        });
    }

    let entry = VideoEffect {
        name: Path::new(&file)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        file: file.clone(),
        effect_type: if kind == AssetKind::Sfx { "sfx" } else { "greenscreen" }.to_string(),
        key_color: "0x00FF00".to_string(),
        audio_filter: String::new(),
        emotions,
        id: Some(id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string())),
        // SFX baru tidak langsung aktif agar pipeline render tidak berubah mendadak.
        enabled: kind != AssetKind::Sfx,
        source: "manual".to_string(),
        description: String::new(),
        tags: Vec::new(),
        duration_sec: probe_duration(&dest),
        use_count: 0,
        last_used_at: 0,
    };

    let catalog_kind = if kind == AssetKind::Sfx { AssetKind::Sfx } else { AssetKind::Vfx };
    let mut effects = if catalog_kind == AssetKind::Sfx {
        catalog::load_sfx()
    } else {
        catalog::load_vfx()
    };
    effects.push(entry.clone());
    catalog::save(catalog_kind, &effects)?;

    Ok(to_item(&entry, kind))
}

pub fn delete(kind: AssetKind, id: &str) -> Result<(), CliptzyError> {
    if kind == AssetKind::Broll {
        let path = asset_dir(kind)?.join(sanitize_name(id));
        if !path.exists() {
            return Err(CliptzyError::FileNotFound(id.to_string()));
        }
        std::fs::remove_file(path)?;
        return Ok(());
    }

    let catalog_kind = if kind == AssetKind::Sfx { AssetKind::Sfx } else { AssetKind::Vfx };
    let mut effects = if catalog_kind == AssetKind::Sfx {
        catalog::load_sfx()
    } else {
        catalog::load_vfx()
    };
    let entry = find_entry(&mut effects, id)
        .ok_or_else(|| CliptzyError::FileNotFound(id.to_string()))?;
    let file = entry.file.clone();
    let path = entry.resolve_path();
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    effects.retain(|e| !(e.id.as_deref() == Some(id) || e.name == id || e.file == id));
    let _ = file;
    catalog::save(catalog_kind, &effects)
}

/// Path absolut aset untuk keperluan preview (dikembalikan sebagai data URL).
pub fn asset_path(kind: AssetKind, id: &str) -> Result<PathBuf, CliptzyError> {
    if kind == AssetKind::Broll {
        return Ok(asset_dir(kind)?.join(sanitize_name(id)));
    }
    let catalog_kind = if kind == AssetKind::Sfx { AssetKind::Sfx } else { AssetKind::Vfx };
    let effects = if catalog_kind == AssetKind::Sfx {
        catalog::load_sfx()
    } else {
        catalog::load_vfx()
    };
    let effect = effects
        .iter()
        .find(|e| e.id.as_deref() == Some(id) || e.name == id || e.file == id)
        .ok_or_else(|| CliptzyError::FileNotFound(id.to_string()))?;
    Ok(effect.resolve_path())
}

pub fn update_metadata(
    kind: AssetKind,
    id: &str,
    name: String,
    key_color: String,
    emotions: Vec<String>,
    description: String,
    enabled: bool,
) -> Result<(), CliptzyError> {
    let catalog_kind = if kind == AssetKind::Sfx { AssetKind::Sfx } else { AssetKind::Vfx };
    let mut effects = if catalog_kind == AssetKind::Sfx {
        catalog::load_sfx()
    } else {
        catalog::load_vfx()
    };
    let entry = find_entry(&mut effects, id)
        .ok_or_else(|| CliptzyError::FileNotFound(id.to_string()))?;
    entry.name = name;
    entry.key_color = key_color;
    entry.emotions = emotions;
    entry.description = description;
    entry.enabled = enabled;
    catalog::save(catalog_kind, &effects)
}

pub fn set_emotions(kind: AssetKind, id: &str, emotions: Vec<String>) -> Result<(), CliptzyError> {
    let catalog_kind = if kind == AssetKind::Sfx { AssetKind::Sfx } else { AssetKind::Vfx };
    let mut effects = if catalog_kind == AssetKind::Sfx {
        catalog::load_sfx()
    } else {
        catalog::load_vfx()
    };
    let entry = find_entry(&mut effects, id)
        .ok_or_else(|| CliptzyError::FileNotFound(id.to_string()))?;
    entry.emotions = emotions;
    catalog::save(catalog_kind, &effects)
}

pub fn toggle(kind: AssetKind, id: &str, enabled: bool) -> Result<(), CliptzyError> {
    let catalog_kind = if kind == AssetKind::Sfx { AssetKind::Sfx } else { AssetKind::Vfx };
    let mut effects = if catalog_kind == AssetKind::Sfx {
        catalog::load_sfx()
    } else {
        catalog::load_vfx()
    };
    let entry = find_entry(&mut effects, id)
        .ok_or_else(|| CliptzyError::FileNotFound(id.to_string()))?;
    entry.enabled = enabled;
    catalog::save(catalog_kind, &effects)
}
