/// Jejak pemakaian aset per job. Dipakai untuk merotasikan SFX/VFX agar
/// job berurutan tidak memakai efek yang sama terus-menerus.
use crate::db::now_millis;
use std::collections::HashMap;

/// Catat bahwa aset dipakai dalam job `job_id` (idempoten per job).
pub fn record(asset_id: &str, job_id: &str) {
    let id = asset_id.to_string();
    let job = job_id.to_string();
    let _ = crate::db::with(|conn| {
        conn.execute(
            "INSERT OR IGNORE INTO asset_usage(asset_id, job_id, used_at) VALUES(?1,?2,?3)",
            rusqlite::params![id, job, now_millis()],
        )?;
        Ok(())
    });
}

/// `asset_id -> (jumlah job berbeda yang memakai, waktu terakhir pakai)`.
pub fn stats() -> HashMap<String, (i64, i64)> {
    crate::db::with(|conn| {
        let mut stmt = conn.prepare(
            "SELECT asset_id, COUNT(*) AS uses, MAX(used_at) AS last_used
             FROM asset_usage GROUP BY asset_id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        let mut out = HashMap::new();
        for row in rows.flatten() {
            out.insert(row.0, (row.1, row.2));
        }
        Ok(out)
    })
    .unwrap_or_default()
}

/// Apakah aset pernah dipakai di job ini saja (untuk identifikasi "fresh").
pub fn used_in_job(asset_id: &str, job_id: &str) -> bool {
    crate::db::with(|conn| {
        Ok(conn
            .query_row(
                "SELECT 1 FROM asset_usage WHERE asset_id=?1 AND job_id=?2",
                rusqlite::params![asset_id, job_id],
                |_| Ok(true),
            )
            .unwrap_or(false))
    })
    .unwrap_or(false)
}
