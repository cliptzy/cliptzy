use crate::assets::models::AssetKind;
use crate::processing::effects::{VideoEffect, EFFECTS_CATALOG_JSON};
use std::path::PathBuf;

fn assets_dir() -> PathBuf {
    crate::paths::app_data_dir().join("assets")
}

pub fn catalog_path(kind: AssetKind) -> PathBuf {
    match kind {
        AssetKind::Sfx => assets_dir().join("sfx.json"),
        AssetKind::Vfx => assets_dir().join("video_effects.json"),
        AssetKind::Broll => assets_dir().join("broll.json"),
    }
}

fn read_catalog(path: &PathBuf) -> Option<Vec<VideoEffect>> {
    if !path.exists() {
        return None;
    }
    let raw = std::fs::read_to_string(path).ok()?;
    match serde_json::from_str::<Vec<VideoEffect>>(&raw) {
        Ok(list) => Some(list),
        Err(e) => {
            log::warn!("Katalog {:?} rusak, memakai fallback: {}", path, e);
            None
        }
    }
}

fn write_catalog(path: &PathBuf, effects: &[VideoEffect]) -> Result<(), crate::error::CliptzyError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("json.part");
    std::fs::write(&temp, serde_json::to_string_pretty(effects)?)?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Katalog VFX efektif. File AppData meng-override katalog bawaan.
/// Saat pertama kali dijalankan, katalog bawaan disalin ke AppData.
pub fn load_vfx() -> Vec<VideoEffect> {
    if let Some(list) = read_catalog(&catalog_path(AssetKind::Vfx)) {
        return list;
    }
    let bundled: Vec<VideoEffect> = serde_json::from_str(EFFECTS_CATALOG_JSON).unwrap_or_default();
    if bundled.is_empty() {
        log::error!("Katalog VFX bawaan gagal di-parse");
        return bundled;
    }
    let mut stored = bundled.clone();
    for entry in &mut stored {
        entry.source = "bundled".to_string();
    }
    if let Err(e) = write_catalog(&catalog_path(AssetKind::Vfx), &stored) {
        log::warn!("Gagal menulis katalog VFX ke AppData: {}", e);
    }
    stored
}

/// Katalog SFX buatan user (MyInstants / import manual).
pub fn load_sfx() -> Vec<VideoEffect> {
    read_catalog(&catalog_path(AssetKind::Sfx)).unwrap_or_default()
}

pub fn save(kind: AssetKind, effects: &[VideoEffect]) -> Result<(), crate::error::CliptzyError> {
    write_catalog(&catalog_path(kind), effects)
}

/// Semua efek aktif yang dipakai AI arbiter (VFX + SFX).
pub fn all_active() -> Vec<VideoEffect> {
    let mut all = load_vfx();
    all.extend(load_sfx());
    all.into_iter().filter(|e| e.enabled).collect()
}
