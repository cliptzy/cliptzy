use crate::assets::models::AssetKind;
use crate::processing::effects::VideoEffect;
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

/// Katalog VFX efektif. Tidak ada katalog bawaan: instalasi baru mulai kosong
/// dan diisi lewat download/import di halaman Assets.
pub fn load_vfx() -> Vec<VideoEffect> {
    read_catalog(&catalog_path(AssetKind::Vfx)).unwrap_or_default()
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
