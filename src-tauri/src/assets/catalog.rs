use crate::assets::models::AssetKind;
use crate::error::CliptzyError;
use crate::processing::effects::{probe_duration, VideoEffect};
use rusqlite::params;

fn kind_str(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Sfx => "sfx",
        AssetKind::Vfx => "vfx",
        AssetKind::Broll => "broll",
    }
}

fn load(kind: AssetKind) -> Vec<VideoEffect> {
    // Ambil statistik pemakaian SEBELUM mengunci koneksi DB (hindari nested lock).
    let usage = crate::assets::usage::stats();
    let result = crate::db::with(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, file_path, key_color, description, tags_json, source, enabled, duration_sec
             FROM assets WHERE kind=?1 ORDER BY name",
        )?;
        let rows = stmt.query_map(params![kind_str(kind)], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<f64>>(8)?
            ))
        })?;

        let mut effects = Vec::new();
        for row in rows {
            let (id, name, file_path, key_color, description, tags_json, source, enabled, duration_sec) = row?;
            let (use_count, last_used_at) = usage
                .get(&id)
                .copied()
                .unwrap_or((0, 0));
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
            let mut emo_stmt = conn.prepare(
                "SELECT emotion FROM asset_emotions WHERE asset_id=?1 ORDER BY emotion",
            )?;
            let emotions: Vec<String> = emo_stmt
                .query_map(params![id.clone()], |r| r.get::<_, String>(0))?
                .flatten()
                .collect();

            let file = std::path::Path::new(&file_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| name.clone());
            effects.push(VideoEffect {
                name,
                file,
                effect_type: kind_str(kind).to_string(),
                key_color,
                audio_filter: String::new(),
                emotions,
                id: Some(id),
                enabled: enabled != 0,
                source,
                description,
                tags,
                duration_sec,
                use_count: use_count.max(0) as u32,
                last_used_at,
            });
        }
        Ok(effects)
    });

    match result {
        Ok(effects) => effects,
        Err(e) => {
            log::warn!("Gagal memuat katalog {:?} dari DB: {}", kind, e);
            Vec::new()
        }
    }
}

/// Semua efek aktif (VFX + SFX) yang dipakai arbiter AI.
pub fn all_active() -> Vec<VideoEffect> {
    let mut all = load(AssetKind::Vfx);
    all.extend(load(AssetKind::Sfx));
    all.into_iter().filter(|e| e.enabled).collect()
}

pub fn load_vfx() -> Vec<VideoEffect> {
    load(AssetKind::Vfx)
}

pub fn load_sfx() -> Vec<VideoEffect> {
    load(AssetKind::Sfx)
}

pub fn save(kind: AssetKind, effects: &[VideoEffect]) -> Result<(), CliptzyError> {
    crate::db::with(|conn| {
        let tx = conn.unchecked_transaction()?;
        tx.execute("DELETE FROM assets WHERE kind=?1", params![kind_str(kind)])?;
        for effect in effects {
            let id = effect
                .id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            let path = effect.resolve_path();
            let path_str = path.to_string_lossy().to_string();
            tx.execute(
                "INSERT INTO assets(
                    id, kind, name, file_path, key_color, description, tags_json,
                    source, duration_sec, size_bytes, enabled, created_at, updated_at
                 ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                params![
                    id,
                    kind_str(kind),
                    effect.name,
                    path_str,
                    effect.key_color,
                    effect.description,
                    serde_json::to_string(&effect.tags)?,
                    effect.source,
                    probe_duration(&path),
                    std::fs::metadata(&path).ok().map(|m| m.len() as i64),
                    effect.enabled as i64,
                    crate::db::now_millis(),
                    crate::db::now_millis(),
                ],
            )?;
            for emotion in &effect.emotions {
                tx.execute(
                    "INSERT OR IGNORE INTO asset_emotions(asset_id, emotion) VALUES(?1,?2)",
                    params![id, emotion],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    })
}

/// Upsert satu aset tanpa menulis ulang seluruh katalog (anti race antar-job).
pub fn upsert(effect: &VideoEffect, kind: AssetKind) -> Result<(), CliptzyError> {
    let id = effect
        .id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let path = effect.resolve_path();
    crate::db::with(|conn| {
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO assets(id,kind,name,file_path,key_color,description,tags_json,source,
                duration_sec,size_bytes,enabled,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(id) DO UPDATE SET kind=excluded.kind, name=excluded.name,
                file_path=excluded.file_path, key_color=excluded.key_color,
                description=excluded.description, tags_json=excluded.tags_json,
                source=excluded.source, duration_sec=excluded.duration_sec,
                size_bytes=excluded.size_bytes, enabled=excluded.enabled,
                updated_at=excluded.updated_at",
            params![
                id,
                kind_str(kind),
                effect.name,
                path.to_string_lossy().to_string(),
                effect.key_color,
                effect.description,
                serde_json::to_string(&effect.tags)?,
                effect.source,
                effect.duration_sec.or_else(|| probe_duration(&path)),
                std::fs::metadata(&path).ok().map(|m| m.len() as i64),
                effect.enabled as i64,
                crate::db::now_millis(),
                crate::db::now_millis(),
            ],
        )?;
        tx.execute("DELETE FROM asset_emotions WHERE asset_id=?1", params![id])?;
        for emotion in &effect.emotions {
            tx.execute(
                "INSERT OR IGNORE INTO asset_emotions(asset_id, emotion) VALUES(?1,?2)",
                params![id, emotion],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
}

pub fn set_enabled(id: &str, enabled: bool) -> Result<(), CliptzyError> {
    crate::db::with(|conn| {
        conn.execute(
            "UPDATE assets SET enabled=?1, updated_at=?2 WHERE id=?3",
            params![enabled as i64, crate::db::now_millis(), id],
        )?;
        Ok(())
    })
}

/// Query cepat untuk fitur on-demand SFX: cari aset aktif dengan emosi &
/// durasi yang pas. Dipakai oleh arbitre/rencana SFX otomatis.
pub fn find_matching(kind: AssetKind, emotion: &str, max_duration: f64) -> Vec<VideoEffect> {
    // Ambil statistik pemakaian SEBELUM mengunci koneksi DB (hindari nested lock).
    let usage = crate::assets::usage::stats();
    let result = crate::db::with(|conn| {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT a.id, a.name, a.file_path, a.key_color, a.description,
                    a.tags_json, a.source, a.enabled, a.duration_sec
             FROM assets a
             JOIN asset_emotions e ON e.asset_id = a.id
             WHERE a.kind=?1 AND a.enabled=1 AND e.emotion=?2
               AND a.duration_sec IS NOT NULL AND a.duration_sec <= ?3
             ORDER BY a.duration_sec DESC",
        )?;
        let rows = stmt.query_map(
            params![kind_str(kind), emotion.to_lowercase(), max_duration],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, Option<f64>>(8)?
                ))
            },
        )?;
        let mut out = Vec::new();
        for row in rows {
            let (id, name, file_path, key_color, description, tags_json, source, _enabled, duration_sec) = row?;
            let (use_count, last_used_at) = usage.get(&id).copied().unwrap_or((0, 0));
            out.push(VideoEffect {
                name,
                file: std::path::Path::new(&file_path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                effect_type: kind_str(kind).to_string(),
                key_color,
                audio_filter: String::new(),
                emotions: vec![emotion.to_lowercase()],
                id: Some(id),
                enabled: true,
                source,
                description,
                tags: serde_json::from_str(&tags_json).unwrap_or_default(),
                duration_sec,
                use_count: use_count.max(0) as u32,
                last_used_at,
            });
        }
        Ok(out)
    });
    result.unwrap_or_default()
}

// Dipakai oleh modul lain untuk mengecek keberadaan sumber tanpa query lengkap.
#[allow(dead_code)]
pub fn exists(id: &str) -> bool {
    crate::db::with(|conn| {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM assets WHERE id=?1)",
            params![id],
            |r| r.get::<_, bool>(0),
        )?)
    })
    .unwrap_or(false)
}
